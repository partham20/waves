//! Theme files for Waves.
//!
//! A theme is a small TOML file that can set every colour, the font, text
//! and lyrics sizes, corners and a few layout sizes. Anything it leaves out
//! keeps the value from Settings > Appearance, so a theme can be one line
//! (`[colors] accent = "#ff5577"`) or a whole new look.
//!
//! ```toml
//! base = "dark"            # start from "dark", "black" or "light"
//!
//! [colors]
//! accent = "#ff5577"       # or "cover" for the album art's colour
//! background = "#1b1b1f"
//!
//! [fonts]
//! family = "Inter"
//! lyrics-size = 34
//! ```

use std::fmt::Write as _;

/// An RGBA colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Rgba { r, g, b, a: 255 }
    }

    pub const fn hex(v: u32) -> Self {
        Rgba::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Rgba { a, ..self }
    }

    /// `#rgb`, `#rrggbb` or `#rrggbbaa` (the `#` is optional).
    pub fn parse(s: &str) -> Option<Self> {
        let h = s.trim().trim_start_matches('#');
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        match h.len() {
            3 => {
                let n = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|v| v * 17);
                Some(Rgba::rgb(n(0)?, n(1)?, n(2)?))
            }
            6 => Some(Rgba::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Rgba {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: byte(6)?,
            }),
            _ => None,
        }
    }

    /// Written back as `#rrggbb`, or `#rrggbbaa` when not opaque.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
}

/// The built-in looks a theme starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Dark,
    Black,
    Light,
}

impl Base {
    pub fn from_index(i: i32) -> Self {
        match i {
            1 => Base::Black,
            2 => Base::Light,
            _ => Base::Dark,
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Base::Dark),
            "black" | "oled" => Some(Base::Black),
            "light" => Some(Base::Light),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Base::Dark => "dark",
            Base::Black => "black",
            Base::Light => "light",
        }
    }
}

/// Every value the window draws with.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    /// Light controls (std widgets) instead of dark ones.
    pub light: bool,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub base: Rgba,
    pub background: Rgba,
    pub sidebar: Rgba,
    pub surface: Rgba,
    pub surface_hover: Rgba,
    pub surface_active: Rgba,
    pub player_bar: Rgba,
    pub border: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub scrim: Rgba,
    pub placeholder_top: Rgba,
    pub placeholder_bottom: Rgba,
    pub lyric_current: Rgba,
    pub lyric_sung: Rgba,
    pub lyric_past: Rgba,
    pub lyric_upcoming: Rgba,
    /// Font family; empty for the system's.
    pub font_family: String,
    /// Text size multiplier.
    pub scale: f32,
    /// Lyrics text size on Now playing, before scaling.
    pub lyrics_size: f32,
    pub radius: f32,
    pub panel_radius: f32,
    pub cover_radius: f32,
    pub player_bar_height: f32,
    /// Backgrounds tinted from the album cover.
    pub cover_colours: bool,
}

impl Palette {
    /// The built-in look for a base, with the default accent and sizes.
    pub fn preset(base: Base) -> Self {
        let (b, bg, surface, hover, active, border) = match base {
            Base::Light => (0xE6E9EE, 0xFFFFFF, 0xF1F3F6, 0xE7EAEF, 0xDCE1E8, 0xD5DAE1),
            Base::Black => (0x000000, 0x000000, 0x0E0F11, 0x17191C, 0x22252A, 0x1A1C20),
            Base::Dark => (0x05070A, 0x10141B, 0x181D26, 0x202634, 0x2A3242, 0x232A37),
        };
        let light = base == Base::Light;
        let (tp, ts, tm) = if light {
            (0x10141A, 0x4F5A68, 0x8A94A1)
        } else {
            (0xEEF2F5, 0xA3AEBA, 0x5E6A78)
        };
        let (pt, pb) = if light {
            (0xD9DEE6, 0xC5CCD7)
        } else {
            (0x1E293B, 0x0F172A)
        };
        let mut p = Palette {
            light,
            accent: Rgba::hex(0x22D3EE),
            on_accent: Rgba::hex(0x0B0E14),
            base: Rgba::hex(b),
            background: Rgba::hex(bg),
            sidebar: Rgba::hex(bg),
            surface: Rgba::hex(surface),
            surface_hover: Rgba::hex(hover),
            surface_active: Rgba::hex(active),
            player_bar: Rgba::hex(b),
            border: Rgba::hex(border),
            text_primary: Rgba::hex(tp),
            text_secondary: Rgba::hex(ts),
            text_muted: Rgba::hex(tm),
            scrim: Rgba::hex(0x000000).with_alpha(0xA8),
            placeholder_top: Rgba::hex(pt),
            placeholder_bottom: Rgba::hex(pb),
            lyric_current: Rgba::hex(0),
            lyric_sung: Rgba::hex(0),
            lyric_past: Rgba::hex(0),
            lyric_upcoming: Rgba::hex(0),
            font_family: String::new(),
            scale: 1.0,
            lyrics_size: 28.0,
            radius: 10.0,
            panel_radius: 12.0,
            cover_radius: 6.0,
            player_bar_height: 84.0,
            cover_colours: true,
        };
        p.follow_lyric_colours();
        p
    }

    /// Square corners instead of rounded ones.
    pub fn square_corners(&mut self) {
        self.radius = 2.0;
        self.panel_radius = 0.0;
        self.cover_radius = 0.0;
    }

    /// Lyric colours that follow the text colours and the accent.
    fn follow_lyric_colours(&mut self) {
        self.lyric_current = self.text_primary;
        self.lyric_sung = self.accent;
        self.lyric_past = self.text_muted;
        self.lyric_upcoming = self.text_secondary;
    }

    /// The whole palette as a theme file, with every key and a note on each,
    /// to start a theme of your own from the current look.
    pub fn to_theme_file(&self, base: Base) -> String {
        self.to_theme_file_opts(base, false)
    }

    /// As [`to_theme_file`](Self::to_theme_file); with `accent_from_cover`
    /// the accent is written as `"cover"`, so it keeps following the album art.
    pub fn to_theme_file_opts(&self, base: Base, accent_from_cover: bool) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "# Waves theme. Change any value and save: Waves picks it up at once."
        );
        let _ = writeln!(
            s,
            "# Delete a line to keep the value from Settings > Appearance."
        );
        let _ = writeln!(
            s,
            "# Colours are #rgb, #rrggbb or #rrggbbaa (aa = opacity).\n"
        );
        let _ = writeln!(s, "# Starting look: \"dark\", \"black\" or \"light\".");
        let _ = writeln!(s, "base = \"{}\"\n", base.name());
        let _ = writeln!(s, "[colors]");
        for (key, note) in COLOR_KEYS {
            let value = if *key == "accent" && accent_from_cover {
                "cover".to_string()
            } else {
                self.color(key).map(Rgba::to_hex).unwrap_or_default()
            };
            // Lyric colours that only follow another colour stay commented
            // out, so they keep following it.
            let follows = match *key {
                "lyric-current" => Some(self.text_primary),
                "lyric-sung" => Some(self.accent),
                "lyric-past" => Some(self.text_muted),
                "lyric-upcoming" => Some(self.text_secondary),
                _ => None,
            };
            let hash = if follows.is_some() && follows == self.color(key) {
                "# "
            } else {
                ""
            };
            let _ = writeln!(s, "{hash}{key} = \"{value}\"{}# {note}", pad(key, &value));
        }
        let _ = writeln!(s, "\n[fonts]");
        let _ = writeln!(
            s,
            "family = \"{}\"{}# font name; \"\" for the system font",
            self.font_family,
            pad("family", &self.font_family)
        );
        let _ = writeln!(
            s,
            "scale = {:.2}                    # all text bigger or smaller (0.6 to 2)",
            self.scale
        );
        let _ = writeln!(
            s,
            "lyrics-size = {}                 # lyrics on Now playing (12 to 80)",
            self.lyrics_size
        );
        let _ = writeln!(s, "\n[shape]");
        let _ = writeln!(
            s,
            "radius = {}                       # buttons, rows and cards (0 to 40)",
            self.radius
        );
        let _ = writeln!(
            s,
            "panel-radius = {}                 # the big panels",
            self.panel_radius
        );
        let _ = writeln!(
            s,
            "cover-radius = {}                  # album covers",
            self.cover_radius
        );
        let _ = writeln!(s, "\n[layout]");
        let _ = writeln!(
            s,
            "player-bar-height = {}            # the bar with the controls (56 to 160)",
            self.player_bar_height
        );
        let _ = writeln!(
            s,
            "cover-colours = {}              # tint backgrounds from the album cover",
            self.cover_colours
        );
        let _ = writeln!(
            s,
            "light-controls = {}             # light checkboxes, lists and menus",
            self.light
        );
        s
    }

    /// A colour by its theme-file key (`"text"`, `"lyric-sung"`…).
    pub fn color(&self, key: &str) -> Option<Rgba> {
        Some(match key {
            "accent" => self.accent,
            "on-accent" => self.on_accent,
            "base" => self.base,
            "background" => self.background,
            "sidebar" => self.sidebar,
            "surface" => self.surface,
            "surface-hover" => self.surface_hover,
            "surface-active" => self.surface_active,
            "player-bar" => self.player_bar,
            "border" => self.border,
            "text" => self.text_primary,
            "text-secondary" => self.text_secondary,
            "text-muted" => self.text_muted,
            "scrim" => self.scrim,
            "placeholder-top" => self.placeholder_top,
            "placeholder-bottom" => self.placeholder_bottom,
            "lyric-current" => self.lyric_current,
            "lyric-sung" => self.lyric_sung,
            "lyric-past" => self.lyric_past,
            "lyric-upcoming" => self.lyric_upcoming,
            _ => return None,
        })
    }

    /// Sets a colour by its theme-file key; false for an unknown key.
    pub fn set_color(&mut self, key: &str, value: Rgba) -> bool {
        match self.color_mut(key) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }

    /// A size by its theme-file key (`"scale"`, `"radius"`…), and its range.
    pub fn number(&self, key: &str) -> Option<(f32, f32, f32)> {
        Some(match key {
            "scale" => (self.scale, 0.6, 2.0),
            "lyrics-size" => (self.lyrics_size, 12.0, 80.0),
            "radius" => (self.radius, 0.0, 40.0),
            "panel-radius" => (self.panel_radius, 0.0, 40.0),
            "cover-radius" => (self.cover_radius, 0.0, 40.0),
            "player-bar-height" => (self.player_bar_height, 56.0, 160.0),
            _ => return None,
        })
    }

    /// Sets a size by its key, kept within its range; false for an unknown key.
    pub fn set_number(&mut self, key: &str, value: f32) -> bool {
        let Some((_, lo, hi)) = self.number(key) else {
            return false;
        };
        let v = value.clamp(lo, hi);
        match key {
            "scale" => self.scale = v,
            "lyrics-size" => self.lyrics_size = v,
            "radius" => self.radius = v,
            "panel-radius" => self.panel_radius = v,
            "cover-radius" => self.cover_radius = v,
            _ => self.player_bar_height = v,
        }
        true
    }

    fn color_mut(&mut self, key: &str) -> Option<&mut Rgba> {
        Some(match key {
            "accent" => &mut self.accent,
            "on-accent" => &mut self.on_accent,
            "base" => &mut self.base,
            "background" => &mut self.background,
            "sidebar" => &mut self.sidebar,
            "surface" => &mut self.surface,
            "surface-hover" => &mut self.surface_hover,
            "surface-active" => &mut self.surface_active,
            "player-bar" => &mut self.player_bar,
            "border" => &mut self.border,
            "text" => &mut self.text_primary,
            "text-secondary" => &mut self.text_secondary,
            "text-muted" => &mut self.text_muted,
            "scrim" => &mut self.scrim,
            "placeholder-top" => &mut self.placeholder_top,
            "placeholder-bottom" => &mut self.placeholder_bottom,
            "lyric-current" => &mut self.lyric_current,
            "lyric-sung" => &mut self.lyric_sung,
            "lyric-past" => &mut self.lyric_past,
            "lyric-upcoming" => &mut self.lyric_upcoming,
            _ => return None,
        })
    }
}

fn pad(key: &str, value: &str) -> String {
    " ".repeat(32usize.saturating_sub(key.len() + value.len() + 5).max(1))
}

/// Colour keys, in the order a new theme file lists them, with what each paints.
pub const COLOR_KEYS: &[(&str, &str)] = &[
    (
        "accent",
        "highlights, the play button, sliders; \"cover\" = from the album art",
    ),
    ("on-accent", "text and icons drawn on the accent"),
    ("base", "the frame behind the panels"),
    ("background", "the main page"),
    ("sidebar", "Your Library panel"),
    ("surface", "cards, rows and boxes"),
    ("surface-hover", "a row under the mouse"),
    (
        "surface-active",
        "a selected row; headers when cover colours are off",
    ),
    ("player-bar", "the bar with the controls"),
    ("border", "lines between things"),
    ("text", "main text"),
    ("text-secondary", "artists, labels, less important text"),
    ("text-muted", "hints and the quietest text"),
    (
        "scrim",
        "shade over pictures and video so text stays readable",
    ),
    ("placeholder-top", "a song without a cover: gradient top"),
    (
        "placeholder-bottom",
        "a song without a cover: gradient bottom",
    ),
    ("lyric-current", "the lyric line being sung"),
    ("lyric-sung", "words already sung (word-by-word lyrics)"),
    ("lyric-past", "lines already sung"),
    ("lyric-upcoming", "lines still to come"),
];

/// A parsed theme file: only what it sets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeFile {
    pub base: Option<Base>,
    colors: Vec<(String, ColorValue)>,
    font_family: Option<String>,
    scale: Option<f32>,
    lyrics_size: Option<f32>,
    radius: Option<f32>,
    panel_radius: Option<f32>,
    cover_radius: Option<f32>,
    player_bar_height: Option<f32>,
    cover_colours: Option<bool>,
    light: Option<bool>,
    /// Keys Waves didn't understand or values it couldn't use, to show the
    /// person writing the theme.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum ColorValue {
    Fixed(Rgba),
    Cover,
}

impl ThemeFile {
    /// Reads a theme. A syntax error fails the whole file (with its line);
    /// a bad key or value only skips that one, with a warning.
    pub fn parse(text: &str) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
            let msg = e.message().to_string();
            match e.span() {
                Some(span) => {
                    let line = text[..span.start.min(text.len())].lines().count().max(1);
                    format!("line {line}: {msg}")
                }
                None => msg,
            }
        })?;
        let mut t = ThemeFile::default();
        for (key, value) in &table {
            match (key.as_str(), value) {
                ("base", toml::Value::String(s)) => match Base::from_name(s) {
                    Some(b) => t.base = Some(b),
                    None => t.warn(format!("base: \"{s}\" isn't dark, black or light")),
                },
                ("colors" | "colours", toml::Value::Table(c)) => t.read_colors(c),
                ("fonts", toml::Value::Table(f)) => t.read_fonts(f),
                ("shape", toml::Value::Table(s)) => t.read_shape(s),
                ("layout", toml::Value::Table(l)) => t.read_layout(l),
                _ => t.warn(format!("{key}: not a theme setting")),
            }
        }
        Ok(t)
    }

    fn warn(&mut self, w: String) {
        self.warnings.push(w);
    }

    fn read_colors(&mut self, c: &toml::Table) {
        let probe = Palette::preset(Base::Dark);
        for (key, value) in c {
            if probe.color(key).is_none() {
                self.warn(format!("colors.{key}: not a colour Waves uses"));
                continue;
            }
            match value.as_str() {
                Some(s) if key == "accent" && s.trim().eq_ignore_ascii_case("cover") => {
                    self.colors.push((key.clone(), ColorValue::Cover))
                }
                Some(s) => match Rgba::parse(s) {
                    Some(rgba) => self.colors.push((key.clone(), ColorValue::Fixed(rgba))),
                    None => self.warn(format!("colors.{key}: \"{s}\" isn't a colour like #22d3ee")),
                },
                None => self.warn(format!(
                    "colors.{key}: write the colour in quotes, like \"#22d3ee\""
                )),
            }
        }
    }

    fn read_fonts(&mut self, f: &toml::Table) {
        for (key, value) in f {
            match key.as_str() {
                "family" => match value.as_str() {
                    Some(s) => self.font_family = Some(s.trim().to_string()),
                    None => self.warn("fonts.family: write the font name in quotes".into()),
                },
                "scale" => self.scale = self.number(value, "fonts.scale", 0.6, 2.0),
                "lyrics-size" => {
                    self.lyrics_size = self.number(value, "fonts.lyrics-size", 12.0, 80.0)
                }
                _ => self.warn(format!("fonts.{key}: not a font setting")),
            }
        }
    }

    fn read_shape(&mut self, s: &toml::Table) {
        for (key, value) in s {
            let name = format!("shape.{key}");
            match key.as_str() {
                "radius" => self.radius = self.number(value, &name, 0.0, 40.0),
                "panel-radius" => self.panel_radius = self.number(value, &name, 0.0, 40.0),
                "cover-radius" => self.cover_radius = self.number(value, &name, 0.0, 40.0),
                _ => self.warn(format!("{name}: not a shape setting")),
            }
        }
    }

    fn read_layout(&mut self, l: &toml::Table) {
        for (key, value) in l {
            let name = format!("layout.{key}");
            match key.as_str() {
                "player-bar-height" => {
                    self.player_bar_height = self.number(value, &name, 56.0, 160.0)
                }
                "cover-colours" | "cover-colors" => self.cover_colours = self.flag(value, &name),
                "light-controls" => self.light = self.flag(value, &name),
                _ => self.warn(format!("{name}: not a layout setting")),
            }
        }
    }

    /// A number within `lo..=hi`; outside it is kept to the edge, with a warning.
    fn number(&mut self, value: &toml::Value, name: &str, lo: f32, hi: f32) -> Option<f32> {
        let n = match value {
            toml::Value::Integer(i) => *i as f32,
            toml::Value::Float(f) => *f as f32,
            _ => {
                self.warn(format!("{name}: should be a number"));
                return None;
            }
        };
        if !(lo..=hi).contains(&n) {
            self.warn(format!(
                "{name}: {n} is outside {lo} to {hi}, so it's kept to that"
            ));
        }
        Some(n.clamp(lo, hi))
    }

    fn flag(&mut self, value: &toml::Value, name: &str) -> Option<bool> {
        match value {
            toml::Value::Boolean(b) => Some(*b),
            _ => {
                self.warn(format!("{name}: should be true or false"));
                None
            }
        }
    }

    /// Lays the theme over `palette`. `cover_accent` is the album art's
    /// colour, for `accent = "cover"`. When the theme names a base, the
    /// palette's colours start from that base (sizes and accent stay).
    pub fn apply(&self, palette: &mut Palette, cover_accent: Rgba) {
        if let Some(base) = self.base {
            let fresh = Palette::preset(base);
            let keep = palette.clone();
            *palette = Palette {
                accent: keep.accent,
                font_family: keep.font_family,
                scale: keep.scale,
                lyrics_size: keep.lyrics_size,
                radius: keep.radius,
                panel_radius: keep.panel_radius,
                cover_radius: keep.cover_radius,
                player_bar_height: keep.player_bar_height,
                cover_colours: keep.cover_colours,
                ..fresh
            };
        }
        // Lyric colours follow the text and accent unless the theme sets them.
        let lyric_set = |k: &str| self.colors.iter().any(|(key, _)| key == k);
        for (key, value) in &self.colors {
            let rgba = match value {
                ColorValue::Fixed(c) => *c,
                ColorValue::Cover => cover_accent,
            };
            if let Some(slot) = palette.color_mut(key) {
                *slot = rgba;
            }
        }
        if !lyric_set("lyric-current") {
            palette.lyric_current = palette.text_primary;
        }
        if !lyric_set("lyric-sung") {
            palette.lyric_sung = palette.accent;
        }
        if !lyric_set("lyric-past") {
            palette.lyric_past = palette.text_muted;
        }
        if !lyric_set("lyric-upcoming") {
            palette.lyric_upcoming = palette.text_secondary;
        }
        if let Some(f) = &self.font_family {
            palette.font_family = f.clone();
        }
        let set = |slot: &mut f32, v: Option<f32>| {
            if let Some(v) = v {
                *slot = v;
            }
        };
        set(&mut palette.scale, self.scale);
        set(&mut palette.lyrics_size, self.lyrics_size);
        set(&mut palette.radius, self.radius);
        set(&mut palette.panel_radius, self.panel_radius);
        set(&mut palette.cover_radius, self.cover_radius);
        set(&mut palette.player_bar_height, self.player_bar_height);
        if let Some(b) = self.cover_colours {
            palette.cover_colours = b;
        }
        if let Some(b) = self.light {
            palette.light = b;
        }
    }

    /// Whether the theme takes its accent from the album art.
    pub fn accent_from_cover(&self) -> bool {
        self.colors
            .iter()
            .any(|(k, v)| k == "accent" && *v == ColorValue::Cover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CYAN: Rgba = Rgba::hex(0x22D3EE);

    #[test]
    fn colours_parse_in_every_form() {
        assert_eq!(Rgba::parse("#f0a"), Some(Rgba::rgb(0xff, 0x00, 0xaa)));
        assert_eq!(Rgba::parse("22D3EE"), Some(CYAN));
        assert_eq!(
            Rgba::parse("#00000080"),
            Some(Rgba::hex(0).with_alpha(0x80))
        );
        assert_eq!(Rgba::parse("#12345"), None);
        assert_eq!(Rgba::parse("#gg0000"), None);
        assert_eq!(Rgba::hex(0).with_alpha(0x80).to_hex(), "#00000080");
        assert_eq!(CYAN.to_hex(), "#22d3ee");
    }

    #[test]
    fn a_one_line_theme_changes_only_that() {
        let t = ThemeFile::parse("[colors]\nbackground = \"#101010\"").unwrap();
        let mut p = Palette::preset(Base::Dark);
        let before = p.clone();
        t.apply(&mut p, CYAN);
        assert_eq!(p.background, Rgba::hex(0x101010));
        assert_eq!(
            Palette {
                background: before.background,
                ..p.clone()
            },
            before
        );
        assert!(t.warnings.is_empty());
    }

    #[test]
    fn everything_can_be_set() {
        let text = r##"
            base = "light"
            [colors]
            accent = "cover"
            text = "#111111"
            lyric-past = "#999999"
            [fonts]
            family = "Inter"
            scale = 1.2
            lyrics-size = 40
            [shape]
            radius = 0
            panel-radius = 0
            cover-radius = 20
            [layout]
            player-bar-height = 64
            cover-colours = false
            light-controls = true
        "##;
        let t = ThemeFile::parse(text).unwrap();
        assert!(t.warnings.is_empty(), "{:?}", t.warnings);
        assert!(t.accent_from_cover());
        let mut p = Palette::preset(Base::Dark);
        p.scale = 0.9;
        t.apply(&mut p, Rgba::hex(0xAA3355));
        assert_eq!(p.background, Rgba::hex(0xFFFFFF), "light base");
        assert_eq!(p.accent, Rgba::hex(0xAA3355));
        assert_eq!(p.text_primary, Rgba::hex(0x111111));
        assert_eq!(
            p.lyric_current,
            Rgba::hex(0x111111),
            "follows the text colour"
        );
        assert_eq!(p.lyric_sung, Rgba::hex(0xAA3355), "follows the accent");
        assert_eq!(p.lyric_past, Rgba::hex(0x999999));
        assert_eq!(p.font_family, "Inter");
        assert_eq!((p.scale, p.lyrics_size), (1.2, 40.0));
        assert_eq!((p.radius, p.panel_radius, p.cover_radius), (0.0, 0.0, 20.0));
        assert_eq!(p.player_bar_height, 64.0);
        assert!(!p.cover_colours && p.light);
    }

    #[test]
    fn mistakes_are_named_and_skipped() {
        let text = "bogus = 1\n[colors]\nbackgrond = \"#000\"\ntext = \"red\"\n[fonts]\nscale = 9\n[shape]\nradius = \"big\"";
        let t = ThemeFile::parse(text).unwrap();
        let w = t.warnings.join("\n");
        for part in [
            "bogus",
            "backgrond",
            "colors.text",
            "fonts.scale",
            "shape.radius",
        ] {
            assert!(w.contains(part), "warns about {part}: {w}");
        }
        let mut p = Palette::preset(Base::Dark);
        t.apply(&mut p, CYAN);
        assert_eq!(p.scale, 2.0, "kept to the edge");
        assert_eq!(p.radius, 10.0, "bad value skipped");
    }

    #[test]
    fn syntax_errors_give_the_line() {
        let err = ThemeFile::parse("[colors]\naccent = \"#fff\nbase = 1").unwrap_err();
        assert!(
            err.starts_with("line 2") || err.starts_with("line 3"),
            "{err}"
        );
    }

    #[test]
    fn editing_by_key_and_cover_accent_survive_a_write() {
        let mut p = Palette::preset(Base::Dark);
        assert!(p.set_color("lyric-past", Rgba::hex(0x123456)));
        assert!(!p.set_color("nonsense", Rgba::hex(0)));
        assert!(p.set_number("lyrics-size", 500.0));
        assert_eq!(p.lyrics_size, 80.0, "kept within range");
        assert!(!p.set_number("nonsense", 1.0));
        let text = p.to_theme_file_opts(Base::Dark, true);
        let t = ThemeFile::parse(&text).unwrap();
        assert!(t.accent_from_cover());
        let mut q = Palette::preset(Base::Dark);
        t.apply(&mut q, Rgba::hex(0xAA0000));
        assert_eq!(q.lyric_past, Rgba::hex(0x123456));
        assert_eq!(q.accent, Rgba::hex(0xAA0000));
        assert_eq!(q.lyrics_size, 80.0);
    }

    #[test]
    fn a_written_theme_reads_back_the_same() {
        let mut p = Palette::preset(Base::Black);
        p.accent = Rgba::hex(0x34D399);
        p.square_corners();
        p.font_family = "Noto Sans".into();
        let text = p.to_theme_file(Base::Black);
        let t = ThemeFile::parse(&text).unwrap();
        assert!(t.warnings.is_empty(), "{:?}\n{text}", t.warnings);
        let mut q = Palette::preset(Base::Light);
        t.apply(&mut q, CYAN);
        assert_eq!(q, p);
    }
}
