//! File › Refresh: reads the active workbook's file again, for changes another program saved to it.

use std::sync::Arc;

use serde_json::{Value as Json, json};

use super::super::{Result, Session, bad, bool_param};
use crate::{DocState, Selection};

/// Replaces the active workbook with what its file holds now. The windows, the active sheet, the
/// selections and (through the sheets' identities) the scroll positions stay; the undo history
/// goes, since its steps belong to the replaced content. Unsaved changes ask first unless `force`.
pub(super) fn reload(s: &mut Session, p: &Json) -> Result<Json> {
    const ID: &str = "file.reload";
    let d = s.doc()?;
    let uid = d.uid;
    let Some(path) = d.path.clone().or_else(|| d.read_only_source.clone()) else {
        return Err(bad(ID, "This workbook has no file to refresh from. Save it first."));
    };
    if s.in_group(uid) {
        return Err(bad(ID, "Another action is still running on this workbook."));
    }
    if d.is_dirty() && !bool_param(p, "force").unwrap_or(false) {
        s.ui_requests.push(crate::UiRequest::Dialog("refreshFile".into(), json!({"title": d.display_title()})));
        return Ok(json!({"reloaded": false, "dirty": true}));
    }
    // Taken before the read: a write that lands in between is noticed as a later change.
    let disk = crate::io::disk_stamp(&path);
    let bytes = crate::io::read_file(&path)?;
    // A program that rewrites a file empties it first; that is not its new content.
    if bytes.is_empty() {
        return Err(bad(ID, "The file is empty. Another program may still be saving it. Try again in a moment."));
    }
    let (mut wb, warnings) = super::read_workbook(&path, &bytes, None, d.csv_as_text).map_err(|e| {
        if e.to_string().contains(crate::io::PASSWORD_REQUIRED) {
            bad(ID, "The file is now protected with a password. Close the workbook and open it again.")
        } else {
            e
        }
    })?;
    // The password to modify was given when the workbook opened; a new one has not been.
    let password = |wb: &gridcraft_model::Workbook| wb.write_reservation.as_ref().and_then(|r| r.password.clone());
    if d.read_only_source.is_none() && password(&wb).is_some() && password(&wb) != password(&d.wb) {
        return Err(bad(ID, "The file now has a password to modify. Close the workbook and open it again."));
    }
    wb.region = s.region();
    wb.source_dir = crate::io::source_dir(&path);
    wb.source_path = crate::io::source_path(&path);
    // A sheet keeps its identity by name, and with it each window's scroll position.
    for sheet in &mut wb.sheets {
        if let Some(old) = d.wb.sheets.iter().find(|old| old.name == sheet.name) {
            Arc::make_mut(sheet).uid = old.uid;
        }
    }
    let from: Vec<Option<usize>> = wb.sheets.iter().map(|sheet| d.wb.sheets.iter().position(|old| old.name == sheet.name)).collect();

    // Its active content asks again before it runs: someone else may have written it.
    let mut doc = DocState::new(wb, d.path.clone(), d.title.clone(), crate::Trust::FromFile);
    doc.uid = uid;
    doc.revision = d.revision + 1;
    doc.read_only_source = d.read_only_source.clone();
    doc.content_kind = super::content_kind(&path, &bytes);
    doc.go_to_recent = d.go_to_recent.clone();
    doc.distinct_disclosed = d.distinct_disclosed.clone();
    doc.csv_as_text = d.csv_as_text;
    doc.disk = disk;
    let shown = d.wb.active_sheet();
    let mut remembered = d.sheet_selections.clone();
    remembered.resize(d.wb.sheets.len().max(remembered.len()), Selection::default());
    if let Some(slot) = remembered.get_mut(shown) {
        *slot = d.selection.clone();
    }
    doc.sheet_selections = reseat(&remembered, &from);
    let visible = |i: &usize| doc.wb.sheets.get(*i).is_some_and(|sheet| sheet.visibility == gridcraft_model::Visibility::Visible);
    if let Some(at) = from.iter().position(|old| *old == Some(shown)).filter(visible) {
        doc.wb.set_active_sheet(at);
        doc.selection = d.selection.clone();
    }
    s.replace_document(doc, &|selections: &[Selection]| reseat(selections, &from));
    Ok(json!({"reloaded": true, "path": path, "warnings": warnings}))
}

/// Per-sheet selections in the new sheet order: `from` holds each new sheet's old index.
fn reseat(selections: &[Selection], from: &[Option<usize>]) -> Vec<Selection> {
    from.iter().map(|old| old.and_then(|i| selections.get(i)).cloned().unwrap_or_default()).collect()
}
