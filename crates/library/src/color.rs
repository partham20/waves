//! Picks a background tint from a cover: the cover's most colourful tone,
//! darkened so white text stays readable on it.

use std::path::Path;

/// An sRGB colour, 0-255 per channel.
pub type Rgb = [u8; 3];

/// The tint for a cover image file, or None if it can't be read.
pub fn cover_tint(path: &Path) -> Option<Rgb> {
    let img = image::open(path).ok()?.thumbnail(48, 48).to_rgb8();
    Some(tint_from_pixels(img.pixels().map(|p| p.0)))
}

/// The tint for a set of pixels. Colourful pixels count far more than grey
/// ones, so a bright album cover on a white border still gives its colour.
pub fn tint_from_pixels(pixels: impl Iterator<Item = Rgb>) -> Rgb {
    let (mut r, mut g, mut b, mut w) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for [pr, pg, pb] in pixels {
        let (_, s, l) = rgb_to_hsl([pr, pg, pb]);
        // Favour saturated mid-tones; nearly black or white pixels count little.
        let weight = 0.05 + s * s * (1.0 - (2.0 * l - 1.0).abs());
        r += pr as f64 * weight;
        g += pg as f64 * weight;
        b += pb as f64 * weight;
        w += weight;
    }
    if w == 0.0 {
        return [40, 44, 52];
    }
    let avg = [(r / w) as u8, (g / w) as u8, (b / w) as u8];
    let (h, s, l) = rgb_to_hsl(avg);
    hsl_to_rgb(h, (s * 1.1).clamp(0.0, 0.65), l.clamp(0.22, 0.32))
}

fn rgb_to_hsl([r, g, b]: Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> Rgb {
    if s == 0.0 {
        let v = (l * 255.0).round() as u8;
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |mut t: f64| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colourful_pixels_win_over_white() {
        let mut px = vec![[255, 255, 255]; 80];
        px.extend(vec![[220, 30, 40]; 20]);
        let [r, g, b] = tint_from_pixels(px.into_iter());
        assert!(r > g * 2 && r > b * 2, "expected red, got {r},{g},{b}");
        let (_, _, l) = rgb_to_hsl([r, g, b]);
        assert!(l <= 0.33);
    }

    #[test]
    fn grey_stays_grey() {
        let [r, g, b] = tint_from_pixels(vec![[128, 128, 128]; 10].into_iter());
        assert_eq!((r, g), (g, b));
    }
}
