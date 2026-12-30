//! The font a new blank workbook starts with.

use gridcraft_engine::{NEW_WORKBOOK_FONT, Prefs, Session, core::CellRef};
use serde_json::json;

#[test]
fn a_new_workbook_starts_in_the_preferred_font_and_keeps_it_in_xlsx() {
    let mut session = Session::new();
    let index = session.new_workbook();
    session.execute("cell.set", json!({"cell": "A1", "input": "가"})).unwrap();
    session.execute("home.bold", json!({"range": "B1"})).unwrap();
    let bytes = gridcraft_xlsx::write_xlsx(&session.documents()[index].wb).unwrap();
    let (reopened, _) = gridcraft_engine::io::open_bytes("font.xlsx", &bytes).unwrap();
    for wb in [&session.documents()[index].wb, &reopened] {
        let sheet = wb.active().unwrap();
        for column in [0, 1, 5] {
            let style = wb.styles.get(sheet.style_id(CellRef::new(0, column)));
            assert_eq!(style.font.name, NEW_WORKBOOK_FONT, "column {column}");
        }
        assert_eq!(wb.theme.minor_font, NEW_WORKBOOK_FONT);
    }
}

#[test]
fn a_font_saved_by_an_older_build_or_a_blank_one_is_not_used() {
    let old: Prefs = serde_json::from_value(json!({"defaultFont": "Calibri"})).unwrap();
    assert_eq!(old.new_workbook_font().name, NEW_WORKBOOK_FONT);
    let damaged: Prefs = serde_json::from_value(json!({"newWorkbookFont": " ", "defaultFontSize": -3.0})).unwrap();
    assert_eq!(damaged.new_workbook_font().name, NEW_WORKBOOK_FONT);
    assert!(damaged.new_workbook_font().size > 0.0);
    let chosen: Prefs = serde_json::from_value(json!({"newWorkbookFont": "Arial"})).unwrap();
    assert_eq!(chosen.new_workbook_font().name, "Arial");
}
