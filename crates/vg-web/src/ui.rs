//! Shared look of every page: tokens (CSS variables, dark and light), layout, and small components. No JavaScript framework; the one inline
//! script only toggles the theme. Every dynamic value goes through `esc` (use `Cell::text` / `text` for text, `raw` only for markup built here).

use crate::esc;

/// Where a nav entry leads and whether the page exists in this build.
pub struct NavItem {
    pub key: &'static str,
    pub label: &'static str,
    pub href: &'static str,
    pub ready: bool,
}

/// The eight pages of the plan (docs/spec/PAGES-PLAN.md). `Stock` is reached through the search box and the setup lists, so it has no entry of its own.
pub const NAV: [NavItem; 7] = [
    NavItem {
        key: "today",
        label: "Today",
        href: "/",
        ready: true,
    },
    NavItem {
        key: "setups",
        label: "Setups",
        href: "/setups",
        ready: true,
    },
    NavItem {
        key: "screener",
        label: "Screener",
        href: "/screener",
        ready: true,
    },
    NavItem {
        key: "market",
        label: "Market",
        href: "/market",
        ready: true,
    },
    NavItem {
        key: "brokers",
        label: "Brokers",
        href: "/brokers",
        ready: true,
    },
    NavItem {
        key: "eval",
        label: "Evidence",
        href: "/eval",
        ready: true,
    },
    NavItem {
        key: "system",
        label: "System",
        href: "/system",
        ready: true,
    },
];

/// What every page header needs.
pub struct Ctx<'a> {
    pub banner: &'a str,
    /// Nav key of the current page, or "" (for example the stock page).
    pub active: &'a str,
}

pub const CSS: &str = "\
:root{--bg:#0e1420;--panel:#151d2c;--line:#243047;--text:#dbe3f0;--mute:#8a97ad;--accent:#4aa3ff;--good:#3ecf8e;--bad:#ff6b6b;--warn:#f5b84b;--ban:#a33;--r:8px}\
[data-theme=light]{--bg:#f4f6fa;--panel:#fff;--line:#d9dfea;--text:#1b2433;--mute:#5d6b82;--accent:#1f6fd1;--good:#13824f;--bad:#c93a3a;--warn:#a86a00;--ban:#b03030}\
@media (prefers-color-scheme:light){:root:not([data-theme=dark]){--bg:#f4f6fa;--panel:#fff;--line:#d9dfea;--text:#1b2433;--mute:#5d6b82;--accent:#1f6fd1;--good:#13824f;--bad:#c93a3a;--warn:#a86a00;--ban:#b03030}}\
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:14px/1.45 system-ui,sans-serif;font-variant-numeric:tabular-nums}\
a{color:var(--accent);text-decoration:none}a:hover{text-decoration:underline}\
.ban{background:var(--ban);color:#fff;padding:5px 14px;font-weight:600;font-size:12px}\
.app{display:grid;grid-template-columns:190px 1fr;min-height:100vh}\
.side{background:var(--panel);border-right:1px solid var(--line);padding:14px 10px}\
.brand{font-weight:700;margin:0 8px 12px}.side a{display:block;padding:6px 8px;border-radius:6px;color:var(--text)}\
.side a.on{background:var(--line);font-weight:600}.side .off{display:block;padding:6px 8px;color:var(--mute)}\
.side .off small{font-size:10px;border:1px solid var(--line);border-radius:4px;padding:0 4px;margin-left:4px}\
.side a.help{margin-top:10px;color:var(--mute);font-size:13px}.side button{margin:14px 8px 0;background:none;border:1px solid var(--line);color:var(--mute);border-radius:6px;padding:3px 8px;cursor:pointer}\
main{padding:16px 22px;max-width:1500px;min-width:0}main>p,.lede,details p{max-width:96ch}h1{font-size:22px;margin:0}.lede{color:var(--mute);margin:2px 0 14px}\
h2{font-size:15px;margin:22px 0 8px}form.find{margin:0 0 14px}form.find input{width:220px}input,select,button{background:var(--panel);border:1px solid var(--line);color:var(--text);border-radius:6px;padding:5px 10px}\
.tiles{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:10px;margin:8px 0}\
.tile{background:var(--panel);border:1px solid var(--line);border-radius:var(--r);padding:10px 12px}.tile b{display:block;font-size:20px}.tile span{color:var(--mute);font-size:12px}\
table{border-collapse:collapse;width:100%;background:var(--panel);border:1px solid var(--line);border-radius:var(--r);overflow:hidden}\
th,td{padding:5px 10px;border-bottom:1px solid var(--line);text-align:right;white-space:nowrap}th{color:var(--mute);font-weight:600;font-size:12px;cursor:pointer}th[data-dir=asc]::after{content:\" \\25B2\";font-size:9px}th[data-dir=desc]::after{content:\" \\25BC\";font-size:9px}\
th:first-child,td:first-child{text-align:left;position:sticky;left:0;background:var(--panel)}tr:last-child td{border-bottom:0}.scroll{overflow-x:auto}table:has(td .txt) th:nth-child(2){text-align:left}td .txt{display:block;min-width:28ch;max-width:72ch;white-space:normal;text-align:left}\
.tabs{display:flex;flex-wrap:wrap;gap:4px;border-bottom:1px solid var(--line);margin:10px 0 14px}.tabs a{padding:6px 12px;color:var(--mute);border-bottom:2px solid transparent}\
.tabs a.on{color:var(--text);border-color:var(--accent);font-weight:600}\
.badge{display:inline-block;font-size:11px;border-radius:10px;padding:1px 8px;border:1px solid var(--line);color:var(--mute)}\
.badge.ok{color:var(--good);border-color:var(--good)}.badge.no{color:var(--bad);border-color:var(--bad)}.badge.wait{color:var(--warn);border-color:var(--warn)}\
.up{color:var(--good)}.dn{color:var(--bad)}.mute{color:var(--mute)}\
details{background:var(--panel);border:1px solid var(--line);border-radius:var(--r);padding:8px 12px;margin:12px 0}summary{cursor:pointer;color:var(--mute)}\
.foot{color:var(--mute);font-size:12px;margin-top:26px}svg.spark{vertical-align:middle}\
@media (max-width:760px){.app{grid-template-columns:1fr}.side{display:flex;flex-wrap:wrap;gap:4px;border-right:0;border-bottom:1px solid var(--line)}.brand{width:100%}}";

/// Click a column heading to sort that table's rows in the browser (numbers, Rp15.69T, percentages, else text). Nothing is fetched: a table
/// the server cut to one page is sorted over the rows shown.
const SORT_JS: &str = r#"function vgSort(th){var tb=th.closest('table'),i=th.cellIndex,rows=[].slice.call(tb.rows,1),dir=th.getAttribute('data-dir')==='asc'?'desc':'asc';
[].forEach.call(tb.rows[0].cells,function(c){c.removeAttribute('data-dir')});th.setAttribute('data-dir',dir);
function key(r){var t=((r.cells[i]||{}).textContent||'').trim();if(/^\d{4}-\d{2}-\d{2}/.test(t)||/^\d{2}:\d{2}/.test(t))return t;
var m=t.replace(/Rp/g,'').replace(/,/g,'').match(/^([+\-]?\d+(?:\.\d+)?)\s*([TBMK])?/);if(!m)return t.toLowerCase();var x=parseFloat(m[1]),k={T:1e12,B:1e9,M:1e6,K:1e3}[m[2]];return k?x*k:x}
var ks=rows.map(function(r,n){return{r:r,k:key(r),n:n}}),s=dir==='asc'?1:-1;
ks.sort(function(a,b){var x=a.k,y=b.k,nx=typeof x==='number',ny=typeof y==='number';if(nx&&ny)return(x-y)*s||a.n-b.n;if(nx!==ny)return nx?-1:1;return(x<y?-1:x>y?1:0)*s||a.n-b.n});
ks.forEach(function(o){tb.tBodies[0].appendChild(o.r)})}
document.addEventListener('click',function(e){var th=e.target.closest&&e.target.closest('th');if(th&&th.closest('table')&&th.closest('table').rows.length>2)vgSort(th)});"#;

const THEME_JS: &str = "(function(){var t=localStorage.getItem('vgTheme');if(t)document.documentElement.setAttribute('data-theme',t)})();\
function vgTheme(){var d=document.documentElement,n=(d.getAttribute('data-theme')==='light')?'dark':'light';d.setAttribute('data-theme',n);localStorage.setItem('vgTheme',n)}";

/// The page text without the stylesheet and the script (what a reader sees; used by tests that look for forbidden figures).
pub fn visible(html: &str) -> String {
    let mut out = html.to_string();
    for (a, b) in [("<style>", "</style>"), ("<script>", "</script>")] {
        while let (Some(i), Some(j)) = (out.find(a), out.find(b)) {
            if j < i {
                break;
            }
            out.replace_range(i..j + b.len(), "");
        }
    }
    out
}

/// A whole page: banner, side nav with the search box, header (title and the question the page answers), body, and the standing footnote.
pub fn page(ctx: &Ctx, title: &str, lede: &str, body: &str) -> String {
    let mut nav = String::new();
    for n in &NAV {
        if !n.ready {
            nav.push_str(&format!(
                "<span class=\"off\">{}<small>not in local build</small></span>",
                esc(n.label)
            ));
        } else if n.key == ctx.active {
            nav.push_str(&format!("<a class=\"on\" href=\"{}\">{}</a>", n.href, esc(n.label)));
        } else {
            nav.push_str(&format!("<a href=\"{}\">{}</a>", n.href, esc(n.label)));
        }
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{t} - Vektor Gauss v2</title><style>{css}</style><script>{js}</script></head><body>\
<div class=\"ban\">{ban}</div><div class=\"app\"><nav class=\"side\"><div class=\"brand\">Vektor Gauss v2</div>{nav}\
<a class=\"help\" href=\"/help\">Help and glossary</a><button type=\"button\" onclick=\"vgTheme()\">Light / dark</button></nav><main>\
<form class=\"find\" action=\"/go\" method=\"get\"><input name=\"q\" placeholder=\"Stock code or name, e.g. AVIA\" maxlength=\"40\" autocomplete=\"off\"></form>\
<h1>{t}</h1><p class=\"lede\">{l}</p>{body}\
<p class=\"foot\">Not tested: every figure is a description of recorded state, not evidence of an edge. Read-only; no trade advice.</p></main></div></body></html>",
        t = esc(title),
        l = esc(lede),
        ban = esc(ctx.banner),
        css = CSS,
        js = [THEME_JS, SORT_JS].concat(),
        nav = nav,
        body = body
    )
}

/// One table cell: `text` is escaped, `raw` must be markup built in this crate.
pub struct Cell(pub String);

impl Cell {
    pub fn text(s: &str) -> Cell {
        Cell(esc(s))
    }
    pub fn raw(s: String) -> Cell {
        Cell(s)
    }
    pub fn num(v: Option<f64>, decimals: usize) -> Cell {
        Cell(v.map_or("-".into(), |x| format!("{x:.decimals$}")))
    }
    /// A signed percentage with green for up and red for down.
    pub fn pct(v: Option<f64>) -> Cell {
        match v {
            None => Cell("-".into()),
            Some(x) => Cell(format!(
                "<span class=\"{}\">{x:+.2}%</span>",
                if x > 0.0 {
                    "up"
                } else if x < 0.0 {
                    "dn"
                } else {
                    "mute"
                }
            )),
        }
    }
    pub fn link(href: &str, label: &str) -> Cell {
        Cell(format!("<a href=\"{}\">{}</a>", esc(href), esc(label)))
    }
}

/// Header row plus rows; an empty body says so instead of drawing a bare header.
pub fn table(headers: &[&str], rows: &[Vec<Cell>]) -> String {
    if rows.is_empty() {
        return "<p class=\"mute\">Nothing to show.</p>".into();
    }
    let mut s = String::from("<div class=\"scroll\"><table><tr>");
    for h in headers {
        s.push_str(&format!("<th>{}</th>", esc(h)));
    }
    s.push_str("</tr>");
    for r in rows {
        s.push_str("<tr>");
        for c in r {
            s.push_str(&format!("<td>{}</td>", c.0));
        }
        s.push_str("</tr>");
    }
    s.push_str("</table></div>");
    s
}

/// A number card: big value, small label, optional note.
pub fn tile(label: &str, value: &str, note: &str) -> String {
    let n = if note.is_empty() {
        String::new()
    } else {
        format!("<span> {}</span>", esc(note))
    };
    format!(
        "<div class=\"tile\"><span>{}</span><b>{}</b>{}</div>",
        esc(label),
        esc(value),
        n
    )
}

pub fn tiles(items: &[String]) -> String {
    format!("<div class=\"tiles\">{}</div>", items.concat())
}

/// Tabs through `?tab=`. `items` are (key, label); an unknown `current` falls back to the first. Returns (html, the key shown).
pub fn tabs<'a>(
    base: &str,
    extra_query: &str,
    items: &'a [(&'a str, &'a str)],
    current: Option<&str>,
) -> (String, &'a str) {
    let shown = items
        .iter()
        .map(|i| i.0)
        .find(|k| Some(*k) == current)
        .unwrap_or(items[0].0);
    let mut s = String::from("<div class=\"tabs\">");
    for (k, label) in items {
        let q = if extra_query.is_empty() {
            format!("?tab={k}")
        } else {
            format!("?{extra_query}&tab={k}")
        };
        s.push_str(&format!(
            "<a class=\"{}\" href=\"{}{}\">{}</a>",
            if *k == shown { "on" } else { "" },
            esc(base),
            esc(&q),
            esc(label)
        ));
    }
    s.push_str("</div>");
    (s, shown)
}

/// Evidence status next to a setup or a table. Anything not exactly known is shown as `Not tested`.
pub fn badge(status: &str) -> String {
    let (class, label) = match status {
        "Supported" => ("ok", "Supported"),
        "Not supported" => ("no", "Not supported"),
        "Inconclusive" => ("wait", "Inconclusive"),
        _ => ("", "Not tested"),
    };
    format!("<span class=\"badge {class}\">{label}</span>")
}

/// A figure that is only known to lie in `[lo, hi]` (broker group nets).
pub fn range(lo: f64, hi: f64) -> String {
    format!("[{lo:.1}, {hi:.1}]")
}

/// Collapsed explanation, so long "how to read" text does not fill the screen.
pub fn details(summary: &str, html: &str) -> String {
    format!("<details><summary>{}</summary>{}</details>", esc(summary), html)
}

/// Small line chart of the values (oldest first); missing values break nothing, they are skipped. Fixed 120 x 28 box.
pub fn sparkline(values: &[Option<f64>]) -> String {
    let pts: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.filter(|x| x.is_finite()).map(|x| (i, x)))
        .collect();
    if pts.len() < 2 {
        return String::new();
    }
    let (lo, hi) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.1), h.max(p.1)));
    let span = if hi > lo { hi - lo } else { 1.0 };
    let last = (values.len() - 1).max(1) as f64;
    let path: Vec<String> = pts
        .iter()
        .map(|(i, v)| {
            format!(
                "{:.1},{:.1}",
                *i as f64 / last * 118.0 + 1.0,
                26.0 - (v - lo) / span * 24.0
            )
        })
        .collect();
    format!("<svg class=\"spark\" width=\"120\" height=\"28\" viewBox=\"0 0 120 28\" role=\"img\"><polyline fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" points=\"{}\"/></svg>", path.join(" "))
}

/// Colours of the up to ten lines of `lines_chart` (five buyers, five sellers).
pub const LINE_COLORS: [&str; 10] = [
    "#3ecf8e", "#4aa3ff", "#f5b84b", "#b48cff", "#2fd4d4", "#ff6b6b", "#ff9f43", "#e056a0", "#a3a3a3", "#c8d94a",
];

/// Running-net lines over days (oldest first): (values, dashed). A zero line is drawn; nothing is drawn for fewer than two days.
pub fn lines_chart(lines: &[(Vec<f64>, bool)]) -> String {
    let n = lines.iter().map(|l| l.0.len()).max().unwrap_or(0);
    if n < 2 {
        return String::new();
    }
    let all = lines.iter().flat_map(|l| l.0.iter().copied()).filter(|v| v.is_finite());
    let (lo, hi) = all.fold((0.0f64, 0.0f64), |(l, h), v| (l.min(v), h.max(v)));
    let span = if hi > lo { hi - lo } else { 1.0 };
    let (w, h) = (720.0, 240.0);
    let y = |v: f64| h - 8.0 - (v - lo) / span * (h - 16.0);
    let mut s = format!("<svg class=\"chart\" width=\"100%\" viewBox=\"0 0 {w} {h}\" role=\"img\"><line x1=\"0\" x2=\"{w}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"currentColor\" stroke-opacity=\".35\" stroke-dasharray=\"2 3\"/>", y(0.0));
    for (i, (vals, dashed)) in lines.iter().enumerate() {
        for run in vals
            .iter()
            .enumerate()
            .collect::<Vec<_>>()
            .split(|(_, v)| !v.is_finite())
        {
            if run.is_empty() {
                continue;
            }
            let pts: Vec<String> = run
                .iter()
                .map(|(k, v)| format!("{:.1},{:.1}", *k as f64 / (n - 1) as f64 * (w - 2.0) + 1.0, y(**v)))
                .collect();
            s.push_str(&format!(
                "<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"1.6\"{} points=\"{}\"/>",
                LINE_COLORS[i % LINE_COLORS.len()],
                if *dashed { " stroke-dasharray=\"5 3\"" } else { "" },
                pts.join(" ")
            ));
        }
    }
    s.push_str("</svg>");
    s
}

/// Price lines over sessions (oldest first): (stroke, values). The y axis runs from the lowest to the highest value drawn, not from zero;
/// a missing value breaks its line. Nothing is drawn for fewer than two sessions or without any value.
pub fn price_chart(lines: &[(&str, Vec<Option<f64>>)], first: &str, last: &str) -> String {
    let n = lines.iter().map(|l| l.1.len()).max().unwrap_or(0);
    let all = lines
        .iter()
        .flat_map(|l| l.1.iter().flatten().copied())
        .filter(|v| v.is_finite());
    let (lo, hi) = all.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
    if n < 2 || lo > hi {
        return String::new();
    }
    let span = if hi > lo { hi - lo } else { 1.0 };
    let (w, h) = (720.0, 260.0);
    let x = |k: usize| k as f64 / (n - 1) as f64 * (w - 2.0) + 1.0;
    let y = |v: f64| h - 24.0 - (v - lo) / span * (h - 40.0);
    let mut s = format!("<svg class=\"chart\" width=\"100%\" viewBox=\"0 0 {w} {h}\" role=\"img\">");
    for (stroke, vals) in lines {
        let mut run: Vec<String> = Vec::new();
        for (k, v) in vals
            .iter()
            .map(|v| v.filter(|x| x.is_finite()))
            .chain([None])
            .enumerate()
        {
            match v {
                Some(v) => run.push(format!("{:.1},{:.1}", x(k), y(v))),
                None if !run.is_empty() => {
                    s.push_str(&format!(
                        "<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"1.6\" points=\"{}\"/>",
                        esc(stroke),
                        run.join(" ")
                    ));
                    run.clear();
                }
                None => {}
            }
        }
    }
    s.push_str(&format!(
        "<g fill=\"currentColor\" fill-opacity=\".6\" font-size=\"11\"><text x=\"2\" y=\"11\">{hi:.0}</text><text x=\"2\" y=\"{0}\">{lo:.0}</text>\
<text x=\"2\" y=\"{1}\">{2}</text><text x=\"{w}\" y=\"{1}\" text-anchor=\"end\">{3}</text></g></svg>",
        h - 26.0,
        h - 4.0,
        esc(first),
        esc(last)
    ));
    s
}

/// One bar per session (oldest first) around a zero line: (value, colour). A missing value leaves its slot empty.
pub fn bar_chart(bars: &[(Option<f64>, &str)], first: &str, last: &str) -> String {
    bar_chart_scaled(bars, first, last, |max| format!("+{max:.3}"))
}

/// `bar_chart` with the scale label written by `scale` from the largest absolute value (rupiah need words, ratios need decimals).
pub fn bar_chart_scaled(
    bars: &[(Option<f64>, &str)],
    first: &str,
    last: &str,
    scale: impl Fn(f64) -> String,
) -> String {
    let max = bars
        .iter()
        .filter_map(|b| b.0)
        .filter(|v| v.is_finite())
        .fold(0.0f64, |m, v| m.max(v.abs()));
    if bars.is_empty() || max == 0.0 {
        return String::new();
    }
    let (w, h) = (720.0, 160.0);
    let mid = (h - 16.0) / 2.0;
    let slot = w / bars.len() as f64;
    let mut s = format!(
        "<svg class=\"chart\" width=\"100%\" viewBox=\"0 0 {w} {h}\" role=\"img\"><line x1=\"0\" x2=\"{w}\" y1=\"{mid}\" y2=\"{mid}\" stroke=\"currentColor\" stroke-opacity=\".35\"/>"
    );
    for (i, (v, colour)) in bars.iter().enumerate() {
        let Some(v) = v.filter(|x| x.is_finite()) else { continue };
        let len = v.abs() / max * (mid - 12.0);
        let top = if v >= 0.0 { mid - len } else { mid };
        s.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{top:.1}\" width=\"{:.1}\" height=\"{len:.1}\" style=\"fill:{}\"/>",
            i as f64 * slot + slot * 0.1,
            slot * 0.8,
            esc(colour)
        ));
    }
    s.push_str(&format!(
        "<g fill=\"currentColor\" fill-opacity=\".6\" font-size=\"11\"><text x=\"2\" y=\"11\">{top}</text><text x=\"2\" y=\"{0}\">{1}</text><text x=\"{w}\" y=\"{0}\" text-anchor=\"end\">{2}</text></g></svg>",
        h - 4.0,
        esc(first),
        esc(last),
        top = esc(&scale(max))
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIL: &str = "<img src=x onerror=alert(1)>";

    #[test]
    fn price_chart_scales_to_the_data_and_breaks_at_gaps() {
        let h = price_chart(
            &[("red", vec![Some(100.0), Some(110.0), None, Some(120.0), Some(105.0)])],
            "a",
            EVIL,
        );
        assert_eq!(h.matches("<polyline").count(), 2, "{h}");
        assert!(h.contains(">120</text>") && h.contains(">100</text>"), "{h}");
        assert!(!h.contains("<img"), "{h}");
        assert_eq!(price_chart(&[("red", vec![None, None])], "a", "b"), "");
        assert_eq!(price_chart(&[("red", vec![Some(1.0)])], "a", "b"), "");
    }

    #[test]
    fn bar_chart_draws_only_known_values() {
        let h = bar_chart(&[(Some(0.2), "g"), (None, "g"), (Some(-0.4), "r")], "a", "b");
        assert_eq!(h.matches("<rect").count(), 2, "{h}");
        assert!(h.contains("+0.400"), "{h}");
        assert_eq!(bar_chart(&[(None, "g")], "a", "b"), "");
    }

    fn ctx() -> Ctx<'static> {
        Ctx {
            banner: "LOCAL SANDBOX",
            active: "today",
        }
    }

    #[test]
    fn page_escapes_and_marks_the_active_entry() {
        let h = page(
            &Ctx {
                banner: EVIL,
                active: "setups",
            },
            EVIL,
            EVIL,
            "<p>ok</p>",
        );
        assert!(!h.contains("<img"), "{h}");
        assert!(h.contains("<a class=\"on\" href=\"/setups\">Setups</a>"));
        assert!(h.contains("<a href=\"/market\">Market</a>"));
        assert!(h.contains("<form class=\"find\" action=\"/go\""));
    }

    #[test]
    fn eight_pages_minus_stock_are_in_the_nav() {
        assert_eq!(NAV.len(), 7);
        assert!(NAV.iter().all(|n| n.ready));
        assert!(page(&ctx(), "t", "l", "").contains("LOCAL SANDBOX"));
    }

    #[test]
    fn cells_escape_text_and_empty_tables_say_so() {
        let t = table(&[EVIL], &[vec![Cell::text(EVIL), Cell::link(EVIL, EVIL)]]);
        assert!(!t.contains("<img"), "{t}");
        assert!(table(&["a"], &[]).contains("Nothing to show"));
    }

    #[test]
    fn percent_cell_colours_by_sign() {
        assert!(Cell::pct(Some(1.5)).0.contains("class=\"up\""));
        assert!(Cell::pct(Some(-1.5)).0.contains("class=\"dn\""));
        assert!(Cell::pct(Some(0.0)).0.contains("mute"));
        assert_eq!(Cell::pct(None).0, "-");
    }

    #[test]
    fn unknown_tab_falls_back_to_the_first() {
        let items = [("a", "A"), ("b", "B")];
        assert_eq!(tabs("/x", "", &items, Some("zzz")).1, "a");
        assert_eq!(tabs("/x", "", &items, None).1, "a");
        let (h, shown) = tabs("/x", "date=2026-12-09", &items, Some("b"));
        assert_eq!(shown, "b");
        assert!(h.contains("href=\"/x?date=2026-12-09&amp;tab=b\""));
    }

    #[test]
    fn badge_defaults_to_not_tested() {
        assert!(badge("Supported").contains("ok"));
        assert!(badge("whatever").contains("Not tested"));
        assert!(badge(EVIL).contains("Not tested") && !badge(EVIL).contains("<img"));
    }

    #[test]
    fn sparkline_needs_two_points_and_stays_in_its_box() {
        assert_eq!(sparkline(&[Some(1.0)]), "");
        assert_eq!(sparkline(&[None, None, Some(1.0)]), "");
        let s = sparkline(&[Some(1.0), None, Some(3.0), Some(2.0), Some(f64::NAN)]);
        assert!(s.contains("polyline"));
        assert!(!s.contains("NaN"));
        let flat = sparkline(&[Some(5.0), Some(5.0)]);
        assert!(flat.contains("polyline") && !flat.contains("NaN") && !flat.contains("inf"));
    }

    #[test]
    fn lines_chart_stays_in_its_box() {
        assert_eq!(lines_chart(&[(vec![1.0], false)]), "");
        let s = lines_chart(&[(vec![0.0, 5.0, -3.0], false), (vec![f64::NAN, 1.0, 2.0], true)]);
        assert!(s.contains("polyline") && s.contains("stroke-dasharray=\"5 3\""));
        assert!(!s.contains("NaN") && !s.contains("inf"));
        assert!(!lines_chart(&[(vec![2.0, 2.0], false)]).contains("NaN")); // flat line
    }

    #[test]
    fn every_page_carries_the_sort_script_and_it_is_inline_only() {
        let ctx = Ctx {
            banner: "b",
            active: "",
        };
        let h = page(&ctx, "T", "l", "<p>x</p>");
        assert!(h.contains("function vgSort(th)") && h.contains("th[data-dir=asc]"));
        assert!(
            !h.contains("src=\"http") && !h.contains("fetch("),
            "the script loads and sends nothing"
        );
    }

    #[test]
    fn tiles_and_details_escape() {
        assert!(!tile(EVIL, EVIL, EVIL).contains("<img"));
        assert!(!details(EVIL, "<p>x</p>").contains("<img"));
        assert_eq!(range(-1.0, 2.5), "[-1.0, 2.5]");
    }
}
