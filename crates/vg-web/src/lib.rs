//! vg-web: local, read-only pages for Vektor Gauss v2 (stage 5, first slice). Rendering is pure (data in, HTML out) so it can be tested without a database.
//! Every dynamic value goes through `esc`. The server (`main.rs`) binds loopback only and has no authentication: it must not be exposed before one exists.

pub mod pages;

/// HTML-escape text for element content and quoted attributes.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

/// `^[A-Z0-9][A-Z0-9.-]{0,11}$`
pub fn valid_ticker(t: &str) -> bool {
    let b = t.as_bytes();
    !b.is_empty()
        && b.len() <= 12
        && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit())
        && b[1..]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'.' || *c == b'-')
}

/// True only for the loopback interface, the one address the server may bind.
pub fn is_loopback_bind(addr: &str) -> bool {
    addr.starts_with("127.0.0.1:") || addr.starts_with("[::1]:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup() {
        assert_eq!(
            esc("<script>\"a\" & 'b'</script>"),
            "&lt;script&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/script&gt;"
        );
    }

    #[test]
    fn ticker_rules() {
        for ok in ["AVIA", "BBCA", "A", "PGAS.JK", "ABC-1"] {
            assert!(valid_ticker(ok), "{ok}");
        }
        for bad in [
            "",
            "avia",
            "<b>",
            "A B",
            "-A",
            ".A",
            "ABCDEFGHIJKLM",
            "A;DROP",
            "A'B",
            "AVIA\n",
        ] {
            assert!(!valid_ticker(bad), "{bad:?}");
        }
    }

    #[test]
    fn only_loopback_binds() {
        assert!(is_loopback_bind("127.0.0.1:8088"));
        assert!(is_loopback_bind("[::1]:8088"));
        assert!(!is_loopback_bind("0.0.0.0:8088"));
        assert!(!is_loopback_bind("192.168.1.5:8088"));
        assert!(!is_loopback_bind("127.0.0.1.evil.com:80"));
    }
}
