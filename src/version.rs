//! Which version this is and what changed in it: the commit and the titles
//! of the latest changes, put in by build.rs. Also the WHATS NEW page.
use macroquad::prelude::*;
use std::sync::LazyLock;

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Change {
    pub commit: String,
    /// seconds since 1970
    pub date: u64,
    /// may be empty: a merge without a title
    pub text: String,
}

/// The newest first; this version is the first one. Empty when the game was
/// built without git.
pub static CHANGES: LazyLock<Vec<Change>> = LazyLock::new(|| changes_of(env!("BOSCO_CHANGES")));

fn changes_of(s: &str) -> Vec<Change> {
    s.split('\x1e')
        .filter_map(|e| {
            let mut f = e.splitn(3, '\x1f');
            let c = Change { commit: f.next()?.into(), date: f.next()?.parse().ok()?, text: clean(f.next()?, 160) };
            is_commit(&c.commit).then_some(c)
        })
        .collect()
}

pub fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Text from outside, made fit for one line on the screen: only what the
/// game's font has, no control characters, no endless length.
pub fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}'..='\u{201e}' => out.push('"'),
            '\u{2010}'..='\u{2015}' => out.push('-'),
            '\u{2026}' => out.push_str("..."),
            ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{ff}' => out.push(c),
            c if c.is_whitespace() => out.push(' '),
            _ => {}
        }
    }
    let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.chars().count() > max {
        out = out.chars().take(max.saturating_sub(3)).collect::<String>().trim_end().to_string() + "...";
    }
    out
}

/// "24 DEC 2026" (UTC).
pub fn day(secs: u64) -> String {
    // days to civil date, after Howard Hinnant
    let z = (secs / 86400) as i64 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    const M: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    format!("{} {} {y}", doy - (153 * mp + 2) / 5 + 1, M[m as usize - 1])
}

/// "24 DEC 2026 · 9bf151a"
pub fn label(commit: &str, date: u64) -> String {
    format!("{} · {}", day(date), commit.get(..7).unwrap_or(commit))
}

pub fn own_label() -> String {
    CHANGES.first().map_or("UNKNOWN".into(), |c| label(&c.commit, c.date))
}

pub const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
pub const TEXT: Color = Color::new(0.82, 0.84, 0.88, 1.0);
pub const DIM: Color = Color::new(0.58, 0.63, 0.69, 1.0);

/// `s` in lines of at most `w` pixels.
pub fn wrap(s: &str, w: f32, fs: f32) -> Vec<String> {
    wrap_by(s, |l| measure_text(l, None, fs as u16, 1.0).width <= w)
}

fn wrap_by(s: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split(' ') {
        let l = out.last_mut().unwrap();
        let longer = if l.is_empty() { word.to_string() } else { format!("{l} {word}") };
        if fits(&longer) {
            *l = longer;
            continue;
        }
        if !l.is_empty() {
            out.push(String::new());
        }
        // a word wider than the line goes on in the next one
        for c in word.chars() {
            let l = out.last_mut().unwrap();
            if l.is_empty() || fits(&format!("{l}{c}")) {
                l.push(c);
            } else {
                out.push(c.to_string());
            }
        }
    }
    out
}

/// The box a page is drawn in, over the main menu: below the tabs if there
/// is room, over them in a small window. With it the size of everything in
/// it, 1 at 1280x720.
pub fn frame(h: f32) -> (Rect, f32) {
    let (cw, ch) = (screen_width(), screen_height());
    let s = (cw / 1280.0).min(ch / 720.0).clamp(0.8, 2.5);
    let (w, h) = ((760.0 * s).min(cw - 16.0), (h * s).min(ch - 48.0));
    let y = ((ch - h) / 2.0).max(298.0).min(ch - h - 40.0).max(4.0);
    (Rect::new(((cw - w) / 2.0).round(), y.round(), w, h), s)
}

pub fn draw_frame(r: Rect) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.06, 0.08, 0.11, 0.985));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, Color::new(0.45, 1.0, 0.6, 0.55));
}

/// A list of changes in `r`, from line `scroll` on, which is kept in range.
pub fn draw_changes(list: &[Change], r: Rect, s: f32, scroll: &mut usize) {
    let (fs, row) = ((18.0 * s).round(), 23.0 * s);
    let x = r.x + 70.0 * s;
    let lines: Vec<(Option<u64>, String)> = list
        .iter()
        .filter(|c| !c.text.is_empty())
        .flat_map(|c| wrap(&c.text, r.w - 84.0 * s, fs).into_iter().enumerate().map(|(i, l)| ((i == 0).then_some(c.date), l)))
        .collect();
    let fit = ((r.h / row) as usize).max(1);
    *scroll = (*scroll).min(lines.len().saturating_sub(fit));
    for (i, (date, l)) in lines.iter().skip(*scroll).take(fit).enumerate() {
        let y = r.y + (i as f32 + 0.75) * row;
        if let Some(d) = date {
            let d = day(*d);
            draw_text(d.rsplit_once(' ').map_or("", |d| d.0), r.x, y, fs, DIM);
        }
        draw_text(l, x, y, fs, TEXT);
    }
    if lines.len() > fit {
        // where in the list this is
        let h = r.h * fit as f32 / lines.len() as f32;
        let y = r.y + (r.h - h) * *scroll as f32 / (lines.len() - fit) as f32;
        draw_rectangle(r.x + r.w - 3.0 * s, r.y, 3.0 * s, r.h, Color::new(1.0, 1.0, 1.0, 0.08));
        draw_rectangle(r.x + r.w - 3.0 * s, y, 3.0 * s, h, Color::new(0.45, 1.0, 0.6, 0.6));
    }
}

/// The WHATS NEW page.
pub fn draw_news(scroll: &mut usize) {
    let (r, s) = frame(crate::update_page::HEIGHT);
    let p = 20.0 * s;
    draw_frame(r);
    draw_text("WHATS NEW", r.x + p, r.y + 34.0 * s, (26.0 * s).round(), GREEN);
    let v = format!("THIS VERSION  {}", own_label());
    let fs = (16.0 * s).round();
    let w = measure_text(&v, None, fs as u16, 1.0).width;
    draw_text(&v, r.x + r.w - p - w, r.y + 32.0 * s, fs, DIM);
    let list = Rect::new(r.x + p, r.y + 52.0 * s, r.w - 2.0 * p, r.h - 84.0 * s);
    if CHANGES.is_empty() {
        draw_text("This build was made without its list of changes.", list.x, list.y + 20.0 * s, (18.0 * s).round(), TEXT);
        draw_text("It is on github.com/23wert234-cell/bosco-tech-fpv", list.x, list.y + 44.0 * s, (18.0 * s).round(), TEXT);
    }
    draw_changes(&CHANGES, list, s, scroll);
    draw_text("W/S OR WHEEL SCROLLS  ·  ESC BACK", r.x + p, r.y + r.h - 11.0 * s, (15.0 * s).round(), Color::new(0.45, 1.0, 0.6, 0.9));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_outside_is_made_harmless() {
        assert_eq!(clean("a\u{1b}[31m\tb\r\n  c\0", 80), "a[31m b c");
        assert_eq!(clean("\u{202e}Rüdersdorf \u{2014} \u{201c}new\u{201d}\u{2026} \u{1f680}", 80), "Rüdersdorf - \"new\"...");
        assert_eq!(clean("$(reboot) `id` %s {}", 80), "$(reboot) `id` %s {}", "it is only text");
        assert_eq!(clean(&"x".repeat(500), 20), format!("{}...", "x".repeat(17)));
        assert_eq!(clean(" \u{200b} ", 20), "");
    }

    #[test]
    fn dates() {
        assert_eq!(day(0), "1 JAN 1970");
        assert_eq!(day(951_782_400), "29 FEB 2000");
        assert_eq!(day(1_798_070_523), "24 DEC 2026");
        assert_eq!(day(1_798_761_599), "31 DEC 2026");
        assert_eq!(day(1_798_761_600), "1 JAN 2027");
    }

    #[test]
    fn the_built_in_list_is_read_and_may_be_missing() {
        assert!(changes_of("").is_empty());
        assert!(changes_of("nonsense\x1e\x1f\x1f\x1exyz\x1f12\x1ftext").is_empty());
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let l = changes_of(&format!("{a}\x1f20\x1fNew map\x1e{b}\x1f10\x1f"));
        assert_eq!(l, [Change { commit: a, date: 20, text: "New map".into() }, Change { commit: b, date: 10, text: String::new() }]);
        // and whatever this build has makes sense
        assert!(CHANGES.iter().all(|c| is_commit(&c.commit) && c.date > 1_700_000_000));
    }

    #[test]
    fn long_lines_are_broken_and_nothing_is_lost() {
        let fits = |l: &str| l.chars().count() <= 10;
        assert_eq!(wrap_by("one two three four", fits), ["one two", "three four"]);
        let l = wrap_by("a verylongwordwithoutaspace b", fits);
        assert!(l.iter().all(|l| fits(l)), "{l:?}");
        assert_eq!(l.concat().replace(' ', ""), "averylongwordwithoutaspaceb");
    }
}
