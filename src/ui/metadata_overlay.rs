//! The metadata editor: seven standard tags and the embedded cover.
//!
//! Fields are typed into through the window's key listener, the same way the
//! volume and position fields in `now_playing.rs` are edited: the popup and the
//! form block the playlist shortcuts, so the keys reach here and only append
//! and backspace are needed.

use crate::app::SkaldApp;
use crate::library::tags::Metadata;
use crate::ui::theme::fade;
use gpui::prelude::*;
use gpui::{AnyElement, Context, CursorStyle, FontWeight, MouseButton, ObjectFit, div, img, px};

/// The fields in the order the form shows them.
pub const FIELD_LABELS: [&str; 7] = [
    "Artist",
    "Title",
    "Album",
    "Year / Date",
    "Track Number",
    "Comment",
    "Genre",
];

/// Longest value one field accepts. Tags have no practical limit here; the cap
/// only keeps a stuck key from growing a string without bound.
pub const FIELD_EDIT_MAX: usize = 256;

const CARD_WIDTH: f32 = 560.0;
const CARD_HEIGHT: f32 = 440.0;
const CARD_PAD: f32 = 28.0;
const CLOSE_SIZE: f32 = 12.0;
const COVER_SIZE: f32 = 140.0;
const COVER_GAP: f32 = 28.0;
const FIELD_HEIGHT: f32 = 38.0;
const LABEL_WIDTH: f32 = 108.0;
const BUTTON_WIDTH: f32 = 92.0;
const BUTTON_HEIGHT: f32 = 30.0;
const FIELDS_WIDTH: f32 = CARD_WIDTH - CARD_PAD * 2.0 - COVER_SIZE - COVER_GAP;

/// The value of field `index`, in [`FIELD_LABELS`] order.
pub fn field_value(fields: &Metadata, index: usize) -> &str {
    match index {
        0 => &fields.artist,
        1 => &fields.title,
        2 => &fields.album,
        3 => &fields.year,
        4 => &fields.track,
        5 => &fields.comment,
        _ => &fields.genre,
    }
}

/// The same field, mutable, or `None` for an index past the last one.
pub fn field_value_mut(fields: &mut Metadata, index: usize) -> Option<&mut String> {
    match index {
        0 => Some(&mut fields.artist),
        1 => Some(&mut fields.title),
        2 => Some(&mut fields.album),
        3 => Some(&mut fields.year),
        4 => Some(&mut fields.track),
        5 => Some(&mut fields.comment),
        6 => Some(&mut fields.genre),
        _ => None,
    }
}

/// Applies one keystroke to a field being typed into. Backspace and Delete
/// remove the last character; every other key appends the character it typed
/// when the keystroke carries exactly one printable one. Named keys and
/// shortcuts return `None` and leave the text alone.
pub fn apply_text_key(text: &str, key: &str, key_char: Option<&str>) -> Option<String> {
    if key == "backspace" || key == "delete" {
        let mut next = text.to_string();
        next.pop();
        return Some(next);
    }
    let character = key_char.filter(|value| value.chars().count() == 1)?;
    let character = character.chars().next()?;
    if character.is_control() || text.chars().count() >= FIELD_EDIT_MAX {
        return None;
    }
    let mut next = text.to_string();
    next.push(character);
    Some(next)
}

impl SkaldApp {
    pub(crate) fn handle_editor_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.saving || !editor.loaded {
            return;
        }
        match key {
            "tab" => {
                let count = FIELD_LABELS.len();
                editor.focus = if modifiers.shift {
                    (editor.focus + count - 1) % count
                } else {
                    (editor.focus + 1) % count
                };
                cx.notify();
            }
            "enter" => self.save_metadata(cx),
            _ => {
                let Some(field) = field_value_mut(&mut editor.fields, editor.focus) else {
                    return;
                };
                if let Some(next) = apply_text_key(field, key, event.keystroke.key_char.as_deref())
                {
                    *field = next;
                    cx.notify();
                }
            }
        }
    }

    pub(crate) fn render_metadata_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let Some(editor) = self.editor.as_ref() else {
            return div().into_any_element();
        };
        let file_name = self
            .tracks
            .get(editor.index)
            .and_then(|track| track.path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "Track".to_string());

        let panel = div()
            .id("metadata-panel")
            .relative()
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .flex_shrink_0()
            .rounded(px(6.))
            .bg(palette.card)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("metadata-close")
                    .absolute()
                    .left(px(CARD_WIDTH - 36.))
                    .top(px(14.))
                    .w(px(CLOSE_SIZE))
                    .h(px(CLOSE_SIZE))
                    .rounded_full()
                    .bg(palette.close)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_metadata(cx))),
            )
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .p(px(CARD_PAD))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .pr(px(24.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.text)
                                    .child("Edit Metadata"),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .text_size(px(11.))
                                    .text_color(palette.muted)
                                    .truncate()
                                    .child(file_name),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(18.))
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .gap(px(COVER_GAP))
                            .child(div().w(px(FIELDS_WIDTH)).flex().flex_col().children(
                                (0..FIELD_LABELS.len()).map(|index| self.editor_field(index, cx)),
                            ))
                            .child(self.editor_cover(cx)),
                    )
                    .child(self.editor_footer(cx)),
            );

        // The scrim swallows clicks so the list behind cannot be reached, but
        // a stray click does not throw away a half-typed form: Cancel and Esc
        // are the ways out.
        div()
            .id("metadata-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            )
            .child(panel)
            .into_any_element()
    }

    fn editor_field(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let Some(editor) = self.editor.as_ref() else {
            return div().into_any_element();
        };
        let focused = editor.focus == index;
        let value = field_value(&editor.fields, index);
        let (shown, color) = if focused {
            (format!("{value}|"), palette.text)
        } else if value.is_empty() {
            ("—".to_string(), fade(palette.muted, 0.7))
        } else {
            (value.to_string(), fade(palette.text, 0.9))
        };

        div()
            .id(("metadata-field", index))
            .h(px(FIELD_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(if focused {
                palette.text
            } else {
                fade(palette.text, 0.16)
            })
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.set_editor_focus(index, cx)),
            )
            .child(
                div()
                    .w(px(LABEL_WIDTH))
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(FIELD_LABELS[index]),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(color)
                    .child(shown),
            )
            .into_any_element()
    }

    fn editor_cover(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let Some(editor) = self.editor.as_ref() else {
            return div().into_any_element();
        };
        let preview = match editor.preview.clone() {
            Some(image) => div()
                .size(px(COVER_SIZE))
                .rounded(px(4.))
                .overflow_hidden()
                .child(img(image).size_full().object_fit(ObjectFit::Cover)),
            None => div()
                .size(px(COVER_SIZE))
                .rounded(px(4.))
                .bg(palette.bar_fill)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(palette.muted)
                .child("No cover"),
        };

        let pick_label = if editor.has_cover {
            "Replace…"
        } else {
            "Add…"
        };
        let mut buttons = div()
            .mt(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .id("cover-pick")
                    .w_full()
                    .h(px(BUTTON_HEIGHT))
                    .rounded(px(3.))
                    .bg(palette.bar_fill)
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(palette.text)
                    .hover(|style| style.bg(palette.selected))
                    .on_click(cx.listener(|this, _, _, cx| this.pick_cover(cx)))
                    .child(pick_label),
            );
        if editor.has_cover {
            buttons = buttons.child(
                div()
                    .id("cover-remove")
                    .w_full()
                    .h(px(BUTTON_HEIGHT))
                    .rounded(px(3.))
                    .bg(palette.bar_fill)
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(palette.text)
                    .hover(|style| style.bg(palette.selected))
                    .on_click(cx.listener(|this, _, _, cx| this.remove_cover(cx)))
                    .child("Delete"),
            );
        }

        div()
            .w(px(COVER_SIZE))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(preview)
            .child(buttons)
            .into_any_element()
    }

    fn editor_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let Some(editor) = self.editor.as_ref() else {
            return div().into_any_element();
        };
        let (status, status_color) = match (&editor.error, editor.loaded) {
            (Some(error), _) => (error.clone(), palette.error),
            (None, false) => ("Loading tags…".to_string(), fade(palette.muted, 0.8)),
            (None, true) => (String::new(), fade(palette.muted, 0.8)),
        };
        let save_label = if editor.saving { "Saving…" } else { "Save" };

        div()
            .mt(px(16.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(status_color)
                    .child(status),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("metadata-save")
                            .w(px(BUTTON_WIDTH))
                            .h(px(BUTTON_HEIGHT))
                            .rounded(px(3.))
                            .bg(palette.bar_fill)
                            .cursor(CursorStyle::PointingHand)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .text_color(palette.text)
                            .hover(|style| style.bg(palette.selected))
                            .on_click(cx.listener(|this, _, _, cx| this.save_metadata(cx)))
                            .child(save_label),
                    )
                    .child(
                        div()
                            .id("metadata-cancel")
                            .w(px(BUTTON_WIDTH))
                            .h(px(BUTTON_HEIGHT))
                            .rounded(px(3.))
                            .bg(palette.bar_fill)
                            .cursor(CursorStyle::PointingHand)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .text_color(palette.text)
                            .hover(|style| style.bg(palette.selected))
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_metadata(cx)))
                            .child("Cancel"),
                    ),
            )
            .into_any_element()
    }
}
