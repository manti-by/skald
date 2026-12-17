//! The one flat track list, its header and the custom scrollbar.

use crate::app::{RowDrag, SkaldApp};
use crate::ui::theme::{
    COL_ALBUM, COL_ARTIST, COL_DURATION, COL_INDEX, COL_TITLE, LIST_INSET, PANEL_HEIGHT,
    ROW_HEIGHT, SCROLLBAR_THUMB_HEIGHT, SCROLLBAR_TOP, SCROLLBAR_WIDTH, VISIBLE_ROWS, fade,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, DragMoveEvent, FontWeight, MouseButton, Rgba, SharedString, Window, div,
    px,
};

impl SkaldApp {
    pub(crate) fn render_track_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let mut panel = div()
            .id("track-list")
            .relative()
            .w_full()
            .h(px(PANEL_HEIGHT))
            .flex_shrink_0()
            .rounded(px(4.))
            .bg(palette.panel)
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, cx| {
                this.scroll_by(event.delta, cx);
            }))
            .on_drag_move::<RowDrag>(cx.listener(|this, event: &DragMoveEvent<RowDrag>, _, cx| {
                let over_panel = event.bounds.contains(&event.event.position);
                let slot = over_panel.then(|| {
                    drop_slot(
                        f32::from(event.event.position.y),
                        f32::from(event.bounds.origin.y),
                        this.scroll,
                        this.tracks.len(),
                    )
                });
                if this.drop_slot != slot {
                    this.drop_slot = slot;
                    cx.notify();
                }
            }))
            .on_drop::<RowDrag>(cx.listener(|this, drag: &RowDrag, _, cx| {
                let slot = this.drop_slot.take().unwrap_or(drag.index);
                this.drop_rows(drag.index, slot, cx);
            }));

        panel = panel.child(
            div()
                .h(px(ROW_HEIGHT))
                .flex_shrink_0()
                .flex()
                .items_center()
                .pl(px(LIST_INSET))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.muted)
                .child(header_cell("Index", COL_INDEX))
                .child(header_cell("Artist", COL_ARTIST))
                .child(header_cell("Title", COL_TITLE))
                .child(header_cell("Album", COL_ALBUM))
                .child(header_cell("Duration", COL_DURATION))
                .child(header_cell("Bitrate", 0.0)),
        );

        if self.tracks.is_empty() {
            panel = panel.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(fade(palette.muted, 0.8))
                    .child(if self.loading > 0 {
                        "Scanning your library…"
                    } else {
                        "No tracks yet"
                    }),
            );
        } else {
            let end = (self.scroll + VISIBLE_ROWS).min(self.tracks.len());
            for index in self.scroll..end {
                panel = panel.child(self.track_row(index, cx));
            }
        }

        if let Some(slot) = self.drop_slot
            && (self.scroll..=self.scroll + VISIBLE_ROWS).contains(&slot)
        {
            panel = panel.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(ROW_HEIGHT + (slot - self.scroll) as f32 * ROW_HEIGHT))
                    .h(px(1.))
                    .bg(palette.muted),
            );
        }

        if self.tracks.len() > VISIBLE_ROWS {
            panel = panel.child(self.scrollbar());
        }

        panel.into_any_element()
    }

    fn track_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let track = &self.tracks[index];
        let selected = self.selected.contains(&index);
        let current = self.current == Some(index);
        let label = SharedString::from(track.title.clone());

        let mut row = div()
            .id(SharedString::from(format!("row-{index}")))
            .h(px(ROW_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .pl(px(LIST_INSET))
            .text_size(px(13.))
            .text_color(palette.text)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.click_row(index, event.modifiers, event.click_count, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.open_row_menu(index, event.position, window, cx);
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.collapse_selection(index, cx);
            }));

        if selected || current {
            row = row.bg(palette.selected);
        } else {
            row = row.hover(|style| style.bg(palette.hover));
        }

        row = row.on_drag(
            RowDrag { index, label },
            move |drag, _offset, _window, cx| {
                cx.new(|_| RowDragPreview {
                    label: drag.label.clone(),
                    text: palette.text,
                    card: palette.card,
                })
            },
        );

        row.child(text_cell((index + 1).to_string(), COL_INDEX))
            .child(text_cell(track.display_artist().to_string(), COL_ARTIST))
            .child(text_cell(track.title.clone(), COL_TITLE))
            .child(text_cell(track.display_album().to_string(), COL_ALBUM))
            .child(text_cell(track.duration_label(), COL_DURATION))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(if track.bitrate_kbps > 0 {
                        track.bitrate_kbps.to_string()
                    } else {
                        "—".to_string()
                    }),
            )
            .into_any_element()
    }

    fn scrollbar(&self) -> AnyElement {
        let palette = self.palette();
        let track_height = PANEL_HEIGHT - SCROLLBAR_TOP;
        let max_scroll = self.max_scroll();
        let thumb_height = SCROLLBAR_THUMB_HEIGHT;
        let travel = (track_height - thumb_height).max(0.0);
        let thumb_top = if max_scroll == 0 {
            0.0
        } else {
            travel * self.scroll as f32 / max_scroll as f32
        };

        div()
            .absolute()
            .top(px(SCROLLBAR_TOP))
            .right_0()
            .w(px(SCROLLBAR_WIDTH))
            .h(px(track_height))
            .bg(palette.scroll_track)
            .child(
                div()
                    .absolute()
                    .top(px(thumb_top))
                    .left_0()
                    .w(px(SCROLLBAR_WIDTH))
                    .h(px(thumb_height))
                    .rounded(px(3.))
                    .bg(palette.scroll_thumb),
            )
            .into_any_element()
    }
}

fn header_cell(label: &'static str, width: f32) -> AnyElement {
    let mut cell = div().h_full().flex().items_center().truncate();
    if width > 0.0 {
        cell = cell.w(px(width));
    } else {
        cell = cell.flex_1().min_w_0();
    }
    cell.child(label).into_any_element()
}

fn text_cell(value: String, width: f32) -> AnyElement {
    div()
        .w(px(width))
        .flex_shrink_0()
        .truncate()
        .child(value)
        .into_any_element()
}

/// The ghost row that follows the pointer while a track is dragged.
struct RowDragPreview {
    label: SharedString,
    text: Rgba,
    card: Rgba,
}

impl Render for RowDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(COL_ARTIST + COL_TITLE))
            .px(px(LIST_INSET))
            .py(px(6.))
            .rounded(px(3.))
            .truncate()
            .bg(self.card)
            .text_size(px(13.))
            .text_color(self.text)
            .child(self.label.clone())
    }
}

/// Insertion slot for a pointer at window-space `y` over a panel whose top edge
/// is `panel_top`. The header and the blank strip below the last visible row
/// both stay inside the window, so the slot always names a row the user can
/// see: zero is the top of the playlist, `count` the end.
fn drop_slot(y: f32, panel_top: f32, scroll: usize, count: usize) -> usize {
    let rows = (y - panel_top - ROW_HEIGHT) / ROW_HEIGHT;
    let slot = (scroll as f32 + rows).round();
    let last_visible = (scroll + VISIBLE_ROWS).min(count);
    slot.clamp(scroll as f32, last_visible as f32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: f32 = 100.0;

    #[test]
    fn the_header_and_the_top_half_insert_above_the_first_row() {
        assert_eq!(drop_slot(TOP + 4.0, TOP, 0, 10), 0);
        assert_eq!(
            drop_slot(TOP + ROW_HEIGHT + ROW_HEIGHT / 3.0, TOP, 0, 10),
            0
        );
    }

    #[test]
    fn the_bottom_half_of_a_row_inserts_after_it() {
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 1.8, TOP, 0, 10), 1);
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 2.8, TOP, 0, 10), 2);
    }

    #[test]
    fn a_scrolled_list_offsets_the_slot() {
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 1.8, TOP, 5, 30), 6);
    }

    #[test]
    fn the_slot_stops_at_the_end_of_the_playlist() {
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 12.0, TOP, 0, 4), 4);
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 40.0, TOP, 20, 30), 30);
    }

    #[test]
    fn an_empty_playlist_has_a_single_slot() {
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 3.0, TOP, 0, 0), 0);
    }

    #[test]
    fn the_header_and_the_blank_strip_stay_inside_the_window() {
        // Scrolled down, the header still means the top of the visible window.
        assert_eq!(drop_slot(TOP + 4.0, TOP, 5, 30), 5);
        // The 37px strip below the tenth row is the end of the viewport, not
        // an eleventh slot the hairline cannot show.
        assert_eq!(drop_slot(TOP + ROW_HEIGHT * 11.5, TOP, 0, 30), 10);
    }
}
