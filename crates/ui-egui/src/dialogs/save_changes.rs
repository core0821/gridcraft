//! The question asked when a workbook with unsaved changes closes: a message box with the app's
//! name as its caption, a warning sign beside the question, and Save as the default button.

use super::{Dialog, Json, SheetApp, vec2};
use crate::SaveAnswer;
use crate::theme::{self, Tokens};
use egui::{Key, Modifiers};

/// The letter that presses a button, as a key and as shown on it.
type AccessKey = (Key, char);

/// The buttons in order, each with its access key.
const BUTTONS: [(&str, Option<AccessKey>, SaveAnswer); 3] = [
    ("Save", Some((Key::S, 'S')), SaveAnswer::Save),
    ("Don't Save", Some((Key::N, 'N')), SaveAnswer::DontSave),
    ("Cancel", None, SaveAnswer::Cancel),
];

pub(super) fn save_changes(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language;
    let mut answer = None;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("GridCraft").font(theme::ui_font(12.5)).color(t.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = crate::widgets::icon_button(ui, crate::icons::Icon::Close, t.text, "Close", vec2(24.0, 20.0));
            close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.tr("Close")));
            if close.clicked() {
                answer = Some(SaveAnswer::Cancel);
            }
        });
    });
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        ui.add_space(8.0);
        warning_sign(ui, &t);
        ui.add_space(8.0);
        let title = d.values.get("title").and_then(Json::as_str).unwrap_or("this workbook");
        let question = lang.tr_fill("Do you want to save the changes you made to {title}?", &[("title", title)]);
        ui.add(egui::Label::new(egui::RichText::new(question).font(theme::ui_font(13.5)).color(t.text)).wrap());
    });
    ui.add_space(14.0);

    // Letters answer as in a system message box, alone or with Alt. The key's text goes too, so it
    // is not typed into the grid once the box has closed.
    for (_, key, reply) in BUTTONS {
        let Some((key, _)) = key else { continue };
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key) || i.consume_key(Modifiers::ALT, key)) {
            ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
            answer = Some(reply);
        }
    }
    ui.horizontal(|ui| {
        let size = vec2(100.0, 28.0);
        let gap = ui.spacing().item_spacing.x;
        ui.add_space(((ui.available_width() - 3.0 * size.x - 2.0 * gap) / 2.0).max(0.0));
        let mut responses = Vec::new();
        for (label, key, reply) in BUTTONS {
            let mut button = egui::Button::new(mnemonic(lang.tr(label), key.map(|(_, c)| c), &t)).min_size(size);
            if reply == SaveAnswer::Save {
                button = button.stroke(egui::Stroke::new(1.5, t.accent));
            }
            let response = ui.add(button);
            if response.clicked() {
                answer = Some(reply);
            }
            responses.push(response);
        }
        // Save has the keyboard first. Asked for until it lands: a window's first pass is an
        // invisible sizing one.
        if d.focus_first_field
            && let Some(save) = responses.first()
        {
            if save.has_focus() {
                d.focus_first_field = false;
            } else {
                save.request_focus();
            }
        }
        // Enter presses the button that has the keyboard (egui's click), else the default one. It is
        // used up either way, so it can't also answer what the reply opens.
        let on_button = responses.iter().any(egui::Response::has_focus);
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) && !on_button {
            answer = Some(SaveAnswer::Save);
        }
    });
    ui.add_space(4.0);

    let quitting = d.values.get("quit").and_then(Json::as_bool) == Some(true);
    if let Some(answer) = answer
        && app.answer_save_changes(answer, quitting, ui.ctx())
    {
        *open = false;
    }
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
