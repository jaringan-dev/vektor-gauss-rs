//! Reads cases from stdin, prints one result line per case.
use std::io::BufRead;
use vg_core::*;

fn num(s: &str) -> Option<f64> {
    (s != "-").then(|| s.parse().unwrap())
}

fn main() {
    let (mut market, mut flows, mut levels, mut done) = (None, vec![], vec![], vec![]);
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let p: Vec<&str> = line.split(' ').collect();
        match p[0] {
            "C" => {
                let date = Date::new(p[1].parse().unwrap(), p[2].parse().unwrap(), p[3].parse().unwrap());
                market = Some(SessionMarketContext {
                    session_date: date,
                    day_value: num(p[4]),
                });
            }
            "F" => flows.push(BrokerFlowInput {
                broker_code: p[1].into(),
                buy_val: num(p[2]),
                sell_val: num(p[3]),
                net_val: num(p[4]),
            }),
            "L" => levels.push(BrokerLevelInput {
                side: if p[1] == "B" { Side::Buy } else { Side::Sell },
                broker_code: p[2].into(),
                val: num(p[3]),
            }),
            "D" => done.push(DoneLevelInput {
                board: p[1].into(),
                qty: num(p[2]),
                buy_aggressor_qty: num(p[3]),
                sell_aggressor_qty: num(p[4]),
            }),
            _ => {
                let s = evaluate_session(market.unwrap(), &flows, &levels, &done);
                let mut o: Vec<String> = vec![];
                let f = |v: f64| format!("{v:e}");
                let opt = |v: Option<f64>| v.map_or("-".to_string(), |v| format!("{v:e}"));
                match &s.bandar {
                    Some(b) => o.extend([
                        f(b.day_value),
                        f(b.cr3_buy),
                        f(b.cr5_buy),
                        f(b.cr3_sell),
                        f(b.cr5_sell),
                        f(b.bpi3),
                        f(b.bpi5),
                        b.top_buyer.clone(),
                        b.top_seller.clone(),
                        b.overlap3.to_string(),
                        b.n_buy_rungs.to_string(),
                        b.n_sell_rungs.to_string(),
                    ]),
                    None => o.push("nobandar".into()),
                }
                match s.net_buyers {
                    Some(n) => o.extend([
                        f(n.cr1),
                        f(n.cr3),
                        f(n.cr5),
                        n.n_net_buyers.to_string(),
                        f(n.total_net_buying),
                    ]),
                    None => o.push("nonet".into()),
                }
                match &s.aggressor {
                    Some(a) => o.extend([
                        f(a.qty),
                        f(a.haka_qty),
                        f(a.haki_qty),
                        f(a.unclassified_qty),
                        opt(a.haka_share),
                        opt(a.ratio),
                        f(a.coverage),
                        a.price_levels.to_string(),
                    ]),
                    None => o.push("noaggr".into()),
                }
                match s.divergence {
                    Some(d) => o.extend([
                        f(d.retail.0),
                        f(d.retail.1),
                        f(d.foreign_institutions.0),
                        f(d.foreign_institutions.1),
                        f(d.other.0),
                        f(d.other.1),
                        f(d.gap.0),
                        f(d.gap.1),
                        d.state.as_str().into(),
                    ]),
                    None => o.push("nodiv".into()),
                }
                for m in [
                    s.missing.net_buyers,
                    s.missing.bandar,
                    s.missing.aggressor,
                    s.missing.divergence,
                ] {
                    o.push(m.map_or("-".to_string(), |t| t.replace(' ', "_")));
                }
                println!("{}", o.join(" "));
                flows.clear();
                levels.clear();
                done.clear();
            }
        }
    }
}
