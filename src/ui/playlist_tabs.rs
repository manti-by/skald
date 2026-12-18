//! The playlist tabs above the track list: the strip, the right-click menu
//! with **Rename**, and the rename modal.
//!
//! The tab width is fixed so the drop slot is a pure function of the pointer's
//! x, the same way `drop_slot` reads a row drag in `track_list.rs`.

use crate::app::SkaldApp;
use crate::ui::row_menu::MENU_WIDTH;
use crate::ui::theme::{TAB_CLOSE_SIZE, TAB_WIDTH, TABS_GAP, TABS_HEIGHT, fade};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, CursorStyle, DragMoveEvent, FontWeight, MouseButton, Rgba, SharedString,
    Window, div, px,
};

const ADD_WIDTH: f32 = 28.0;
const ADD_GLYPH: &str = "+";
const CLOSE_GLYPH: &str = "×";
const TAB_PAD: f32 = 10.0;
const TAB_GAP: f32 = 2.0;
const MENU_PAD: f32 = 3.0;
const MENU_ENTRY_HEIGHT: f32 = 30.0;
const MENU_ENTRY_INSET: f32 = 10.0;
const RENAME_WIDTH: f32 = 420.0;
const RENAME_HEIGHT: f32 = 152.0;
const RENAME_PAD: f32 = 24.0;
const RENAME_FIELD_HEIGHT: f32 = 38.0;
const BUTTON_WIDTH: f32 = 92.0;
const BUTTON_HEIGHT: f32 = 30.0;
const CLOSE_DOT_SIZE: f32 = 12.0;

/// What a tab carries while it is dragged along the strip.
pub struct TabDrag {
    pub index: usize,
    pub label: SharedString,
}

/// Insertion slot for a pointer at window-space `x` over a strip whose left
/// edge is `strip_left`. Zero is before the first tab and `count` the end.
pub fn tab_slot(x: f32, strip_left: f32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let slot = ((x - strip_left) / TAB_WIDTH).round();
    slot.clamp(0.0, count as f32) as usize
}

impl SkaldApp {
    pub(crate) fn render_playlist_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let count = self.playlists.len();

        let mut strip = div()
            .id("playlist-tabs")
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h(px(TABS_HEIGHT))
            .overflow_x_hidden()
            .on_drag_move::<TabDrag>(cx.listener(|this, event: &DragMoveEvent<TabDrag>, _, cx| {
                let over_strip = event.bounds.contains(&event.event.position);
                let slot = over_strip.then(|| {
                    tab_slot(
                        f32::from(event.event.position.x),
                        f32::from(event.bounds.origin.x),
                        this.playlists.len(),
                    )
                });
                if this.tab_drop_slot != slot {
                    this.tab_drop_slot = slot;
                    cx.notify();
                }
            }))
            .on_drop::<TabDrag>(cx.listener(|this, drag: &TabDrag, _, cx| {
                let slot = this.tab_drop_slot.take().unwrap_or(drag.index);
                this.move_playlist(drag.index, slot, cx);
            }))
            .children((0..count).map(|index| self.playlist_tab(index, cx)));

        if let Some(slot) = self.tab_drop_slot {
            strip = strip.child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(slot as f32 * TAB_WIDTH))
                    .w(px(1.))
                    .h(px(TABS_HEIGHT))
                    .bg(palette.muted),
            );
        }

        let add = div()
            .id("playlist-add")
            .w(px(ADD_WIDTH))
            .h(px(TABS_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .cursor(CursorStyle::PointingHand)
            .text_size(px(14.))
            .text_color(palette.muted)
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(|this, _, _, cx| this.add_playlist(cx)))
            .child(ADD_GLYPH);

        div()
            .flex()
            .flex_shrink_0()
            .h(px(TABS_HEIGHT))
            .mb(px(TABS_GAP))
            .gap(px(TAB_GAP))
            .child(strip)
            .child(add)
            .into_any_element()
    }

    fn playlist_tab(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let Some(playlist) = self.playlists.get(index) else {
            return div().into_any_element();
        };
        let active = index == self.active;
        let label = SharedString::from(playlist.name.clone());

        let mut tab = div()
            .id(SharedString::from(format!("playlist-tab-{index}")))
            .relative()
            .w(px(TAB_WIDTH))
            .h(px(TABS_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(TAB_PAD / 2.0))
            .px(px(TAB_PAD))
            .rounded_t(px(4.))
            .text_size(px(12.))
            .text_color(if active { palette.text } else { palette.muted })
            .cursor(CursorStyle::PointingHand)
            .on_click(cx.listener(move |this, _, _, cx| this.activate_playlist(index, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.open_tab_menu(index, event.position, window, cx);
                }),
            )
            .on_drag(
                TabDrag {
                    index,
                    label: label.clone(),
                },
                move |drag, _offset, _window, cx| {
                    cx.new(|_| TabDragPreview {
                        label: drag.label.clone(),
                        text: palette.text,
                        card: palette.card,
                    })
                },
            );

        if active {
            tab = tab.bg(palette.selected);
        } else {
            tab = tab.bg(palette.panel).hover(|style| style.bg(palette.hover));
        }

        tab.child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                div()
                    .id(SharedString::from(format!("playlist-tab-close-{index}")))
                    .w(px(TAB_CLOSE_SIZE))
                    .h(px(TAB_CLOSE_SIZE))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .text_size(px(12.))
                    .line_height(px(TAB_CLOSE_SIZE))
                    .text_color(fade(palette.text, 0.6))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|style| style.bg(palette.hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.stop_propagation()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_playlist(index, cx);
                    }))
                    .child(CLOSE_GLYPH),
            )
            .into_any_element()
    }

    pub(crate) fn render_tab_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.tab_menu.as_ref()?;
        let palette = self.palette();
        let index = menu.index;
        let left = f32::from(menu.position.x);
        let top = f32::from(menu.position.y);

        let card = div()
            .id("tab-menu")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(MENU_WIDTH))
            .p(px(MENU_PAD))
            .rounded(px(4.))
            .bg(palette.card)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("tab-menu-rename")
                    .h(px(MENU_ENTRY_HEIGHT))
                    .w_full()
                    .flex()
                    .items_center()
                    .px(px(MENU_ENTRY_INSET))
                    .rounded(px(3.))
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(12.))
                    .text_color(palette.text)
                    .hover(|style| style.bg(palette.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_rename(index, cx);
                    }))
                    .child("Rename"),
            );

        let catcher = div()
            .id("tab-menu-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_tab_menu(cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.close_tab_menu(cx)),
            );

        Some(
            gpui::deferred(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(catcher)
                    .child(card),
            )
            .into_any_element(),
        )
    }

    pub(crate) fn render_rename_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let Some(rename) = self.rename.as_ref() else {
            return div().into_any_element();
        };
        let shown = format!("{}|", rename.text);

        let panel = div()
            .id("rename-panel")
            .relative()
            .w(px(RENAME_WIDTH))
            .h(px(RENAME_HEIGHT))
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
                    .id("rename-close")
                    .absolute()
                    .left(px(RENAME_WIDTH - 36.))
                    .top(px(14.))
                    .w(px(CLOSE_DOT_SIZE))
                    .h(px(CLOSE_DOT_SIZE))
                    .rounded_full()
                    .bg(palette.close)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.close_rename(cx))),
            )
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .p(px(RENAME_PAD))
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.text)
                            .child("Rename Playlist"),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .h(px(RENAME_FIELD_HEIGHT))
                            .w_full()
                            .flex()
                            .items_center()
                            .border_b_1()
                            .border_color(palette.text)
                            .cursor(CursorStyle::IBeam)
                            .text_size(px(13.))
                            .text_color(palette.text)
                            .truncate()
                            .child(shown),
                    )
                    .child(
                        div()
                            .mt(px(18.))
                            .flex()
                            .flex_shrink_0()
                            .justify_end()
                            .gap(px(10.))
                            .child(
                                div()
                                    .id("rename-save")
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
                                    .on_click(cx.listener(|this, _, _, cx| this.commit_rename(cx)))
                                    .child("Save"),
                            )
                            .child(
                                div()
                                    .id("rename-cancel")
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
                                    .on_click(cx.listener(|this, _, _, cx| this.close_rename(cx)))
                                    .child("Cancel"),
                            ),
                    ),
            );

        // The scrim swallows clicks so the list behind cannot be reached, but a
        // stray click does not throw away the typed name: Cancel, the close dot
        // and Esc are the ways out.
        div()
            .id("rename-scrim")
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
}

/// The ghost tab that follows the pointer while a tab is dragged.
struct TabDragPreview {
    label: SharedString,
    text: Rgba,
    card: Rgba,
}

impl Render for TabDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(TAB_WIDTH))
            .px(px(TAB_PAD))
            .py(px(4.))
            .rounded(px(3.))
            .truncate()
            .bg(self.card)
            .text_size(px(12.))
            .text_color(self.text)
            .child(self.label.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::row_menu::{MENU_HEIGHT, MENU_WIDTH};
    use crate::ui::theme::{FRAME_HEIGHT, FRAME_WIDTH};

    const LEFT: f32 = 482.0;

    #[test]
    fn the_left_half_of_a_tab_inserts_before_it() {
        assert_eq!(tab_slot(LEFT + 1.0, LEFT, 4), 0);
        assert_eq!(tab_slot(LEFT + TAB_WIDTH * 1.4, LEFT, 4), 1);
    }

    #[test]
    fn the_right_half_of_a_tab_inserts_after_it() {
        assert_eq!(tab_slot(LEFT + TAB_WIDTH * 0.8, LEFT, 4), 1);
        assert_eq!(tab_slot(LEFT + TAB_WIDTH * 2.7, LEFT, 4), 3);
    }

    #[test]
    fn the_slot_stops_at_both_ends() {
        assert_eq!(tab_slot(LEFT - 200.0, LEFT, 4), 0);
        assert_eq!(tab_slot(LEFT + TAB_WIDTH * 99.0, LEFT, 4), 4);
    }

    #[test]
    fn an_empty_strip_has_a_single_slot() {
        assert_eq!(tab_slot(LEFT + TAB_WIDTH, LEFT, 0), 0);
    }

    #[test]
    fn the_tab_menu_and_rename_modal_fit_inside_the_design_frame() {
        const {
            assert!(MENU_WIDTH > 0.0);
            assert!(MENU_HEIGHT > 0.0);
            assert!(MENU_WIDTH <= FRAME_WIDTH);
            assert!(MENU_HEIGHT <= FRAME_HEIGHT);
            assert!(RENAME_WIDTH > 0.0);
            assert!(RENAME_HEIGHT > 0.0);
            assert!(RENAME_WIDTH <= FRAME_WIDTH);
            assert!(RENAME_HEIGHT <= FRAME_HEIGHT);
        }
    }
}
