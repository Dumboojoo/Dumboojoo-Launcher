//! The main colours of a picture, for the accents of the interface.
//!
//! Only the hue comes from the picture. How light a colour is, is fixed, so that
//! text on it and in it is always readable.

use image::DynamicImage;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::Library;
use crate::errors::AppResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colors {
    /// Light, for buttons with dark text and for highlights on dark ground.
    pub accent: String,
    /// Medium, for the glow behind things.
    pub glow: String,
    /// Almost black, for the background.
    pub tint: String,
}

const HUES: usize = 36;
const SAMPLE_SIZE: u32 = 72;
/// Below this, a pixel counts as grey.
const MIN_CHROMA: f32 = 0.045;
/// Below this share of coloured pixels, a picture has no clear colour.
const MIN_COLORED_SHARE: f32 = 0.05;

/// `None` if the picture is grey or almost so.
pub fn main_colors(picture: &DynamicImage) -> Option<Colors> {
    let sample = picture.thumbnail(SAMPLE_SIZE, SAMPLE_SIZE).to_rgba8();
    let mut weights = [0.0_f32; HUES];
    // Sums of the two colour axes, so that hues are averaged the right way round.
    let mut sums = [(0.0_f32, 0.0_f32); HUES];
    let (mut visible, mut colored) = (0.0_f32, 0.0_f32);
    for pixel in sample.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        if alpha < 128 {
            continue;
        }
        visible += 1.0;
        let (lightness, a, b) = to_oklab([red, green, blue]);
        let chroma = a.hypot(b);
        if chroma < MIN_CHROMA || !(0.18..0.97).contains(&lightness) {
            continue;
        }
        colored += 1.0;
        let bin = hue_bin(a, b);
        // Strong colours stand out more than large pale areas.
        let weight = chroma * chroma;
        weights[bin] += weight;
        sums[bin].0 += a * weight;
        sums[bin].1 += b * weight;
    }
    if visible == 0.0 || colored / visible < MIN_COLORED_SHARE {
        return None;
    }

    let around = |bin: usize| [(bin + HUES - 1) % HUES, bin, (bin + 1) % HUES];
    let total = |bin: usize| around(bin).iter().map(|near| weights[*near]).sum::<f32>();
    let best = (0..HUES).max_by(|one, other| total(*one).total_cmp(&total(*other)))?;
    let weight = total(best);
    if weight <= 0.0 {
        return None;
    }
    let (a, b) = around(best).iter().fold((0.0, 0.0), |sum, near| {
        (sum.0 + sums[*near].0, sum.1 + sums[*near].1)
    });
    let hue = b.atan2(a);
    let chroma = (a.hypot(b) / weight).clamp(0.05, 0.2);
    Some(Colors {
        accent: hex(0.84, (chroma * 0.75).min(0.11), hue),
        glow: hex(0.5, chroma.min(0.14), hue),
        tint: hex(0.17, (chroma * 0.22).min(0.028), hue),
    })
}

fn hue_bin(a: f32, b: f32) -> usize {
    let turn = b.atan2(a) / std::f32::consts::TAU + 0.5;
    ((turn * HUES as f32) as usize).min(HUES - 1)
}

/// Oklab, by Björn Ottosson: equal steps look equally large to the eye.
fn to_oklab(color: [u8; 3]) -> (f32, f32, f32) {
    let [red, green, blue] = color.map(|channel| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
    let m = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
    let s = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn hex(lightness: f32, chroma: f32, hue: f32) -> String {
    let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let [red, green, blue] = [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(|value| {
        let value = value.clamp(0.0, 1.0);
        let encoded = if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (encoded * 255.0).round() as u8
    });
    format!("#{red:02x}{green:02x}{blue:02x}")
}

impl Library<'_> {
    /// The outer `None` means that nobody has looked at this picture yet.
    pub fn picture_colors(&self, picture: &str) -> AppResult<Option<Option<Colors>>> {
        let stored: Option<Option<String>> = self
            .connection
            .query_row(
                "SELECT colors FROM picture_colors WHERE picture = ?1",
                [picture],
                |row| row.get(0),
            )
            .optional()?;
        Ok(match stored {
            None => None,
            Some(None) => Some(None),
            // Unreadable colours are simply worked out again.
            Some(Some(text)) => serde_json::from_str(&text).ok().map(Some),
        })
    }

    pub fn set_picture_colors(&self, picture: &str, colors: Option<&Colors>) -> AppResult<()> {
        let text = colors.and_then(|colors| serde_json::to_string(colors).ok());
        self.connection.execute(
            "INSERT OR REPLACE INTO picture_colors (picture, colors) VALUES (?1, ?2)",
            params![picture, text],
        )?;
        Ok(())
    }

    pub fn forget_picture_colors(&self, picture: &str) -> AppResult<()> {
        self.connection
            .execute("DELETE FROM picture_colors WHERE picture = ?1", [picture])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn picture(color: impl Fn(u32, u32) -> [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(60, 90, |x, y| Rgb(color(x, y))))
    }

    /// Relative luminance and contrast as in the WCAG.
    fn contrast(one: &str, other: &str) -> f32 {
        let luminance = |hex: &str| {
            let channel = |at: usize| {
                let value = f32::from(u8::from_str_radix(&hex[at..at + 2], 16).unwrap()) / 255.0;
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
        };
        let (a, b) = (luminance(one), luminance(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn grey_pictures_have_no_color() {
        assert_eq!(main_colors(&picture(|x, _| [(x * 4) as u8; 3])), None);
        assert_eq!(main_colors(&picture(|_, _| [0; 3])), None);
        let transparent = DynamicImage::new_rgba8(20, 20);
        assert_eq!(main_colors(&transparent), None);
    }

    #[test]
    fn a_strong_color_wins_over_a_grey_area() {
        let colors = main_colors(&picture(
            |x, _| if x < 15 { [200, 30, 40] } else { [90; 3] },
        ))
        .unwrap();
        let red = u8::from_str_radix(&colors.glow[1..3], 16).unwrap();
        let blue = u8::from_str_radix(&colors.glow[5..7], 16).unwrap();
        assert!(red > blue, "{colors:?}");
    }

    #[test]
    fn text_is_readable_with_every_color() {
        for color in [
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [255, 255, 0],
            [0, 255, 255],
            [255, 0, 255],
            [120, 70, 30],
            [30, 60, 90],
        ] {
            let colors = main_colors(&picture(|_, _| color)).unwrap();
            assert!(contrast(&colors.accent, "#0c0c0c") > 7.0, "{colors:?}");
            assert!(contrast(&colors.tint, "#f5f5f5") > 12.0, "{colors:?}");
            assert!(contrast(&colors.tint, "#b0b0b0") > 7.0, "{colors:?}");
        }
    }

    #[test]
    fn colors_are_stored_even_if_there_are_none() {
        let connection = crate::db::open_in_memory();
        let library = Library::new(&connection);
        assert_eq!(library.picture_colors("a.png").unwrap(), None);
        library.set_picture_colors("a.png", None).unwrap();
        assert_eq!(library.picture_colors("a.png").unwrap(), Some(None));
        let colors = main_colors(&picture(|_, _| [0, 90, 200]));
        library
            .set_picture_colors("a.png", colors.as_ref())
            .unwrap();
        assert_eq!(library.picture_colors("a.png").unwrap(), Some(colors));
    }
}
