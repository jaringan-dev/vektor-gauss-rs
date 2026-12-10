//! vg-web: local read-only server. `VG_RO_URL` (role vg_rec_ro) is required; `VG_WEB_ADDR` defaults to 127.0.0.1:8088 and only loopback is accepted.
//!   GET /  /stock/TICKER?date=YYYY-MM-DD  /eval  /health

use vg_db::PgSource;
use vg_web::app::route;
use vg_web::is_loopback_bind;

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
    eprintln!("vg-web: http://{addr}/ (read-only, local sandbox)");
    for req in server.incoming_requests() {
        if *req.method() != tiny_http::Method::Get {
            let _ = req.respond(tiny_http::Response::from_string("GET only").with_status_code(405));
            continue;
        }
        let (code, html) = match PgSource::connect(&url) {
            Ok(mut src) => route(&mut src, req.url()),
            Err(e) => (503, format!("database unavailable: {}", vg_web::esc(&e.to_string()))),
        };
        if code == 301 || code == 302 {
            let loc = tiny_http::Header::from_bytes(&b"Location"[..], html.as_bytes())
                .expect("path made of validated characters");
            let _ = req.respond(
                tiny_http::Response::from_string("")
                    .with_status_code(code)
                    .with_header(loc),
            );
            continue;
        }
        let ct = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
            .expect("static header");
        let _ = req.respond(
            tiny_http::Response::from_string(html)
                .with_status_code(code)
                .with_header(ct),
        );
    }
}
