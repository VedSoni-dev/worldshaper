//! Sanitising of any text that came from a person, a file or an AI.

/// Strip control and bidi/zero-width characters, collapse whitespace, cap to `max` chars.
pub fn clean(s: &str, max: usize) -> String {
    let mut out = String::new(); let mut n = 0; let mut space = false;
    for c in s.chars().take(max.saturating_mul(4).max(64)) {
        if n >= max { break; }
        if c.is_whitespace() { space = !out.is_empty(); continue; }
        if c.is_control() || matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0xE000..=0xF8FF | 0xFFF0..=0xFFFF) { continue; }
        if space { out.push(' '); n += 1; space = false; if n >= max { break; } }
        out.push(c); n += 1;
    }
    // cut in the middle of a gap: no space at the end, so that cleaning twice is cleaning once
    if out.ends_with(' ') { out.pop(); }
    out
}

pub fn title_case(s: &str) -> String {
    s.split(' ').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_hostile_characters_and_caps() {
        assert_eq!(clean("  a\u{202E}b\n\tc\u{0} ", 50), "ab c");
        assert_eq!(clean(&"x".repeat(9999), 10).len(), 10);
    }
}
