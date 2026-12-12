//! vg-web: local, read-only pages for Vektor Gauss v2 (stage 5, first slice). Rendering is pure (data in, HTML out) so it can be tested without a database.
//! Every dynamic value goes through `esc`. The server (`main.rs`) binds loopback only and refuses other `Host` names. There is no login: on a server the only way in is an
//! ssh tunnel (D-022), so the ssh key is the authentication. It must not be put behind a public proxy without a login of its own.

pub mod app;
pub mod brokers;
pub mod cache;
pub mod coverage;
pub mod evidence;
pub mod financials;
pub mod insider;
pub mod inventory;
pub mod market;
pub mod movers;
pub mod ownership;
pub mod pages;
pub mod pipeline;
pub mod retail;
pub mod screener;
pub mod search;
pub mod season;
pub mod setupscreen;
pub mod stalker;
pub mod tape;
pub mod txchart;
pub mod ui;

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

/// Strict `YYYY-MM-DD` of a real calendar day (the shared `parse_date` also accepts month 13 and short forms).
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let (y, m, d): (u32, u32, u32) = (
        s[..4].parse().unwrap_or(0),
        s[5..7].parse().unwrap_or(0),
        s[8..].parse().unwrap_or(0),
    );
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return false,
    };
    y >= 1990 && (1..=dim).contains(&d)
}

/// True only when the `Host` header names the loopback interface. A web page on another name that resolves to 127.0.0.1 (DNS
/// rebinding) sends its own name here and is refused. Any port is accepted: an ssh tunnel may use another local one.
pub fn is_loopback_host(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix("[::1]") {
        if !(rest.is_empty() || rest.strip_prefix(':').is_some_and(is_port)) {
            return false;
        }
        return true;
    } else {
        match host.split_once(':') {
            Some((name, port)) if is_port(port) => name,
            Some(_) => return false,
            None => host,
        }
    };
    name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")
}

fn is_port(p: &str) -> bool {
    !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())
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
    fn date_rules() {
        for ok in ["2026-12-09", "2024-02-29", "1990-01-01"] {
            assert!(valid_date(ok), "{ok}");
        }
        for bad in [
            "",
            "2026-13-01",
            "2026-1-1",
            "2026-02-29",
            "2026-04-31",
            "-026-12-09",
            "2026-12-09 ",
            "2026-12-09'",
            "1989-12-31",
            "２０２６-12-09",
        ] {
            assert!(!valid_date(bad), "{bad:?}");
        }
    }

    #[test]
    fn only_loopback_host_headers() {
        for ok in [
            "127.0.0.1",
            "127.0.0.1:8088",
            "localhost:9000",
            "LocalHost",
            "[::1]:8088",
            "[::1]",
        ] {
            assert!(is_loopback_host(ok), "{ok}");
        }
        for bad in [
            "",
            "evil.com",
            "evil.com:8088",
            "127.0.0.1.evil.com",
            "localhost.evil.com:8088",
            "127.0.0.1:8088@evil.com",
            "127.0.0.1:",
            "[::1]evil.com",
            "0.0.0.0:8088",
        ] {
            assert!(!is_loopback_host(bad), "{bad}");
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
