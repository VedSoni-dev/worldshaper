//! Text from files and players. Stricter than `ws_types::text::clean`: also caps stacked combining marks.

fn removed(c: char) -> bool {
    let u = c as u32;
    c.is_control()
        || matches!(u, 0x061C | 0x115F | 0x1160 | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFF)
        || matches!(u, 0xE000..=0xF8FF | 0xFDD0..=0xFDEF | 0xE0000..=0xE007F | 0xF0000..=0x10FFFF)
        || u & 0xFFFE == 0xFFFE
}
fn combining(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0xE0100..=0xE01EF)
}

/// Remove control, bidi, zero-width, private-use and non-characters; keep at most 2 combining marks per base
/// character; collapse whitespace; trim; cap at `max` characters and `4 * max` bytes. Empty result gives `fallback`.
pub fn sanitize(s: &str, max: usize, fallback: &str) -> String {
    let mut out = String::new();
    let (mut n, mut space, mut marks, mut based) = (0usize, false, 0u8, false);
    for c in s.chars() {
        if n >= max { break; }
        if c.is_whitespace() { space = !out.is_empty(); based = false; continue; }
        if removed(c) { continue; }
        if combining(c) {
            if !based || marks >= 2 || space { continue; }
            if out.len() + c.len_utf8() > max * 4 { continue; }
            marks += 1; out.push(c); continue;
        }
        let need = c.len_utf8() + usize::from(space);
        if out.len() + need > max * 4 { break; }
        if space { out.push(' '); n += 1; space = false; if n >= max { break; } }
        out.push(c); n += 1; marks = 0; based = true;
    }
    if out.is_empty() { fallback.to_string() } else { out }
}
