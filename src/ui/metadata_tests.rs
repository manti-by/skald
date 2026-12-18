//! Tests for the metadata editor's pure UI surface (MNT-347), plus CH-25
//! playlist-tab UI checks.
//!
//! The popup placement, the row-menu entry list and the row-target
//! bookkeeping live inside `SkaldApp` methods that need a GPUI `Window` and
//! `Context`, so the headless tests cover the pure descriptor, the
//! text-editing helpers and the action table; the row-menu entry count,
//! placement and `shortcuts_blocked` guard need a pure extraction before they
//! can be asserted here. Dismissing without saving is covered against the real
//! file in `library::tags_tests`. The cover change descriptor is
//! `library::tags::CoverEdit`: `Set` is the add/replace action and `Remove`
//! is delete.
//!
//! For CH-25, the tab menu reuses `row_menu::{MENU_WIDTH, MENU_HEIGHT}` and
//! the rename modal reuses `metadata_overlay::apply_text_key`, so the tests
//! below bind to those real constants and helper. The plan's
//! `TAB_MENU_ENTRIES` descriptor does not exist in the implementation, so the
//! one-entry `Rename` list is not asserted headlessly.

use crate::actions::{CloseOverlay, bind_keys};
use crate::library::tags::{CoverEdit, Metadata};
use crate::ui::metadata_overlay::{
    FIELD_EDIT_MAX, FIELD_LABELS, apply_text_key, field_value, field_value_mut,
};
use crate::ui::row_menu::{MENU_HEIGHT, MENU_WIDTH};
use crate::ui::theme::{
    FRAME_HEIGHT, FRAME_WIDTH, PAD_BOTTOM, PAD_TOP, PANEL_HEIGHT, ROW_HEIGHT, TABS_GAP,
    TABS_HEIGHT, VISIBLE_ROWS,
};
use std::any::TypeId;

fn blank() -> Metadata {
    Metadata {
        artist: "artist-value".to_string(),
        title: "title-value".to_string(),
        album: "album-value".to_string(),
        year: "year-value".to_string(),
        track: "track-value".to_string(),
        comment: "comment-value".to_string(),
        genre: "genre-value".to_string(),
    }
}

#[test]
fn modal_exposes_exactly_the_seven_fields_and_cover_actions() {
    assert_eq!(FIELD_LABELS.len(), 7);
    let labels: Vec<_> = FIELD_LABELS
        .iter()
        .map(|label| label.to_ascii_lowercase())
        .collect();
    assert!(labels.iter().all(|label| !label.trim().is_empty()));
    for needle in [
        "artist", "title", "album", "year", "track", "comment", "genre",
    ] {
        assert_eq!(
            labels.iter().filter(|label| label.contains(needle)).count(),
            1,
            "expected exactly one field mentioning {needle}"
        );
    }
    let year_label = labels
        .iter()
        .find(|label| label.contains("year"))
        .expect("a year/date field");
    assert!(
        year_label.contains("date"),
        "the year field should be labelled year/date"
    );

    let fields = blank();
    let expected = [
        "artist-value",
        "title-value",
        "album-value",
        "year-value",
        "track-value",
        "comment-value",
        "genre-value",
    ];
    for (index, value) in expected.iter().enumerate() {
        assert_eq!(field_value(&fields, index), *value);
    }

    let mut mutable = fields;
    for (index, value) in expected.iter().enumerate() {
        let slot = field_value_mut(&mut mutable, index).expect("field slot");
        assert_eq!(slot, *value);
        *slot = format!("changed-{index}");
    }
    for (index, _) in expected.iter().enumerate() {
        assert_eq!(field_value(&mutable, index), format!("changed-{index}"));
    }
    assert!(field_value_mut(&mut mutable, 7).is_none());

    // The three cover actions are keep, set (add/replace) and remove (delete).
    let keep = CoverEdit::default();
    let set = CoverEdit::Set(vec![1, 2, 3]);
    let remove = CoverEdit::Remove;
    assert_eq!(keep, CoverEdit::Keep);
    assert_ne!(keep, set);
    assert_ne!(set, remove);
    assert_ne!(keep, remove);
}

#[test]
fn text_editing_appends_backspaces_and_stops_at_the_cap() {
    assert_eq!(
        apply_text_key("Artist", "x", Some("s")),
        Some("Artists".to_string())
    );
    assert_eq!(
        apply_text_key("Artist", "space", Some(" ")),
        Some("Artist ".to_string())
    );
    assert_eq!(
        apply_text_key("Artist", "backspace", None),
        Some("Artis".to_string())
    );
    assert_eq!(
        apply_text_key("Artist", "delete", None),
        Some("Artis".to_string())
    );
    assert_eq!(apply_text_key("", "backspace", None), Some(String::new()));
    assert_eq!(apply_text_key("", "delete", None), Some(String::new()));
    assert!(apply_text_key("Artist", "up", None).is_none());
    assert!(apply_text_key("Artist", "down", None).is_none());
    assert!(apply_text_key("Artist", "enter", None).is_none());
    assert!(apply_text_key("Artist", "tab", None).is_none());
    assert!(apply_text_key("Artist", "escape", None).is_none());
    assert!(apply_text_key("Artist", "x", Some("xy")).is_none());
    assert!(apply_text_key("Artist", "x", Some("\n")).is_none());

    let full = "x".repeat(FIELD_EDIT_MAX);
    assert!(apply_text_key(&full, "x", Some("y")).is_none());
}

#[test]
fn row_menu_dimensions_fit_inside_the_design_frame() {
    const {
        assert!(MENU_WIDTH > 0.0);
        assert!(MENU_HEIGHT > 0.0);
        assert!(MENU_WIDTH <= FRAME_WIDTH);
        assert!(MENU_HEIGHT <= FRAME_HEIGHT);
    }
}

#[test]
fn escape_still_closes_overlays_and_the_shortcut_count_is_unchanged() {
    let bindings = bind_keys();
    assert_eq!(bindings.len(), 15);
    let escape = bindings
        .iter()
        .find(|binding| binding.keystrokes()[0].key() == "escape")
        .expect("escape binding");
    assert_eq!(
        escape.action().as_any().type_id(),
        TypeId::of::<CloseOverlay>()
    );
}

#[test]
fn ch25_tab_menu_dimensions_fit_inside_the_design_frame() {
    const {
        assert!(MENU_WIDTH > 0.0);
        assert!(MENU_HEIGHT > 0.0);
        assert!(MENU_WIDTH <= FRAME_WIDTH);
        assert!(MENU_HEIGHT <= FRAME_HEIGHT);
    }
}

#[test]
fn ch25_tab_strip_fits_the_frame_without_breaking_the_ten_visible_rows() {
    const {
        assert!(TABS_HEIGHT > 0.0);
        assert!(ROW_HEIGHT * (VISIBLE_ROWS as f32 + 1.0) <= PANEL_HEIGHT);
        assert!(TABS_HEIGHT + TABS_GAP + PANEL_HEIGHT <= FRAME_HEIGHT - PAD_TOP - PAD_BOTTOM);
    }
}

#[test]
fn ch25_rename_typing_behaves_like_the_other_text_fields() {
    assert_eq!(
        apply_text_key("Default", "x", Some("s")),
        Some("Defaults".to_string())
    );
    assert_eq!(
        apply_text_key("Default", "space", Some(" ")),
        Some("Default ".to_string())
    );
    assert_eq!(
        apply_text_key("Default", "backspace", None),
        Some("Defaul".to_string())
    );
    assert_eq!(
        apply_text_key("Default", "delete", None),
        Some("Defaul".to_string())
    );
    assert_eq!(apply_text_key("", "backspace", None), Some(String::new()));
    assert_eq!(apply_text_key("", "delete", None), Some(String::new()));
    for key in ["up", "down", "enter", "tab", "escape"] {
        assert!(
            apply_text_key("Default", key, None).is_none(),
            "named key {key} must not edit the rename field"
        );
    }
    assert!(apply_text_key("Default", "x", Some("xy")).is_none());
    assert!(apply_text_key("Default", "x", Some("\n")).is_none());
    let cap = FIELD_EDIT_MAX;
    assert!(cap > 0);
    let full = "x".repeat(FIELD_EDIT_MAX);
    assert!(apply_text_key(&full, "x", Some("y")).is_none());
}
