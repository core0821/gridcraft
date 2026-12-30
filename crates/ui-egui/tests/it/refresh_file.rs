//! File › Refresh, the notice about a file another program changed, and the question before saving
//! over such a change.

use std::path::PathBuf;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, Value};
use serde_json::json;

use crate::common::Harness;

/// A file of its own per test, removed afterwards.
struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> TempFile {
        let dir = std::env::temp_dir().join(format!("gridcraft-refresh-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TempFile(dir.join("Book.xlsx"))
    }
    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
    /// What another program does: saves a workbook with these cells on its sheets.
    fn write(&self, sheets: &[(&str, &[(&str, &str)])]) {
        let mut s = Session::new();
        s.new_workbook();
        for (i, (name, cells)) in sheets.iter().enumerate() {
            if i > 0 {
                s.execute("home.insertSheet", json!({})).unwrap();
            }
            let at = s.active().unwrap().wb.active_sheet();
            let old = s.active().unwrap().wb.sheets[at].name.clone();
            if old != *name {
                s.execute("sheet.rename", json!({"sheet": old, "name": name})).unwrap();
            }
            for (cell, input) in *cells {
                s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
            }
        }
        let bytes = gridcraft_xlsx::write_xlsx(&s.active().unwrap().wb).unwrap();
        // File times can be coarse: wait until this write is told from the last one.
        let before = gridcraft_engine::io::disk_stamp(self.path());
        for _ in 0..200 {
            std::fs::write(&self.0, &bytes).unwrap();
            if gridcraft_engine::io::disk_stamp(self.path()) != before {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the file's time did not change");
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn open(file: &TempFile) -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    let mut h = crate::common::os_harness(s, egui::os::OperatingSystem::Windows);
    h.state_mut().open_path(file.path());
    h.run_steps(4);
    h
}

fn value(h: &Harness, cell: &str) -> Value {
    h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::parse(cell).unwrap())
}

fn on_disk(file: &TempFile, cell: &str) -> Value {
    let mut s = Session::new();
    s.execute("file.open", json!({"path": file.path()})).unwrap();
    s.active().unwrap().wb.active().unwrap().value(CellRef::parse(cell).unwrap())
}

fn dialog(h: &Harness) -> Option<&str> {
    h.state().dialog.as_ref().map(|d| d.name())
}

fn press(h: &mut Harness, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

#[test]
fn refresh_shows_the_new_content_where_the_user_was() {
    let file = TempFile::new("place");
    file.write(&[("One", &[("A1", "1")]), ("Two", &[("C40", "old")])]);
    let mut h = open(&file);
    h.state_mut().run("sheet.activate", json!({"sheet": "Two"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "C40"})).unwrap();
    h.state_mut().grid.ensure_visible = true;
    h.run_steps(20);
    let scroll = h.state().view().scroll;
    assert!(scroll.y > 0.0, "row 40 is scrolled into view");
    // The other program also put a sheet in front.
    file.write(&[("New", &[]), ("One", &[("A1", "1")]), ("Two", &[("C40", "new")])]);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F5);
    h.run_steps(4);
    let d = h.state().session.active().unwrap();
    assert_eq!(d.wb.active().unwrap().name, "Two", "the same sheet shows");
    assert_eq!(d.selection.active, CellRef::parse("C40").unwrap(), "with the same cell");
    assert_eq!(h.state().view().scroll, scroll, "at the same place");
    assert_eq!(value(&h, "C40"), Value::from("new"));
    assert!(!d.is_dirty() && d.undo.is_empty());
    assert_eq!(h.state().session.documents().len(), 1);
}

#[test]
fn refresh_asks_before_discarding_unsaved_changes() {
    let file = TempFile::new("unsaved");
    file.write(&[("One", &[("A1", "1")])]);
    let mut h = open(&file);
    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "mine"})).unwrap();
    file.write(&[("One", &[("A1", "theirs")])]);
    h.run_steps(2);
    press(&mut h, "Refresh from File");
    assert_eq!(dialog(&h), Some("refreshFile"));
    press(&mut h, "Cancel");
    assert_eq!((dialog(&h), value(&h, "A1")), (None, Value::from("mine")));
    h.state_mut().run_or_alert("file.reload", json!({}));
    h.run_steps(4);
    h.key_press(egui::Key::R);
    h.run_steps(4);
    assert_eq!((dialog(&h), value(&h, "A1")), (None, Value::from("theirs")));
}

#[test]
fn a_file_that_cannot_be_read_leaves_the_workbook_as_it_is() {
    let file = TempFile::new("broken");
    file.write(&[("One", &[("A1", "1")])]);
    let mut h = open(&file);
    let whole = std::fs::read(&file.0).unwrap();
    // Caught while the other program is still writing it: empty at first, then half there.
    for part in [0, whole.len() / 2] {
        std::fs::write(&file.0, &whole[..part]).unwrap();
        h.state_mut().run_or_alert("file.reload", json!({}));
        assert!(h.state_mut().message.take().is_some(), "the failure at {part} bytes is said");
        assert_eq!(value(&h, "A1"), Value::from(1.0));
    }
}

#[test]
fn a_change_by_another_program_is_noticed_but_not_loaded() {
    let file = TempFile::new("noticed");
    file.write(&[("One", &[("A1", "1")])]);
    let mut h = open(&file);
    assert!(h.state().notice.is_none());
    file.write(&[("One", &[("A1", "2")])]);
    for _ in 0..500 {
        h.step();
        if h.state().notice.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(h.state().notice.as_ref().is_some_and(|n| n.text.contains("changed by another program")));
    assert_eq!(value(&h, "A1"), Value::from(1.0), "nothing reloads on its own");
    h.state_mut().open_dialog("refreshFromFile", json!({}));
    h.run_steps(2);
    assert_eq!(value(&h, "A1"), Value::from(2.0));
    assert!(h.state().notice.is_none(), "the notice is settled");
    // Our own save is not someone else's change.
    h.state_mut().run_or_alert("cell.set", json!({"cell": "A1", "input": "3"}));
    h.state_mut().run_or_alert("file.save", json!({}));
    for _ in 0..250 {
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(h.state().notice.is_none() && dialog(&h).is_none());
}

#[test]
fn saving_over_another_programs_change_asks_first() {
    let file = TempFile::new("overwrite");
    file.write(&[("One", &[("A1", "1")])]);
    let mut h = open(&file);
    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "mine"})).unwrap();
    file.write(&[("One", &[("A1", "theirs")])]);
    h.state_mut().run_or_alert("file.save", json!({}));
    h.run_steps(4);
    assert_eq!(dialog(&h), Some("overwriteFile"));
    press(&mut h, "Cancel");
    assert_eq!(on_disk(&file, "A1"), Value::from("theirs"), "nothing was written");
    h.state_mut().run_or_alert("file.save", json!({}));
    h.run_steps(4);
    h.key_press(egui::Key::O);
    h.run_steps(4);
    assert_eq!((dialog(&h), on_disk(&file, "A1")), (None, Value::from("mine")));
    assert!(!h.state().session.active().unwrap().is_dirty());
    // The next save is an ordinary one again.
    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "again"})).unwrap();
    h.state_mut().run_or_alert("file.save", json!({}));
    assert_eq!((dialog(&h), on_disk(&file, "A1")), (None, Value::from("again")));
}

#[test]
fn autosave_never_replaces_another_programs_change() {
    let file = TempFile::new("autosave");
    file.write(&[("One", &[("A1", "1")])]);
    let mut h = open(&file);
    h.state_mut().ui.autosave = true;
    file.write(&[("One", &[("A1", "theirs")])]);
    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "mine"})).unwrap();
    for _ in 0..250 {
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(on_disk(&file, "A1"), Value::from("theirs"));
    assert!(h.state().session.active().unwrap().is_dirty());
}

#[test]
fn closing_with_save_goes_on_after_the_overwrite_question() {
    let file = TempFile::new("closing");
    file.write(&[("One", &[("A1", "1")])]);
    let mut h = open(&file);
    let uid = h.state().session.active().unwrap().uid;
    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "mine"})).unwrap();
    file.write(&[("One", &[("A1", "theirs")])]);
    h.state_mut().run_or_alert("file.close", json!({}));
    h.run_steps(4);
    assert_eq!(dialog(&h), Some("saveChanges"));
    h.key_press(egui::Key::S);
    h.run_steps(4);
    assert_eq!(dialog(&h), Some("overwriteFile"));
    h.key_press(egui::Key::O);
    h.run_steps(4);
    assert_eq!(on_disk(&file, "A1"), Value::from("mine"));
    assert!(h.state().session.documents().iter().all(|d| d.uid != uid), "the workbook closed once saved");
}
