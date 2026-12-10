/// Python's `str.isspace()` set, which `str.strip()` removes: the lab strips
/// the span with it before building the heads state. Rust's
/// `char::is_whitespace` differs (it omits U+001C..U+001F), so the set is
/// spelled out.
pub fn is_python_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}' | ' ' | '\u{85}' | '\u{A0}'
        | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}
