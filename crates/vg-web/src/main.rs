//! vg-web: local read-only server. `VG_RO_URL` (role vg_rec_ro) is required; `VG_WEB_ADDR` defaults to 127.0.0.1:8088 and only loopback is accepted.
//! GET only, and only for a loopback `Host` name. No login: on a server it is reached through `ssh -L` (D-022).

use vg_db::PgSource;
use vg_web::app::route;
use vg_web::{is_loopback_bind, is_loopback_host};

fn main() {
    let addr = std::env::var("VG_WEB_ADDR").unwrap_or_else(|_| "127.0.0.1:8088".into());
    if !is_loopback_bind(&addr) {
        eprintln!("vg-web: refusing to bind {addr}: only 127.0.0.1 or [::1] (no authentication exists yet)");
        std::process::exit(2);
    }
    let url = std::env::var("VG_RO_URL").unwrap_or_else(|_| {
        eprintln!("vg-web: VG_RO_URL is required (role vg_rec_ro)");
        std::process::exit(2);
    });
    let server = tiny_http::Server::http(&addr).unwrap_or_else(|e| {
        eprintln!("vg-web: cannot listen on {addr}: {e}");
        std::process::exit(1);
    });
    let trace = std::env::var("VG_WEB_TRACE").is_ok_and(|v| v == "1");
    // requests are served one at a time on this thread, so a per-thread cache is shared by all of them; VG_WEB_CACHE=0 turns it off
    vg_web::cache::enable(std::env::var("VG_WEB_CACHE").map_or(true, |v| v != "0"));
    eprintln!("vg-web: http://{addr}/ (read-only)");
    for req in server.incoming_requests() {
        let host = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Host"))
            .map(|h| h.value.as_str().to_string());
        if !host.as_deref().is_some_and(is_loopback_host) {
            let _ = req.respond(tiny_http::Response::from_string("forbidden host").with_status_code(403));
            continue;
        }
        if *req.method() != tiny_http::Method::Get {
            let _ = req.respond(tiny_http::Response::from_string("GET only").with_status_code(405));
            continue;
        }
        let started = std::time::Instant::now();
        let (code, html) = match PgSource::connect(&url) {
            Ok(mut src) if trace => {
                let mut timed = Timed {
                    inner: &mut src,
                    n: 0,
                    total: std::time::Duration::ZERO,
                };
                let out = route(&mut timed, req.url());
                eprintln!(
                    "vg-web trace: {} -> {} queries {:.0} ms in the database, {:.0} ms in all",
                    req.url(),
                    timed.n,
                    timed.total.as_secs_f64() * 1000.0,
                    started.elapsed().as_secs_f64() * 1000.0
                );
                out
            }
            Ok(mut src) => route(&mut src, req.url()),
            Err(e) => {
                // the message can name the host or role: log it, do not send it
                eprintln!("vg-web: database: {e}");
                (503, "database unavailable".into())
            }
        };
        if code == 301 || code == 302 {
            let mut res = tiny_http::Response::from_string("").with_status_code(code);
            res.add_header(header("Location", &html));
            let _ = req.respond(res);
            continue;
        }
        let mut res = tiny_http::Response::from_string(html).with_status_code(code);
        for (name, value) in HEADERS {
            res.add_header(header(name, value));
        }
        let _ = req.respond(res);
    }
}

/// `VG_WEB_TRACE=1`: one stderr line per slow query (50 ms and up) and one per page; off by default. Only the first 90 characters of a
/// statement are printed and statements carry no secrets (values from the URL are cleaned before they reach SQL).
struct Timed<'a> {
    inner: &'a mut PgSource,
    n: usize,
    total: std::time::Duration,
}

impl vg_db::Source for Timed<'_> {
    fn query(&mut self, sql: &str) -> Result<vg_db::Rows, vg_db::DbError> {
        let t = std::time::Instant::now();
        let r = self.inner.query(sql);
        let d = t.elapsed();
        self.n += 1;
        self.total += d;
        if d.as_millis() >= 50 {
            let head: String = sql
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(90)
                .collect();
            eprintln!("vg-web trace:   {:>5.0} ms  {head}", d.as_secs_f64() * 1000.0);
        }
        r
    }
}

/// Pages carry their own style and script and load nothing else; none of it may be framed or cached.
const HEADERS: [(&str, &str); 5] = [
    ("Content-Type", "text/html; charset=utf-8"),
    (
        "Content-Security-Policy",
        "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("Cache-Control", "no-store"),
];

fn header(name: &str, value: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static name, validated value")
}
