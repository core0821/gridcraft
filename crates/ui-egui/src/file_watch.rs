//! Notices when another program saves to the active workbook's file, and offers to refresh from
//! it. Nothing is ever reloaded on its own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gridcraft_engine::io::{DiskStamp, disk_stamp};

use crate::{Notice, NoticeKind, SheetApp};

/// How often the file is asked about, in milliseconds.
const EVERY_MS: f64 = 2000.0;

/// The dialog name the notice's button runs ([`SheetApp::open_dialog`]).
pub(crate) const REFRESH: &str = "refreshFromFile";

/// One answer: the workbook asked about, its file as the workbook knew it then, and as it is.
type Answer = (u64, DiskStamp, DiskStamp);

/// The check of the active workbook's file. The file is asked on a thread of its own: one on a
/// network drive can take long to answer.
#[derive(Default)]
pub(crate) struct FileWatch {
    asked_at: Option<f64>,
    asking: Arc<AtomicBool>,
    answer: Arc<Mutex<Option<Answer>>>,
    /// The change last told about, so a dismissed notice stays away until the file changes again.
    told: Option<(u64, DiskStamp)>,
}

impl FileWatch {
    fn ask(&self, ctx: &egui::Context, doc: u64, path: String, known: DiskStamp) {
        /// Lets the next check ask, however the thread ends.
        struct Done(Arc<AtomicBool>);
        impl Drop for Done {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        if self.asking.swap(true, Ordering::SeqCst) {
            return;
        }
        let done = Done(self.asking.clone());
        let (answer, ctx) = (self.answer.clone(), ctx.clone());
        // A thread that can't start drops `done`, and the next check tries again.
        let _ = std::thread::Builder::new().name("gridcraft-file-watch".into()).spawn(move || {
            let _done = done;
            // A missing file is one being replaced, or gone: there is nothing to refresh from.
            if let Some(now) = disk_stamp(&path).filter(|now| *now != known) {
                *answer.lock().unwrap_or_else(PoisonError::into_inner) = Some((doc, known, now));
                ctx.request_repaint();
            }
        });
    }
}

/// One frame of the watch: shows the notice for a change found since the last one and starts the
/// next check when it is due.
pub(crate) fn tick(app: &mut SheetApp, ctx: &egui::Context) {
    let Some((uid, known, path)) = app.session.active().and_then(|d| Some((d.uid, d.disk?, d.path.clone().or_else(|| d.read_only_source.clone())?)))
    else {
        return;
    };
    let answer = app.file_watch.answer.lock().unwrap_or_else(PoisonError::into_inner).take();
    // An answer from before our own save or refresh is about a file that is no longer there.
    if let Some((_, _, now)) = answer.filter(|(doc, then, _)| *doc == uid && *then == known)
        && app.file_watch.told != Some((uid, now))
    {
        app.file_watch.told = Some((uid, now));
        let lang = app.ui.language;
        let text = if app.ui.autosave {
            "This file was changed by another program. Refresh to see the changes. AutoSave waits until you refresh or save."
        } else {
            "This file was changed by another program. Refresh to see the changes."
        };
        app.notice = Some(Notice { text: lang.tr(text).into(), kind: NoticeKind::Info, action: Some((lang.tr("Refresh").into(), REFRESH.into())) });
    }
    let now = crate::monotonic_ms();
    if app.file_watch.asked_at.is_none_or(|at| now - at >= EVERY_MS) {
        app.file_watch.asked_at = Some(now);
        app.file_watch.ask(ctx, uid, path, known);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(EVERY_MS as u64));
}

/// The notice is settled once the workbook is what its file holds.
pub(crate) fn settle(app: &mut SheetApp) {
    if app.notice.as_ref().is_some_and(|n| n.action.as_ref().is_some_and(|(_, dialog)| dialog == REFRESH)) {
        app.notice = None;
    }
}
