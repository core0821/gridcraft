//! Editing in the formula bar shows the whole entry over the grid, which stays where it is.

use egui::{Event, ImeEvent, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::formula_bar::BarLayout;
use serde_json::json;

use crate::common::Harness;

fn harness(a1: &str) -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("cell.set", json!({"cell": "A1", "input": a1})).unwrap();
    s.execute("selection.set", json!({"cell": "A1"})).unwrap();
    let mut h = crate::common::os_harness(s, egui::os::OperatingSystem::Windows);
    h.run_steps(4);
    h
}

fn lines(n: usize) -> String {
    (1..=n).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
}

fn bar(h: &Harness) -> BarLayout {
    BarLayout::get(&h.ctx)
}

fn click(h: &mut Harness, pos: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(1);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn text(h: &Harness) -> Option<&str> {
    h.state().editor.as_ref().map(|ed| ed.text.as_str())
}

fn active(h: &Harness) -> CellRef {
    h.state().session.active().unwrap().selection.active
}

#[test]
fn clicking_the_bar_opens_the_whole_entry_and_moves_nothing() {
    let mut h = harness(&lines(6));
    let (grid, before) = (h.state().grid.rect, bar(&h));
    click(&mut h, before.field.min + vec2(40.0, 10.0));
    let open = bar(&h);
    assert_eq!((h.state().grid.rect, open.height, open.field), (grid, before.height, before.field));
    assert!(open.entry.bottom() > grid.unwrap().top(), "it reaches over the grid");
    // A click in the part over the grid places the caret there and selects no cell.
    click(&mut h, open.entry.left_bottom() + vec2(200.0, -10.0));
    assert_eq!(h.state().editor.as_ref().map(|ed| ed.caret), Some(lines(6).chars().count()));
    assert_eq!(active(&h), CellRef::parse("A1").unwrap());
    // Escape closes it, and so does a click on a cell below.
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(text(&h).is_none() && !bar(&h).entry.is_positive());
    click(&mut h, before.field.min + vec2(40.0, 10.0));
    click(&mut h, open.entry.left_bottom() + vec2(200.0, 80.0));
    assert!(text(&h).is_none() && !bar(&h).entry.is_positive());
    assert_ne!(active(&h), CellRef::parse("A1").unwrap());
}

#[test]
fn a_long_entry_stops_at_half_the_window_and_keeps_the_caret_in_view() {
    let mut h = harness(&lines(80));
    h.state_mut().begin_edit(None, true);
    h.run_steps(5);
    let open = bar(&h);
    let half = h.ctx.content_rect().height() * 0.5;
    assert!((open.entry.height() - half).abs() < 0.5, "{:?}", open.entry);
    let caret = open.caret.unwrap();
    assert!(open.entry.contains_rect(caret.shrink(1.5)), "{caret:?} in {:?}", open.entry);
}

#[test]
fn a_visible_cell_can_be_pointed_at_and_a_covered_one_is_not_hit() {
    let formula = "=1+\n1+\n1+\n1+\n1+";
    let mut h = harness("x");
    h.state_mut().begin_edit(Some(formula.into()), true);
    h.run_steps(4);
    let entry = bar(&h).entry;
    click(&mut h, pos2(entry.left() + 150.0, entry.bottom() - 8.0));
    assert_eq!(text(&h), Some(formula));
    click(&mut h, entry.left_bottom() + vec2(150.0, 60.0));
    let pointed = text(&h).unwrap();
    assert!(pointed.starts_with(formula) && pointed.len() > formula.len(), "{pointed}");
}

#[test]
fn korean_composition_goes_on_while_the_entry_grows() {
    let mut h = harness("");
    h.state_mut().begin_edit(Some("가\n".into()), true);
    h.run_steps(4);
    let before = bar(&h).entry.height();
    h.input_mut().events.push(Event::Ime(ImeEvent::Enabled));
    // Long enough to wrap onto more lines in the middle of the composition.
    let long = "한글".repeat(120);
    for preedit in ["ㅎ", "하", "한", &long] {
        h.input_mut().events.push(Event::Ime(ImeEvent::Preedit { text: preedit.into(), active_range_chars: None }));
        h.run_steps(2);
    }
    assert!(bar(&h).entry.height() > before);
    h.input_mut().events.push(Event::Ime(ImeEvent::Commit(long.clone())));
    h.run_steps(2);
    assert_eq!(text(&h), Some(format!("가\n{long}").as_str()));
}

#[test]
fn a_dialog_over_the_edit_is_not_covered() {
    let mut h = harness(&lines(30));
    h.state_mut().begin_edit(None, true);
    h.run_steps(4);
    assert!(bar(&h).entry.is_positive());
    h.state_mut().open_dialog("insertFunction", json!({}));
    h.run_steps(3);
    assert!(text(&h).is_some() && !bar(&h).entry.is_positive());
    h.state_mut().dialog = None;
    h.run_steps(3);
    assert!(bar(&h).entry.is_positive());
}

#[test]
fn the_text_stays_in_place_when_editing_starts() {
    for n in [1, 2, 5] {
        let mut h = harness(&lines(n));
        h.state_mut().begin_edit(None, true);
        h.run_steps(5);
        let open = bar(&h);
        // The caret is at the end, as tall as each row.
        let caret = open.caret.unwrap();
        let first_row = caret.bottom() - n as f32 * caret.height();
        assert!((first_row - (open.field.top() + 3.0)).abs() < 1.0, "{n} lines: the first row starts at {first_row} in {:?}", open.field);
    }
}
