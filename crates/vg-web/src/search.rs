//! The stock search box: a code goes straight to the stock page, anything else lists the stocks whose code starts with it or whose
//! name contains it. Pure: the statement is built in `app.rs` from the cleaned text.

/// Longest query used.
pub const MAX_LEN: usize = 40;
/// Stocks listed.
pub const LIMIT: usize = 25;

/// The query reduced to letters, digits, spaces and `. & -`, upper-cased, spaces collapsed. Everything else is dropped, so what is left
/// is safe to put inside a quoted SQL pattern and a link (no quote, backslash, `%` or `_`).
pub fn clean(raw: &str) -> String {
    let kept: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '&' | '-'))
        .take(MAX_LEN * 2)
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    words
        .join(" ")
        .to_uppercase()
        .chars()
        .take(MAX_LEN)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_keeps_only_safe_characters() {
        assert_eq!(clean("  bank   central asia "), "BANK CENTRAL ASIA");
        assert_eq!(clean("a';DROP TABLE x;--"), "ADROP TABLE X--");
        assert_eq!(clean("100%_\\\""), "100");
        assert_eq!(clean("<script>"), "SCRIPT");
        assert_eq!(clean("P.T. A&B-C"), "P.T. A&B-C");
        assert_eq!(clean(""), "");
        assert_eq!(clean(&"x".repeat(500)).len(), MAX_LEN);
        assert_eq!(clean("é"), "");
    }
}
