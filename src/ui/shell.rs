//! The window skeleton: blurred backdrop, tint, and the two-column stage.

use crate::player::spectrum::ROWS;
use crate::ui::theme::{GAP, PAD_BOTTOM, PAD_TOP, PAD_X, SIDEBAR_WIDTH};
use gpui::prelude::*;
use gpui::{
    AnyElement, Div, ObjectFit, RenderImage, div, img, linear_color_stop, linear_gradient, px,
};
use image::{Frame, RgbaImage};
use std::collections::VecDeque;
use std::sync::Arc;

use super::theme::Palette;

pub const SPECTRUM_COLUMNS: usize = 350;

/// Full-window album-art backdrop and the colour wash over it.
///
/// The wash is already baked into `background` by `library::background_bitmap`
/// — that is where the brightness cap can see the final composite — so a cover
/// path must not paint a second, uncapped tint on top. The placeholder path has
/// no bitmap to bake into, so it keeps its gradient plus the palette overlay.
pub fn backdrop(background: Option<Arc<RenderImage>>, palette: Palette) -> Div {
    let Some(image) = background else {
        return div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(palette.placeholder_top, 0.0),
                linear_color_stop(palette.placeholder_bottom, 1.0),
            ))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(palette.overlay),
            );
    };

    div().absolute().top_0().left_0().size_full().child(
        img(image)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .object_fit(ObjectFit::Cover),
    )
}

/// Places the sidebar and the main column inside the design gutters.
pub fn stage(sidebar: AnyElement, main: AnyElement) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .px(px(PAD_X))
        .pt(px(PAD_TOP))
        .pb(px(PAD_BOTTOM))
        .flex()
        .gap(px(GAP))
        .child(
            div()
                .w(px(SIDEBAR_WIDTH))
                .h_full()
                .flex_shrink_0()
                .child(sidebar),
        )
        .child(div().flex_1().h_full().min_w_0().child(main))
}

/// Converts an RGBA bitmap into a GPUI texture. GPUI stores BGRA.
pub fn render_image(mut image: RgbaImage) -> Arc<RenderImage> {
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(image)]))
}

/// Builds the 350x197 spectrogram from the waterfall history. Newest columns
/// sit on the right; low frequencies sit on the bottom.
pub fn spectrum_bitmap(history: &VecDeque<Vec<f32>>) -> Arc<RenderImage> {
    render_image(spectrum_raster(history))
}

/// Opacity of the spectrogram raster, 248/255: the black background is about
/// 3% transparent so a hint of the blurred cover shows through.
pub const SPECTRUM_ALPHA: u8 = 0xF8;

fn spectrum_raster(history: &VecDeque<Vec<f32>>) -> RgbaImage {
    const BLUR_RADIUS: usize = 1;

    let mut values = vec![0u8; SPECTRUM_COLUMNS * ROWS];
    let first_x = SPECTRUM_COLUMNS.saturating_sub(history.len());

    for (column_index, column) in history.iter().enumerate() {
        let x = first_x + column_index;
        for (row, value) in column.iter().take(ROWS).enumerate() {
            let intensity = value.clamp(0.0, 1.0).powf(0.8);
            let shade = (intensity * 236.0) as u8;
            let y = ROWS - 1 - row;
            values[y * SPECTRUM_COLUMNS + x] = shade;
        }
    }

    // A one-pixel box blur takes the hard single-pixel speckle off the
    // waterfall without hiding the transients.
    let values = box_blur(&values, BLUR_RADIUS);

    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&[value, value, value, SPECTRUM_ALPHA]);
    }
    RgbaImage::from_raw(SPECTRUM_COLUMNS as u32, ROWS as u32, bytes)
        .expect("spectrum dimensions match the buffer")
}

/// Separable box blur over the grayscale raster, clamping at the edges so the
/// panel does not gain a dark halo.
fn box_blur(values: &[u8], radius: usize) -> Vec<u8> {
    let width = SPECTRUM_COLUMNS;
    let height = ROWS;
    let mut horizontal = vec![0u8; values.len()];
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let low = x.saturating_sub(radius);
            let high = (x + radius).min(width - 1);
            let mut sum = 0u32;
            for sample in low..=high {
                sum += u32::from(values[row + sample]);
            }
            horizontal[row + x] = (sum / (high - low + 1) as u32) as u8;
        }
    }

    let mut output = vec![0u8; values.len()];
    for y in 0..height {
        let low = y.saturating_sub(radius);
        let high = (y + radius).min(height - 1);
        for x in 0..width {
            let mut sum = 0u32;
            for sample in low..=high {
                sum += u32::from(horizontal[sample * width + x]);
            }
            output[y * width + x] = (sum / (high - low + 1) as u32) as u8;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrogram_background_is_slightly_transparent() {
        let mut history = VecDeque::new();
        history.push_back(vec![0.0; ROWS]);
        let image = spectrum_raster(&history);
        assert_eq!(image.dimensions(), (SPECTRUM_COLUMNS as u32, ROWS as u32));
        // Every pixel carries the same slight transparency, so the black
        // background lets the backdrop through while the bars stay bright.
        for pixel in image.pixels() {
            assert_eq!(pixel[3], SPECTRUM_ALPHA);
        }
        assert!((0xF0..0xFF).contains(&SPECTRUM_ALPHA), "{SPECTRUM_ALPHA}");
        let last = image.get_pixel(SPECTRUM_COLUMNS as u32 - 1, 0);
        assert!(last[0] < 10, "fresh column should be dark, got {}", last[0]);
    }
}
