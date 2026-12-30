//! Just enough about colours to know whether text can be read.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

pub const BLACK: Color = Color::solid(0.0, 0.0, 0.0);
pub const WHITE: Color = Color::solid(1.0, 1.0, 1.0);

impl Color {
    pub const fn solid(red: f64, green: f64, blue: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 1.0,
        }
    }

    /// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let full = match digits.len() {
            3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
            6 | 8 => digits.to_owned(),
            _ => return None,
        };
        let part = |index: usize| {
            let digits = full.get(index * 2..index * 2 + 2)?;
            Some(f64::from(u8::from_str_radix(digits, 16).ok()?) / 255.0)
        };
        Some(Self {
            red: part(0)?,
            green: part(1)?,
            blue: part(2)?,
            alpha: if full.len() == 8 { part(3)? } else { 1.0 },
        })
    }

    pub fn css(self) -> String {
        let part = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let (red, green, blue) = (part(self.red), part(self.green), part(self.blue));
        if self.alpha < 1.0 {
            format!("#{red:02x}{green:02x}{blue:02x}{:02x}", part(self.alpha))
        } else {
            format!("#{red:02x}{green:02x}{blue:02x}")
        }
    }

    /// `share` of the other colour, like `color-mix(in srgb, …)`.
    pub fn mix(self, other: Self, share: f64) -> Self {
        let part = |own: f64, other: f64| own * (1.0 - share) + other * share;
        Self::solid(
            part(self.red, other.red),
            part(self.green, other.green),
            part(self.blue, other.blue),
        )
    }

    pub fn with_alpha(self, alpha: f64) -> Self {
        Self { alpha, ..self }
    }

    fn luminance(self) -> f64 {
        let linear = |part: f64| {
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.red) + 0.7152 * linear(self.green) + 0.0722 * linear(self.blue)
    }

    pub fn is_light(self) -> bool {
        self.luminance() > 0.18
    }

    /// From 1 (the same) to 21 (black on white), as WCAG defines it.
    pub fn contrast(self, other: Self) -> f64 {
        let (one, two) = (self.luminance(), other.luminance());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_colours() {
        assert_eq!(Color::parse("#fff"), Some(WHITE));
        assert_eq!(Color::parse("#0c0C0c").unwrap().css(), "#0c0c0c");
        assert_eq!(Color::parse("#11223380").unwrap().css(), "#11223380");
        for wrong in ["fff", "#ff", "#ggg", "red", "#12345", "#ä12"] {
            assert_eq!(Color::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn knows_what_is_readable() {
        assert!((BLACK.contrast(WHITE) - 21.0).abs() < 0.01);
        assert!((WHITE.contrast(WHITE) - 1.0).abs() < 0.01);
        assert!(WHITE.is_light() && !BLACK.is_light());
        assert_eq!(BLACK.mix(WHITE, 0.5).css(), "#808080");
    }
}
