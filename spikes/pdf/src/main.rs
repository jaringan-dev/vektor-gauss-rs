//! Experiment: `vg/sources/disclosure_pdf.py` on top of `pdf-extract`, printing the parsed result as JSON.
//! Words and lines are rebuilt from character positions the way pdfplumber does it (3 pt tolerances).

use pdf_extract::{output_doc, Document, MediaBox, OutputDev, OutputError, Transform};
use regex::Regex;
use serde_json::{json, Value};

const ANCHORS: [f64; 11] = [47.0, 97.0, 146.0, 198.0, 240.0, 299.0, 353.0, 406.0, 450.0, 494.0, 536.0];
const TOLERANCE: f64 = 3.0;
const ROW_GAP: f64 = 12.0;

#[derive(Clone)]
struct Glyph {
    x0: f64,
    x1: f64,
    top: f64,
    text: String,
}

#[derive(Default)]
struct Pages {
    height: f64,
    pages: Vec<Vec<Glyph>>,
}

impl OutputDev for Pages {
    fn begin_page(&mut self, _n: u32, mb: &MediaBox, _art: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.height = mb.ury - mb.lly;
        self.pages.push(Vec::new());
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn output_character(&mut self, trm: &Transform, width: f64, _spacing: f64, font_size: f64, c: &str) -> Result<(), OutputError> {
        let size = ((trm.m11 * font_size).hypot(trm.m12 * font_size)).abs();
        let x0 = trm.m31;
        if let Some(page) = self.pages.last_mut() {
            page.push(Glyph { x0, x1: x0 + width * size, top: self.height - trm.m32 - size, text: c.to_string() });
        }
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Lines top to bottom, each split into words left to right.
fn lines(glyphs: &[Glyph]) -> Vec<Vec<Glyph>> {
    let mut sorted = glyphs.to_vec();
    sorted.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut grouped: Vec<Vec<Glyph>> = Vec::new();
    for g in sorted {
        match grouped.last_mut() {
            Some(line) if g.top - line.last().unwrap().top <= TOLERANCE => line.push(g),
            _ => grouped.push(vec![g]),
        }
    }
    grouped
        .into_iter()
        .map(|mut line| {
            line.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            let mut words: Vec<Glyph> = Vec::new();
            let mut open = false;
            for g in line {
                if g.text.trim().is_empty() {
                    open = false;
                    continue;
                }
                match words.last_mut() {
                    Some(w) if open && g.x0 - w.x1 <= TOLERANCE => {
                        w.text.push_str(&g.text);
                        w.x1 = g.x1;
                        w.top = w.top.min(g.top);
                    }
                    _ => words.push(g),
                }
                open = true;
            }
            words
        })
        .collect()
}

fn column_text(band: &[Glyph], col: usize) -> String {
    let nearest = |x: f64| (0..ANCHORS.len()).min_by(|&a, &b| (ANCHORS[a] - x).abs().total_cmp(&(ANCHORS[b] - x).abs())).unwrap();
    let mut words: Vec<&Glyph> = band.iter().filter(|w| nearest(w.x0) == col).collect();
    words.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ").trim().to_string()
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() || s == "-" {
        return None;
    }
    s.replace('.', "").replace(',', ".").parse().ok()
}

fn percent(s: &str) -> Option<f64> {
    number(s.trim().trim_end_matches('%')).map(|v| v / 100.0)
}

fn date(s: &str) -> Option<String> {
    let c = Regex::new(r"(\d{1,2})-?\s*([A-Za-z]{3})-?\s*(\d{4})").unwrap().captures(s)?;
    let month = match c[2].to_lowercase().as_str() {
        "jan" => 1, "feb" => 2, "mar" => 3, "apr" => 4, "mei" => 5, "jun" => 6,
        "jul" => 7, "agu" | "ags" => 8, "sep" => 9, "okt" => 10, "nov" => 11, "des" => 12,
        _ => return None,
    };
    Some(format!("{}-{:02}-{:02}", &c[3], month, c[1].parse::<u32>().ok()?))
}

fn yes_no(s: &str) -> Option<bool> {
    match s.trim().to_lowercase().as_str() {
        "ya" | "yes" => Some(true),
        "tidak" | "no" => Some(false),
        _ => None,
    }
}

fn non_empty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

fn parse(path: &str) -> Value {
    let doc = Document::load(path).expect("pdf");
    let mut dev = Pages::default();
    output_doc(&doc, &mut dev).expect("extract");

    let english = Regex::new(r"\bREPORT OF OWNERSHIP\b").unwrap();
    let qty = Regex::new(r"^[\d.]+,\d{2}$").unwrap();
    let mut text = Vec::new();
    let mut rows = Vec::new();
    for page in &dev.pages {
        let page_lines = lines(page);
        let page_text = page_lines
            .iter()
            .map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n");
        if english.is_match(&page_text) {
            break;
        }
        text.push(page_text);

        let mut words: Vec<Glyph> = page_lines.into_iter().flatten().collect();
        words.sort_by(|a, b| a.top.total_cmp(&b.top));
        let mut bands: Vec<Vec<Glyph>> = Vec::new();
        for w in words {
            match bands.last_mut() {
                Some(band) if w.top - band.last().unwrap().top <= ROW_GAP => band.push(w),
                _ => bands.push(vec![w]),
            }
        }
        for band in bands {
            let q = column_text(&band, 6);
            if !qty.is_match(&q) {
                continue;
            }
            let kind = non_empty(column_text(&band, 0));
            let direction = kind.as_deref().map(|k| match k.trim().to_lowercase().as_str() {
                "pembelian" => "buy",
                "penjualan" => "sell",
                _ => "other",
            });
            let owner = column_text(&band, 3);
            let mut raw = band.clone();
            raw.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.x0.total_cmp(&b.x0)));
            rows.push(json!({
                "transaction_type": kind,
                "direction": direction,
                "repurchase_agreement": yes_no(&column_text(&band, 1)),
                "ownership_status": non_empty(column_text(&band, 2)),
                "direct_investor": non_empty(owner).filter(|o| o != "-"),
                "shares_qty": number(&q),
                "share_class": non_empty(column_text(&band, 7)),
                "price": number(&column_text(&band, 8)),
                "transaction_date": date(&column_text(&band, 9)),
                "purpose": non_empty(column_text(&band, 10)),
                "raw_row": raw.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" | "),
            }));
        }
    }

    let text = text.join("\n");
    let find = |pattern: &str| Regex::new(pattern).unwrap().captures(&text).map(|c| c[1].trim().to_string());
    let s = |o: Option<String>| o.unwrap_or_default();
    json!({
        "header": {
            "reporter_name": find(r"Nama \(sesuai SID\)\s*:\s*(.+)"),
            "is_insider": yes_no(&s(find(r"Anggota Direksi/Dewan Komisaris\s*:\s*(\S+)"))),
            "position": find(r"Jabatan\s*:\s*(.+)"),
            "citizenship": find(r"Kewarganegaraan\s*:\s*(.+)"),
            "shares_before": number(&s(find(r"Jumlah Saham Sebelum Transaksi\s*:\s*([\d.,]+)"))),
            "voting_rights_before": percent(&s(find(r"Hak Suara Sebelum Transaksi\s*:\s*([\d,]+)\s*%"))),
            "shares_after": number(&s(find(r"Jumlah Saham Setelah Transaksi\s*:\s*([\d.,]+)"))),
            "voting_rights_after": percent(&s(find(r"Hak Suara Setelah Transaksi\s*:\s*([\d,]+)\s*%"))),
            "is_controller": yes_no(&s(find(r"Keterangan Pengendali\s*:\s*(\S+)"))),
        },
        "transactions": rows,
    })
}

fn main() {
    let out: Vec<Value> = std::env::args().skip(1).map(|p| parse(&p)).collect();
    println!("{}", serde_json::to_string(&out).unwrap());
}
