//! Text: finding a font that can write Chinese, and the handful of ways the frontend draws a line of words.

use crate::view::alpha;
use contract::Lang;
use macroquad::prelude::*;

/// Fonts that usually carry Chinese, by platform. `STREET_FONT` is tried before any of these.
const CANDIDATES: [&str; 24] = [
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc",
    "/usr/share/fonts/wqy-zenhei/wqy-zenhei.ttc",
    "/usr/share/fonts/wqy-microhei/wqy-microhei.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    "/usr/share/fonts/truetype/arphic/uming.ttc",
    "/usr/share/fonts/truetype/arphic/ukai.ttc",
    "/System/Library/Fonts/STHeiti Medium.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Supplemental/Songti.ttc",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/Library/Fonts/Arial Unicode.ttf",
    "C:\\Windows\\Fonts\\msyh.ttc",
    "C:\\Windows\\Fonts\\msyh.ttf",
    "C:\\Windows\\Fonts\\simhei.ttf",
    "C:\\Windows\\Fonts\\Deng.ttf",
    "C:\\Windows\\Fonts\\simsun.ttc",
    "C:\\Windows\\Fonts\\msjh.ttc",
];

/// Characters the screen needs that fonts made for Japanese or for traditional Chinese often lack.
const MUST_WRITE: &str = "这条街饿谈钱铁药说闷谋远给过闸";

/// Whether the first face in a font file has every character the Chinese screen needs.
fn writes_chinese(bytes: &[u8]) -> bool {
    ttf_parser::Face::parse(bytes, 0).is_ok_and(|face| MUST_WRITE.chars().all(|c| face.glyph_index(c).is_some()))
}

pub struct Txt {
    font: Option<Font>,
    /// The language actually shown: English whenever no CJK font could be loaded.
    pub lang: Lang,
    /// Where the font came from, for the F3 panel.
    pub font_path: Option<String>,
}

impl Txt {
    /// Look for a font. Chinese is shown only with a font that can really write it; otherwise the screen
    /// falls back to English, in the best face found or the built-in one.
    pub fn load(want: Lang) -> Txt {
        let env = std::env::var("STREET_FONT").ok();
        let paths = env.iter().map(String::as_str).chain(CANDIDATES.iter().copied());
        for (i, path) in paths.enumerate() {
            let Ok(bytes) = std::fs::read(path) else { continue };
            let named = i == 0 && env.is_some();
            let chinese = writes_chinese(&bytes);
            // A font the player named is used whatever it covers; a found one must cover what was asked for.
            if want == Lang::Zh && !chinese && !named {
                continue;
            }
            if let Ok(font) = load_ttf_font_from_bytes(&bytes) {
                if want == Lang::Zh && !chinese {
                    eprintln!("game: {path} cannot write Chinese; showing English");
                }
                return Txt { font: Some(font), lang: if chinese { want } else { Lang::En }, font_path: Some(path.to_string()) };
            }
            if named {
                eprintln!("game: STREET_FONT={path} could not be loaded as a font");
            }
        }
        if want == Lang::Zh {
            eprintln!("game: no font that writes Chinese was found (set STREET_FONT to a .ttf/.ttc); showing English");
        }
        Txt { font: None, lang: Lang::En, font_path: None }
    }

    /// Pick the wording for the language on screen.
    pub fn p<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        match self.lang {
            Lang::Zh => zh,
            Lang::En => en,
        }
    }

    pub fn width(&self, s: &str, size: u16) -> f32 {
        measure_text(s, self.font.as_ref(), size, 1.0).width
    }

    /// Draw with the baseline at `y`. Returns the width drawn.
    pub fn draw(&self, s: &str, x: f32, y: f32, size: u16, c: Color) -> f32 {
        draw_text_ex(s, x.round(), y.round(), TextParams { font: self.font.as_ref(), font_size: size, color: c, ..Default::default() }).width
    }

    /// Text over the busy street: a dark edge all round so it reads on anything.
    pub fn edged(&self, s: &str, x: f32, y: f32, size: u16, c: Color) -> f32 {
        let dark = alpha(BLACK, 0.85 * c.a);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
            self.draw(s, x + dx, y + dy, size, dark);
        }
        self.draw(s, x, y, size, c)
    }

    pub fn centered(&self, s: &str, cx: f32, y: f32, size: u16, c: Color) {
        self.draw(s, cx - self.width(s, size) * 0.5, y, size, c);
    }

    pub fn centered_edged(&self, s: &str, cx: f32, y: f32, size: u16, c: Color) {
        self.edged(s, cx - self.width(s, size) * 0.5, y, size, c);
    }

    /// Break a line to fit a width. Breaks between any two characters (Chinese has no spaces), but prefers a space.
    pub fn wrap(&self, s: &str, size: u16, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for ch in s.chars() {
            cur.push(ch);
            // A closing mark never starts a line: it hangs a little over the edge instead.
            let hangs = "。，、！？；：）」』…,.!?;:)".contains(ch);
            if self.width(&cur, size) > max_w && cur.chars().count() > 1 && !hangs {
                let cut = match cur.rfind(' ') {
                    Some(i) if i > 0 && self.lang == Lang::En => i,
                    _ => cur.len() - ch.len_utf8(),
                };
                let rest = cur[cut..].trim_start().to_string();
                cur.truncate(cut);
                lines.push(std::mem::replace(&mut cur, rest));
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    /// Cut a line to a width, marking the cut.
    pub fn clip(&self, s: &str, size: u16, max_w: f32) -> String {
        if self.width(s, size) <= max_w {
            return s.to_string();
        }
        let mut out = String::new();
        for ch in s.chars() {
            out.push(ch);
            if self.width(&out, size) > max_w - self.width("…", size) {
                out.pop();
                break;
            }
        }
        out.push_str(if self.font.is_some() { "…" } else { ".." });
        out
    }
}
