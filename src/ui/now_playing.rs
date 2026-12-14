//! Now-playing line, play/pause, volume and the seek bar.

use crate::app::{SkaldApp, Slider};
use crate::library::format_clock;
use crate::ui::theme::{GAP, PAD_X, Palette, SIDEBAR_WIDTH, fade};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, CursorStyle, FontWeight, MouseButton, PathBuilder, div, point, px,
    quad, relative, size,
};

pub const VOLUME_WIDTH: f32 = 224.0;

/// Visible track height; the UX rules keep it between 4 and 6 px.
pub const TRACK_HEIGHT: f32 = 6.0;
/// Visible thumb diameter, between 16 and 24 px.
pub const THUMB_SIZE: f32 = 16.0;
/// Invisible interactive container, at least 32 px tall on desktop.
pub const HIT_HEIGHT: f32 = 32.0;
/// How far the hover halo reaches past the thumb on each side.
pub const HALO_GROW: f32 = 6.0;
/// Gap between the thumb and the live value chip, 12 to 16 px.
pub const TOOLTIP_GAP: f32 = 14.0;
/// Fixed column the chip is centred in, so it never needs text measurement.
pub const TOOLTIP_COLUMN: f32 = 120.0;

pub const VOLUME_FIELD_WIDTH: f32 = 44.0;
pub const FIELD_GAP: f32 = 8.0;

/// ArrowLeft / ArrowRight on the volume bar.
pub const VOLUME_STEP: f32 = 0.01;
/// PageUp / PageDown on the volume bar.
pub const VOLUME_PAGE: f32 = 0.10;
/// ArrowLeft / ArrowRight on the seek bar, in seconds.
pub const SEEK_STEP: f64 = 5.0;
/// PageUp / PageDown on the seek bar, in seconds.
pub const SEEK_PAGE: f64 = 30.0;

pub const VOLUME_EDIT_MAX: usize = 3;
pub const CLOCK_EDIT_MAX: usize = 8;

/// Where a window-space x lands on a bar that starts at `left` and is `width` wide.
pub fn fraction_at(x: f32, left: f32, width: f32) -> f32 {
    ((x - left) / width.max(1.0)).clamp(0.0, 1.0)
}

/// One keyboard step on a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Small(i32),
    Large(i32),
    Min,
    Max,
}

/// The step a key performs, or `None` for keys the sliders ignore.
pub fn step_for_key(key: &str) -> Option<Step> {
    match key {
        "left" => Some(Step::Small(-1)),
        "right" => Some(Step::Small(1)),
        "pagedown" => Some(Step::Large(-1)),
        "pageup" => Some(Step::Large(1)),
        "home" => Some(Step::Min),
        "end" => Some(Step::Max),
        _ => None,
    }
}

/// Applies one keyboard step and keeps the result inside `min..=max`.
pub fn apply_step(value: f64, min: f64, max: f64, step: Step, small: f64, large: f64) -> f64 {
    let next = match step {
        Step::Small(direction) => value + small * f64::from(direction),
        Step::Large(direction) => value + large * f64::from(direction),
        Step::Min => min,
        Step::Max => max,
    };
    next.clamp(min, max)
}

/// The live label for the volume bar, for example `80%`.
pub fn volume_label(volume: f32) -> String {
    format!("{}%", (volume.clamp(0.0, 1.0) * 100.0).round())
}

/// Reads a typed percentage back into a 0..=1 volume.
pub fn parse_volume_percent(text: &str) -> Option<f32> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let percent: f32 = text.parse().ok()?;
    Some((percent / 100.0).clamp(0.0, 1.0))
}

/// Reads `ss`, `m:ss` or `h:mm:ss` back into seconds.
pub fn parse_clock(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() || text.split(':').count() > 3 {
        return None;
    }
    let mut seconds = 0.0;
    for part in text.split(':') {
        if part.is_empty() || part.len() > 2 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(seconds)
}

/// Applies one key to a value being typed. Digits append, `:` appends when the
/// field shows a clock, and backspace removes the last character.
pub fn edit_text(text: &str, key: &str, max_len: usize, allow_colon: bool) -> Option<String> {
    if key == "backspace" || key == "delete" {
        let mut next = text.to_string();
        next.pop();
        return Some(next);
    }
    let character = if allow_colon && key == ":" {
        ':'
    } else if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
        key.chars().next()?
    } else {
        return None;
    };
    if text.chars().count() >= max_len {
        return Some(text.to_string());
    }
    let mut next = text.to_string();
    next.push(character);
    Some(next)
}

/// The visible parts of a slider: track, fill, thumb, halo and live value chip.
/// The halo marks hover, drag and keyboard focus; the chip only speaks for
/// hover and drag, so a focused slider does not keep a tooltip on screen.
fn slider_parts(
    fraction: f32,
    halo: bool,
    chip: bool,
    dragging: bool,
    palette: Palette,
    tooltip: String,
) -> AnyElement {
    let halo_size = THUMB_SIZE + 2.0 * HALO_GROW;
    let mut handle = div()
        .absolute()
        .left(relative(fraction))
        .top_0()
        .h_full()
        .w(px(0.));

    if halo {
        handle = handle.child(
            div()
                .absolute()
                .left(px(-halo_size / 2.0))
                .top(px(TRACK_HEIGHT / 2.0 - halo_size / 2.0))
                .size(px(halo_size))
                .rounded_full()
                .bg(fade(palette.text, 0.18)),
        );
    }

    handle = handle.child(
        div()
            .absolute()
            .left(px(-THUMB_SIZE / 2.0))
            .top(px(TRACK_HEIGHT / 2.0 - THUMB_SIZE / 2.0))
            .size(px(THUMB_SIZE))
            .rounded_full()
            // A soft grey thumb, never pure white or black, so it reads on
            // both the track and the blurred cover.
            .bg(palette.thumb)
            .cursor(if dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            }),
    );

    if chip {
        handle = handle.child(gpui::deferred(
            div()
                .absolute()
                .bottom(px(TRACK_HEIGHT / 2.0 + THUMB_SIZE / 2.0 + TOOLTIP_GAP))
                .left(px(-TOOLTIP_COLUMN / 2.0))
                .w(px(TOOLTIP_COLUMN))
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(3.))
                        .bg(palette.card)
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .text_color(palette.text)
                        .whitespace_nowrap()
                        .child(tooltip),
                ),
        ));
    }

    div()
        .relative()
        .h(px(TRACK_HEIGHT))
        .w_full()
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .rounded(px(TRACK_HEIGHT / 2.0))
                .bg(palette.scroll_track),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .h_full()
                .w(relative(fraction))
                .rounded(px(TRACK_HEIGHT / 2.0))
                .bg(palette.bar_fill),
        )
        .child(handle)
        .into_any_element()
}

impl SkaldApp {
    pub(crate) fn render_main(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let track_list = self.render_track_list(cx);

        div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .child(track_list)
            .child(
                div()
                    .mt(px(48.))
                    .h(px(45.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .child(self.now_playing_text())
                    .child(self.play_button(cx))
                    .child(div().flex_1())
                    .child(self.volume_field(cx))
                    .child(self.volume_bar(cx)),
            )
            .child(div().flex_1())
            .child(
                div()
                    .h(px(12.))
                    .flex_shrink_0()
                    .flex()
                    .items_end()
                    .justify_between()
                    .text_size(px(10.))
                    .text_color(palette.backdrop_muted)
                    .child(self.position_field(cx))
                    .child(div().child(format_clock(self.duration()))),
            )
            .child(div().h(px(6.)).flex_shrink_0())
            .child(self.progress_bar(cx))
            .into_any_element()
    }

    fn now_playing_text(&self) -> AnyElement {
        let palette = self.palette();
        let (title, detail, error) = match self.current.and_then(|index| self.tracks.get(index)) {
            Some(track) => (
                format!("{} - {}", track.display_artist(), track.title),
                track.format_label(),
                false,
            ),
            None => (
                "Nothing playing".to_string(),
                if self.loading > 0 {
                    "Scanning your library…".to_string()
                } else {
                    "Add a folder or some files to begin".to_string()
                },
                false,
            ),
        };

        let detail = match (&self.audio_error, error) {
            (Some(message), _) => (message.clone(), true),
            (None, _) => (detail, false),
        };

        div()
            .w(px(380.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .text_size(px(18.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(palette.text)
                    .truncate()
                    .child(title),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .text_color(if detail.1 {
                        palette.error
                    } else {
                        palette.backdrop_muted
                    })
                    .truncate()
                    .child(detail.0),
            )
            .into_any_element()
    }

    fn play_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let playing = self.is_playing();
        let enabled = self.current.is_some() || !self.selected.is_empty();
        let color = if enabled {
            fade(palette.text, 0.82)
        } else {
            fade(palette.text, 0.25)
        };

        div()
            .id("play-pause")
            .w(px(36.))
            .h(px(34.))
            .flex_shrink_0()
            .cursor(gpui::CursorStyle::PointingHand)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_playback(cx)))
            .child(
                gpui::canvas(
                    move |_, _, _| {},
                    move |bounds, _, window, _| {
                        let origin = bounds.origin;
                        if playing {
                            let bar = Bounds {
                                origin: origin + point(px(9.), px(4.)),
                                size: size(px(7.), px(26.)),
                            };
                            window.paint_quad(quad(
                                bar,
                                px(1.),
                                color,
                                px(0.),
                                gpui::transparent_black(),
                                Default::default(),
                            ));
                            let bar = Bounds {
                                origin: origin + point(px(21.), px(4.)),
                                size: size(px(7.), px(26.)),
                            };
                            window.paint_quad(quad(
                                bar,
                                px(1.),
                                color,
                                px(0.),
                                gpui::transparent_black(),
                                Default::default(),
                            ));
                        } else {
                            let mut builder = PathBuilder::fill();
                            builder.move_to(origin + point(px(10.), px(4.)));
                            builder.line_to(origin + point(px(30.), px(17.)));
                            builder.line_to(origin + point(px(10.), px(30.)));
                            builder.close();
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, color);
                            }
                        }
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    /// Editable volume percentage, just left of the bar so the bar keeps its
    /// place in the design frame.
    fn volume_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let editing = self.slider_edit == Some(Slider::Volume);
        let text = if editing {
            format!("{}|", self.slider_edit_text)
        } else {
            volume_label(self.settings.volume)
        };

        div()
            .id("volume-field")
            .w(px(VOLUME_FIELD_WIDTH))
            .mr(px(FIELD_GAP))
            .flex_shrink_0()
            .flex()
            .justify_end()
            .text_size(px(11.))
            .text_color(if editing {
                palette.text
            } else {
                palette.backdrop_muted
            })
            .border_b_1()
            .border_color(if editing {
                palette.text
            } else {
                fade(palette.text, 0.0)
            })
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.begin_slider_edit(Slider::Volume, cx)),
            )
            .child(text)
            .into_any_element()
    }

    fn volume_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let fraction = self.settings.volume.clamp(0.0, 1.0);
        let halo = self.slider_active(Slider::Volume);
        let dragging = self.drag == Some(Slider::Volume);
        let chip = self.slider_hover == Some(Slider::Volume) || dragging;

        div()
            .id("volume")
            .relative()
            .w(px(VOLUME_WIDTH))
            .h(px(HIT_HEIGHT))
            .flex_shrink_0()
            .cursor(CursorStyle::PointingHand)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.set_slider_hover(Slider::Volume, *hovered, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    this.begin_slider_drag(Slider::Volume, event.position.x, window, cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px((HIT_HEIGHT - TRACK_HEIGHT) / 2.0))
                    .w_full()
                    .child(slider_parts(
                        fraction,
                        halo,
                        chip,
                        dragging,
                        palette,
                        volume_label(fraction),
                    )),
            )
            .into_any_element()
    }

    fn progress_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let duration = self.duration();
        let fraction = if duration > 0.0 {
            (self.position / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let halo = self.slider_active(Slider::Progress);
        let dragging = self.drag == Some(Slider::Progress);
        let chip = self.slider_hover == Some(Slider::Progress) || dragging;

        // The wrapper keeps the visible track where the design frame puts it;
        // the taller hit container grows down into the bottom gutter so it never
        // covers the editable time label above it.
        div()
            .relative()
            .mx(px(1.))
            .h(px(TRACK_HEIGHT))
            .flex_shrink_0()
            .child(
                div()
                    .id("progress")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(HIT_HEIGHT))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        this.set_slider_hover(Slider::Progress, *hovered, cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            this.begin_slider_drag(Slider::Progress, event.position.x, window, cx);
                        }),
                    )
                    .child(slider_parts(
                        fraction,
                        halo,
                        chip,
                        dragging,
                        palette,
                        format_clock(self.position),
                    )),
            )
            .into_any_element()
    }

    /// Editable elapsed time; the row it sits in owns the 10px label style.
    fn position_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let editing = self.slider_edit == Some(Slider::Progress);
        let focused = self.slider_focus == Some(Slider::Progress);
        let text = if editing {
            format!("{}|", self.slider_edit_text)
        } else {
            format_clock(self.position)
        };

        div()
            .id("position-field")
            .flex_shrink_0()
            .text_color(if editing || focused {
                palette.text
            } else {
                palette.backdrop_muted
            })
            .border_b_1()
            .border_color(if editing || focused {
                palette.text
            } else {
                fade(palette.text, 0.0)
            })
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.begin_slider_edit(Slider::Progress, cx)),
            )
            .child(text)
            .into_any_element()
    }
}

/// Main-column left edge and width in window coordinates.
pub fn main_x(viewport_width: f32) -> (f32, f32) {
    let left = PAD_X + SIDEBAR_WIDTH + GAP;
    let width = (viewport_width - PAD_X * 2.0 - SIDEBAR_WIDTH - GAP).max(0.0);
    (left, width)
}

/// Volume slider left edge in window coordinates.
pub fn volume_x(viewport_width: f32) -> f32 {
    viewport_width - PAD_X - VOLUME_WIDTH
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::FRAME_WIDTH;

    #[test]
    fn main_column_matches_the_design_frame() {
        let (left, width) = main_x(FRAME_WIDTH);
        assert_eq!(left, 482.0);
        assert_eq!(width, 761.0);
        assert_eq!(volume_x(FRAME_WIDTH), 1019.0);
    }

    /// Asserts the geometry the UX rules ask for, given the constants.
    fn check_slider_geometry(track: f32, thumb: f32, hit: f32, gap: f32, grow: f32, column: f32) {
        assert!((4.0..=6.0).contains(&track), "track {track}");
        assert!((16.0..=24.0).contains(&thumb), "thumb {thumb}");
        assert!(hit >= 32.0, "hit area {hit}");
        assert!((12.0..=16.0).contains(&gap), "gap {gap}");
        assert!(grow > 0.0, "halo {grow}");
        assert!(column >= thumb, "column {column}");
    }

    #[test]
    fn slider_geometry_follows_the_ux_rules() {
        check_slider_geometry(
            TRACK_HEIGHT,
            THUMB_SIZE,
            HIT_HEIGHT,
            TOOLTIP_GAP,
            HALO_GROW,
            TOOLTIP_COLUMN,
        );
    }

    #[test]
    fn the_track_maps_x_to_a_clamped_fraction() {
        assert_eq!(fraction_at(100.0, 100.0, 200.0), 0.0);
        assert_eq!(fraction_at(200.0, 100.0, 200.0), 0.5);
        assert_eq!(fraction_at(300.0, 100.0, 200.0), 1.0);
        assert_eq!(fraction_at(50.0, 100.0, 200.0), 0.0);
        assert_eq!(fraction_at(900.0, 100.0, 200.0), 1.0);
        assert_eq!(fraction_at(150.0, 100.0, 0.0), 1.0);
    }

    #[test]
    fn keyboard_steps_cover_the_slider_keys() {
        assert_eq!(step_for_key("left"), Some(Step::Small(-1)));
        assert_eq!(step_for_key("right"), Some(Step::Small(1)));
        assert_eq!(step_for_key("pageup"), Some(Step::Large(1)));
        assert_eq!(step_for_key("pagedown"), Some(Step::Large(-1)));
        assert_eq!(step_for_key("home"), Some(Step::Min));
        assert_eq!(step_for_key("end"), Some(Step::Max));
        assert_eq!(step_for_key("space"), None);
    }

    #[test]
    fn a_step_stays_inside_the_bounds() {
        let close = |left: f64, right: f64| (left - right).abs() < 1e-9;
        assert!(close(
            apply_step(0.5, 0.0, 1.0, Step::Small(1), 0.01, 0.1),
            0.51
        ));
        assert!(close(
            apply_step(0.5, 0.0, 1.0, Step::Large(-1), 0.01, 0.1),
            0.4
        ));
        assert_eq!(apply_step(1.0, 0.0, 1.0, Step::Small(1), 0.01, 0.1), 1.0);
        assert_eq!(apply_step(0.0, 0.0, 1.0, Step::Small(-1), 0.01, 0.1), 0.0);
        assert_eq!(apply_step(12.0, 0.0, 60.0, Step::Min, 5.0, 30.0), 0.0);
        assert_eq!(apply_step(12.0, 0.0, 60.0, Step::Max, 5.0, 30.0), 60.0);
    }

    #[test]
    fn volume_percentages_round_trip() {
        assert_eq!(volume_label(0.8), "80%");
        assert_eq!(volume_label(1.0), "100%");
        assert_eq!(volume_label(0.0), "0%");
        assert_eq!(parse_volume_percent("80"), Some(0.8));
        assert_eq!(parse_volume_percent("100"), Some(1.0));
        assert_eq!(parse_volume_percent("0"), Some(0.0));
        assert_eq!(parse_volume_percent("1000"), Some(1.0));
        assert_eq!(parse_volume_percent("abc"), None);
        assert_eq!(parse_volume_percent(""), None);
    }

    #[test]
    fn clocks_accept_seconds_and_colons() {
        assert_eq!(parse_clock("83"), Some(83.0));
        assert_eq!(parse_clock("1:23"), Some(83.0));
        assert_eq!(parse_clock("1:02:03"), Some(3723.0));
        assert_eq!(parse_clock("x"), None);
        assert_eq!(parse_clock(""), None);
        assert_eq!(parse_clock("1:2:3:4"), None);
    }

    #[test]
    fn typed_values_accept_digits_and_backspace() {
        assert_eq!(edit_text("", "1", 3, false).as_deref(), Some("1"));
        assert_eq!(edit_text("1", "2", 3, false).as_deref(), Some("12"));
        assert_eq!(edit_text("12", "3", 3, false).as_deref(), Some("123"));
        assert_eq!(edit_text("123", "4", 3, false).as_deref(), Some("123"));
        assert_eq!(
            edit_text("123", "backspace", 3, false).as_deref(),
            Some("12")
        );
        assert_eq!(edit_text("1", "a", 3, false), None);
        assert_eq!(edit_text("1", ":", 8, false), None);
        assert_eq!(edit_text("1", ":", 8, true).as_deref(), Some("1:"));
    }
}
