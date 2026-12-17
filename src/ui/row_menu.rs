//! The right-click popup on a playlist row: one entry that opens the metadata
//! editor for the row it was opened on.

use crate::app::SkaldApp;
use gpui::prelude::*;
use gpui::{AnyElement, Context, CursorStyle, MouseButton, div, px};

/// The popup card's outer size, used by `SkaldApp` to keep the card inside the
/// window when it opens at the pointer.
pub const MENU_WIDTH: f32 = 168.0;
pub const MENU_HEIGHT: f32 = 36.0;
const MENU_PAD: f32 = 3.0;
const MENU_ENTRY_HEIGHT: f32 = 30.0;
const MENU_ENTRY_INSET: f32 = 10.0;

impl SkaldApp {
    pub(crate) fn render_row_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.row_menu.as_ref()?;
        let palette = self.palette();
        let index = menu.index;
        let left = f32::from(menu.position.x);
        let top = f32::from(menu.position.y);

        let card = div()
            .id("row-menu")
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
                    .id("row-menu-edit")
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
                        this.open_metadata_editor(index, cx);
                    }))
                    .child("Edit Metadata"),
            );

        let catcher = div()
            .id("row-menu-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_row_menu(cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.close_row_menu(cx)),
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
}
