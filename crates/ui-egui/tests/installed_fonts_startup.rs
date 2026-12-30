//! The desktop app lists the computer's fonts without anything else asking for them.
//!
//! A separate test binary: the installed-font scan is process-wide, and a test that started it
//! elsewhere would hide a startup that never does.

use std::time::Duration;

use gridcraft_engine::{Session, core::CellRef, core::Value};
use gridcraft_ui_egui::{SheetApp, fonts, i18n::Language};

#[test]
fn starting_the_app_scans_the_installed_fonts() {
    let mut session = Session::new();
    session.new_workbook();
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(|ctx: &egui::Context| {
            // What the desktop app runs when its window is created.
            gridcraft_ui_egui::framework::install_headless(ctx);
            SheetApp::setup_context(ctx, false, Language::En);
        })
        .build_ui_state(
            |ui, app: &mut SheetApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            SheetApp::new(session, Default::default()),
        );
    for _ in 0..6000 {
        if fonts::scan_done() {
            break;
        }
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(fonts::scan_done(), "the app started but never listed the installed fonts");
    let listed = fonts::families(Language::En);
    for face in fonts::catalog() {
        assert!(listed.iter().any(|name| face.answers_to(name)), "{} is installed but missing from the font list", face.family);
    }

    // The workbook's fonts are bound now, on a frame that paints nothing: what is typed then stays.
    h.input_mut().events.push(egui::Event::Text("7".into()));
    h.step();
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let sheet = h.state().session.active().and_then(|d| d.wb.active()).expect("a sheet is open");
    assert_eq!(sheet.value(CellRef::new(0, 0)), Value::from(7.0), "the key typed while fonts were bound was lost");
}
