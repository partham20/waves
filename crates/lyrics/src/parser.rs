use std::borrow::Cow;

/// One timed line. `text` is empty for an instrumental break.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
    /// Word timings from enhanced LRC (`<mm:ss.xx>word`), for karaoke-style
    /// highlighting. Empty when the file only times whole lines.
    pub words: Vec<LyricWord>,
}

/// A piece of a line and when it is sung. `text` keeps its spaces, so the
/// pieces joined give the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricWord {
    pub time_ms: u64,
    pub text: String,
}

impl LyricLine {
    /// The part of the line already sung at `position_ms`, whole words only.
    /// None when the line has no word timings.
    pub fn sung_at(&self, position_ms: u64) -> Option<String> {
        if self.words.is_empty() {
            return None;
        }
        let joined: String = self
            .words
            .iter()
            .take_while(|w| w.time_ms <= position_ms)
            .map(|w| w.text.as_str())
            .collect();
        Some(joined.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// A parsed `.lrc` file. `lines` are sorted by time with `[offset:]` applied.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
    pub offset_ms: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
}

impl Lyrics {
    pub fn is_synced(&self) -> bool {
        !self.lines.is_empty()
    }

    /// Index of the line to highlight at `position_ms`, or `None` before the first line.
    pub fn line_at(&self, position_ms: u64) -> Option<usize> {
        self.lines
            .partition_point(|l| l.time_ms <= position_ms)
            .checked_sub(1)
    }
}

/// Parses LRC text.
///
/// Handles several stamps on one line, `[mm:ss]`, `[mm:ss.x/xx/xxx]`,
/// `[mm:ss:xx]`, `[h:mm:ss.xx]`, `[offset:±ms]` (positive shows lines sooner),
/// enhanced-LRC word stamps (`<mm:ss.xx>`, removed), metadata tags and
/// blank stamped lines (kept as empty breaks).
pub fn parse(text: &str) -> Lyrics {
    let mut lyrics = Lyrics::default();
    let mut pending: Vec<(u64, usize, String, Vec<LyricWord>)> = Vec::new();

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }

        let mut rest = line;
        let mut times = Vec::new();
        while let Some((t, len)) = parse_time_tag(rest) {
            times.push(t);
            rest = rest[len..].trim_start();
        }

        if times.is_empty() {
            if let Some((key, value)) = parse_meta_tag(line) {
                match key.to_ascii_lowercase().as_str() {
                    "offset" => {
                        lyrics.offset_ms = value.trim().trim_start_matches('+').parse().unwrap_or(0)
                    }
                    "ti" => lyrics.title = Some(value.trim().to_string()),
                    "ar" => lyrics.artist = Some(value.trim().to_string()),
                    _ => {}
                }
            }
            continue;
        }

        let words = split_words(rest, times[0]);
        let text = strip_word_stamps(rest);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for &t in &times {
            let order = pending.len();
            // A line repeated at several times: its words move with it.
            let shifted = words
                .iter()
                .map(|w| LyricWord {
                    time_ms: (w.time_ms + t).saturating_sub(times[0]),
                    text: w.text.clone(),
                })
                .collect();
            pending.push((t, order, text.clone(), shifted));
        }
    }

    pending.sort_by_key(|(t, order, _, _)| (*t, *order));
    let offset = lyrics.offset_ms;
    let shift = |t: u64| (t as i64 - offset).max(0) as u64;
    lyrics.lines = pending
        .into_iter()
        .map(|(t, _, text, words)| LyricLine {
            time_ms: shift(t),
            text,
            words: words
                .into_iter()
                .map(|w| LyricWord {
                    time_ms: shift(w.time_ms),
                    text: w.text,
                })
                .collect(),
        })
        .collect();
    lyrics
}

/// Decodes `.lrc` bytes: UTF-8 (BOM or not), UTF-16 with a BOM, else Windows-1252.
pub fn decode(bytes: &[u8]) -> String {
    if let Some((enc, bom_len)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, _) = enc.decode_without_bom_handling(&bytes[bom_len..]);
        return text.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

/// `[mm:ss.xx]`-style tag at the start of `s`: (time in ms, length in bytes).
fn parse_time_tag(s: &str) -> Option<(u64, usize)> {
    let inner_end = s.strip_prefix('[')?.find(']')?;
    let inner = &s[1..1 + inner_end];
    let len = inner_end + 2;
    if inner.is_empty()
        || !inner
            .chars()
            .all(|c| c.is_ascii_digit() || c == ':' || c == '.')
    {
        return None;
    }

    let parts: Vec<&str> = inner.split(':').collect();
    let (h, m, s_frac) = match parts.as_slice() {
        // [h:mm:ss.xx] needs the dot, so it can't be read as [mm:ss:xx]
        [h, m, sec] if sec.contains('.') => {
            (h.parse().ok()?, m.parse::<u64>().ok()?, Cow::Borrowed(*sec))
        }
        [m, sec, frac] => (0, m.parse().ok()?, Cow::Owned(format!("{sec}.{frac}"))),
        [m, sec] => (0, m.parse().ok()?, Cow::Borrowed(*sec)),
        _ => return None,
    };
    let (sec, frac) = match s_frac.split_once('.') {
        Some((s, f)) => (s, f),
        None => (s_frac.as_ref(), ""),
    };
    if sec.is_empty() || sec.len() > 2 || frac.len() > 3 {
        return None;
    }
    let sec: u64 = sec.parse().ok()?;
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac.parse::<u64>().ok()?,
    };
    let h: u64 = h;
    Some((((h * 60 + m) * 60 + sec) * 1000 + frac_ms, len))
}

fn parse_meta_tag(s: &str) -> Option<(&str, &str)> {
    let inner = s.strip_prefix('[')?.strip_suffix(']')?;
    let (key, value) = inner.split_once(':')?;
    key.chars()
        .all(|c| c.is_ascii_alphabetic())
        .then_some((key.trim(), value))
}

/// `<mm:ss.xx>` word stamps: the pieces of text after each one. Text before
/// the first stamp is sung at the line's own time.
fn split_words(s: &str, line_time: u64) -> Vec<LyricWord> {
    let mut words = Vec::new();
    let mut time = line_time;
    let mut current = String::new();
    let mut rest = s;
    let mut any = false;
    while let Some(start) = rest.find('<') {
        current.push_str(&rest[..start]);
        let tag = &rest[start..];
        let stamp = tag
            .find('>')
            .and_then(|end| parse_time_tag(&format!("[{}]", &tag[1..end])).map(|(t, _)| (t, end)));
        match stamp {
            Some((t, end)) => {
                if !current.trim().is_empty() {
                    words.push(LyricWord {
                        time_ms: time,
                        text: std::mem::take(&mut current),
                    });
                } else if !words.is_empty() {
                    // keep the space between words with the word before it
                    if let Some(last) = words.last_mut() {
                        last.text.push_str(&current);
                    }
                    current.clear();
                } else {
                    current.clear();
                }
                time = t;
                any = true;
                rest = &tag[end + 1..];
            }
            None => {
                current.push('<');
                rest = &tag[1..];
            }
        }
    }
    current.push_str(rest);
    if !current.trim().is_empty() {
        words.push(LyricWord {
            time_ms: time,
            text: current,
        });
    }
    if any {
        words
    } else {
        Vec::new()
    }
}

fn strip_word_stamps(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        match rest[start..].find('>') {
            Some(end)
                if rest[start + 1..start + end]
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ':' || c == '.') =>
            {
                rest = &rest[start + end + 1..];
            }
            _ => {
                out.push('<');
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: u64, s: &str) -> LyricLine {
        LyricLine {
            time_ms: t,
            text: s.into(),
            words: Vec::new(),
        }
    }

    #[test]
    fn basic_lines_and_metadata() {
        let l = parse("[ti:Song]\n[ar:Someone]\n[00:01.50]First line\n[00:03.20] Second line \n");
        assert_eq!(l.title.as_deref(), Some("Song"));
        assert_eq!(l.artist.as_deref(), Some("Someone"));
        assert_eq!(
            l.lines,
            vec![line(1500, "First line"), line(3200, "Second line")]
        );
    }

    #[test]
    fn fraction_precision() {
        let l = parse("[00:01.5]a\n[00:02.05]b\n[00:03.123]c\n[00:04]d\n[00:05:20]e");
        let times: Vec<u64> = l.lines.iter().map(|x| x.time_ms).collect();
        assert_eq!(times, vec![1500, 2050, 3123, 4000, 5200]);
    }

    #[test]
    fn multiple_stamps_sorted() {
        let l = parse("[00:10.00][00:30.00]Chorus\n[00:20.00]Verse\n");
        assert_eq!(
            l.lines,
            vec![
                line(10000, "Chorus"),
                line(20000, "Verse"),
                line(30000, "Chorus")
            ]
        );
    }

    #[test]
    fn offset_applied() {
        let l = parse("[offset:+500]\n[00:02.00]x\n[00:00.20]y");
        assert_eq!(l.offset_ms, 500);
        assert_eq!(l.lines[0].time_ms, 0);
        assert_eq!(l.lines[1].time_ms, 1500);
        assert_eq!(parse("[offset:-250]\n[00:01.00]x").lines[0].time_ms, 1250);
    }

    #[test]
    fn enhanced_stamps_and_breaks() {
        let l = parse("[00:01.00]<00:01.00>Hello <00:01.50>world\r\n[00:04.00]\r\n");
        assert_eq!(l.lines[0].text, "Hello world");
        assert_eq!(l.lines[1], line(4000, ""));
        let w = &l.lines[0].words;
        assert_eq!((w[0].time_ms, w[0].text.as_str()), (1000, "Hello "));
        assert_eq!((w[1].time_ms, w[1].text.as_str()), (1500, "world"));
    }

    #[test]
    fn karaoke_progress() {
        let l = parse("[offset:+100]\n[00:10.00]<00:10.00>City <00:10.40>lights, <00:11.00>city <00:11.60>lights\n[00:20.00]plain line");
        let first = &l.lines[0];
        assert_eq!(first.sung_at(9_800), Some(String::new()));
        assert_eq!(first.sung_at(10_350).as_deref(), Some("City lights,"));
        assert_eq!(
            first.sung_at(20_000).as_deref(),
            Some("City lights, city lights")
        );
        assert_eq!(l.lines[1].sung_at(20_000), None);
    }

    #[test]
    fn hours_and_long_minutes() {
        let l = parse("[1:02:03.00]late\n[125:00.00]long");
        assert_eq!(l.lines[0].time_ms, (62 * 60 + 3) * 1000);
        assert_eq!(l.lines[1].time_ms, 125 * 60 * 1000);
    }

    #[test]
    fn not_lyrics() {
        assert!(!parse("just some text\nwithout stamps").is_synced());
    }

    #[test]
    fn line_at() {
        let l = Lyrics {
            lines: vec![
                line(1000, "a"),
                line(2000, "b"),
                line(2000, "b2"),
                line(5000, "c"),
            ],
            ..Default::default()
        };
        assert_eq!(l.line_at(0), None);
        assert_eq!(l.line_at(999), None);
        assert_eq!(l.line_at(1000), Some(0));
        assert_eq!(l.line_at(2500), Some(2));
        assert_eq!(l.line_at(99_999), Some(3));
        assert_eq!(Lyrics::default().line_at(100), None);
    }

    #[test]
    fn decoding() {
        let tamil = "யாழ்";
        assert_eq!(decode(tamil.as_bytes()), tamil);
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(tamil.as_bytes());
        assert_eq!(decode(&bom), tamil);
        let mut utf16 = vec![0xFF, 0xFE];
        for u in tamil.encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode(&utf16), tamil);
        assert_eq!(decode(&[0x63, 0x61, 0x66, 0xE9]), "café");
    }
}
