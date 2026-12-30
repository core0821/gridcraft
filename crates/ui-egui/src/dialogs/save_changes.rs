//! The questions asked about unsaved changes, when a workbook closes and when it is refreshed from
//! its file: a message box with the app's name as its caption, a warning sign beside the question,
//! and a default button.

use super::{Dialog, Json, SheetApp, vec2};
use crate::theme::{self, Tokens};
use crate::{OverwriteAnswer, SaveAnswer};
use egui::{Key, Modifiers};

/// The letter that presses a button, as a key and as shown on it.
type AccessKey = (Key, char);

/// A button: its label, access key and answer.
type Choice<T> = (&'static str, Option<AccessKey>, T);

/// The close question's buttons; the first is the default.
const SAVE: [Choice<SaveAnswer>; 3] = [
    ("Save", Some((Key::S, 'S')), SaveAnswer::Save),
    ("Don't Save", Some((Key::N, 'N')), SaveAnswer::DontSave),
    ("Cancel", None, SaveAnswer::Cancel),
];

pub(super) fn save_changes(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let answer = message_box(app, ui, d, "Do you want to save the changes you made to {title}?", &SAVE, SaveAnswer::Cancel);
    let quitting = d.values.get("quit").and_then(Json::as_bool) == Some(true);
    if let Some(answer) = answer
        && app.answer_save_changes(answer, quitting, ui.ctx())
    {
        *open = false;
    }
}

/// Asked before a refresh throws unsaved changes away. Keeping them is the default.
pub(super) fn refresh_file(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    const REFRESH: [Choice<bool>; 2] = [("Cancel", None, false), ("Refresh", Some((Key::R, 'R')), true)];
    let question = "{title} has unsaved changes. Refreshing discards them and shows what the file holds now. Do you want to refresh?";
    let Some(refresh) = message_box(app, ui, d, question, &REFRESH, false) else { return };
    *open = false;
    if refresh {
        app.run_or_alert("file.reload", serde_json::json!({"force": true}));
    }
}

/// Asked before a save replaces what another program saved to the workbook's file since it was
/// read. Saving elsewhere, which loses nothing, is the default.
pub(super) fn overwrite_file(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    const OVERWRITE: [Choice<OverwriteAnswer>; 3] = [
        ("Save As", Some((Key::A, 'A')), OverwriteAnswer::SaveAs),
        ("Overwrite", Some((Key::O, 'O')), OverwriteAnswer::Overwrite),
        ("Cancel", None, OverwriteAnswer::Cancel),
    ];
    let question = "Another program changed {title} after you opened it. Saving here replaces those changes. Do you want to overwrite the file?";
    let Some(answer) = message_box(app, ui, d, question, &OVERWRITE, OverwriteAnswer::Cancel) else { return };
    *open = false;
    if let Some(pending) = d.pending_save() {
        app.answer_overwrite(answer, pending, ui.ctx());
    }
}

/// Shows `question` about the workbook in `d` with `choices`, the first of them the default, and
/// returns the answer once there is one; the caption's ✕ answers `dismissed`.
fn message_box<T: Copy>(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog, question: &str, choices: &[Choice<T>], dismissed: T) -> Option<T> {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    let mut answer = None;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("GridCraft").font(theme::ui_font(12.5)).color(t.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = crate::widgets::icon_button(ui, crate::icons::Icon::Close, t.text, "Close", vec2(24.0, 20.0));
            close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.tr("Close")));
            if close.clicked() {
                answer = Some(dismissed);
            }
        });
    });
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        ui.add_space(8.0);
        warning_sign(ui, &t);
        ui.add_space(8.0);
        let title = d.values.get("title").and_then(Json::as_str).unwrap_or("this workbook");
        let question = lang.tr_fill(question, &[("title", title)]);
        ui.add(egui::Label::new(egui::RichText::new(question).font(theme::ui_font(13.5)).color(t.text)).wrap());
    });
    ui.add_space(14.0);

    // Letters answer as in a system message box, alone or with Alt. The key's text goes too, so it
    // is not typed into the grid once the box has closed.
    for &(_, key, reply) in choices {
        let Some((key, _)) = key else { continue };
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key) || i.consume_key(Modifiers::ALT, key)) {
            ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
            answer = Some(reply);
        }
    }
    ui.horizontal(|ui| {
        let size = vec2(100.0, 28.0);
        let gap = ui.spacing().item_spacing.x;
        let count = choices.len() as f32;
        ui.add_space(((ui.available_width() - count * size.x - (count - 1.0) * gap) / 2.0).max(0.0));
        let mut responses = Vec::new();
        for (i, &(label, key, reply)) in choices.iter().enumerate() {
            let mut button = egui::Button::new(mnemonic(lang.tr(label), key.map(|(_, c)| c), &t)).min_size(size);
            if i == 0 {
                button = button.stroke(egui::Stroke::new(1.5, t.accent));
            }
            let response = ui.add(button);
            if response.clicked() {
                answer = Some(reply);
            }
            responses.push(response);
        }
        // The default has the keyboard first. Asked for until it lands: a window's first pass is an
        // invisible sizing one.
        if d.focus_first_field
            && let Some(first) = responses.first()
        {
            if first.has_focus() {
                d.focus_first_field = false;
            } else {
                first.request_focus();
            }
        }
        // Enter presses the button that has the keyboard (egui's click), else the default one. It is
        // used up either way, so it can't also answer what the reply opens.
        let on_button = responses.iter().any(egui::Response::has_focus);
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) && !on_button {
            answer = choices.first().map(|&(_, _, reply)| reply);
        }
    });
    ui.add_space(4.0);
    answer
}

/// `label` with its access key underlined: the letter in the label, or added after it (`저장(S)`)
/// in a script that has no such letter.
fn mnemonic(label: &str, key: Option<char>, t: &Tokens) -> egui::text::LayoutJob {
    let plain = egui::TextFormat { font_id: theme::ui_font(13.0), color: t.text, ..Default::default() };
    let underlined = egui::TextFormat { underline: egui::Stroke::new(1.0, t.text), ..plain.clone() };
    let mut job = egui::text::LayoutJob::default();
    let Some(key) = key else {
        job.append(label, 0.0, plain);
        return job;
    };
    let text = if label.chars().any(|c| c.eq_ignore_ascii_case(&key)) { label.to_string() } else { format!("{label}({key})") };
    let at = text.char_indices().find(|(_, c)| c.eq_ignore_ascii_case(&key)).map_or(text.len(), |(i, _)| i);
    let (before, rest) = text.split_at(at);
    let (letter, after) = rest.split_at(rest.chars().next().map_or(0, char::len_utf8));
    for (part, format) in [(before, plain.clone()), (letter, underlined), (after, plain)] {
        if !part.is_empty() {
            job.append(part, 0.0, format);
        }
    }
    job
}

/// A yellow warning triangle with its exclamation mark.
fn warning_sign(ui: &mut egui::Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 34.0), egui::Sense::hover());
    let r = rect.shrink(3.0);
    let points = vec![r.center_top(), r.right_bottom(), r.left_bottom()];
    // The stroke in the fill's colour rounds the corners.
    ui.painter().add(egui::Shape::convex_polygon(points, t.warning_fill, egui::Stroke::new(3.0, t.warning_fill)));
    let x = r.center().x;
    let ink = t.warning_ink;
    ui.painter().line_segment([egui::pos2(x, r.top() + 9.0), egui::pos2(x, r.bottom() - 9.0)], egui::Stroke::new(3.0, ink));
    ui.painter().circle_filled(egui::pos2(x, r.bottom() - 4.5), 1.8, ink);
}
