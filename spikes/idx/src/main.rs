//! Experiment: the two requests of `vg/sources/idx.py` (warm-up page, then the JSON endpoint) through `wreq`
//! imitating Chrome. Exactly two requests, no retry, no redirect.  Usage: spike-idx <YYYYMMDD> <output file>

use std::time::Duration;
use wreq_util::Emulation;

const BASE: &str = "https://www.idx.co.id";
const PAGE: &str = "/en/market-data/trading-summary/stock-summary";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (date, out) = (args.next().ok_or("date")?, args.next().ok_or("output file")?);
    let client = wreq::Client::builder()
        .emulation(Emulation::Chrome149)
        .cookie_store(true)
        .redirect(wreq::redirect::Policy::none())
        .timeout(Duration::from_secs(60))
        .build()?;

    let page = format!("{BASE}{PAGE}");
    let warm = client.get(&page).send().await?;
    println!("warm-up: HTTP {}", warm.status());
    tokio::time::sleep(Duration::from_millis(1200)).await;

    let url = format!("{BASE}/primary/TradingSummary/GetStockSummary?length=9999&start=0&date={date}");
    let resp = client
        .get(&url)
        .header("Accept", "application/json, text/plain, */*")
        .header("Referer", &page)
        .header("X-Requested-With", "XMLHttpRequest")
        .send()
        .await?;
    let status = resp.status();
    let kind = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let body = resp.bytes().await?;
    println!("data: HTTP {status}, {kind}, {} bytes", body.len());
    std::fs::write(out, &body)?;
    Ok(())
}
