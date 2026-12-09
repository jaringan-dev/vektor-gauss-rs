/// Direction of a 3-month ownership change. `NoData` is the Python string `"nodata"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trend {
    #[default]
    NoData,
    Up,
    Down,
    Flat,
}

/// Everything `_classify` reads. `compute_components` fills the price-derived part. The rest comes from loaders that
/// live in `vg-db` (KSEI, free float, disclosures, broker metrics, scoring) and is set by the caller; `None` is "not
/// measurable".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Components {
    pub ticker: String,
    pub close: Option<f64>,
    pub atr14: Option<f64>,
    pub price_chg_5d: Option<f64>,
    pub nff_d0: Option<f64>,
    pub nff_w1: Option<f64>,
    pub nff_w2: Option<f64>,
    pub nff_w3: Option<f64>,
    pub nff_w4: Option<f64>,
    pub foreign_consistency_10d: Option<i32>,
    pub vol_surge: Option<f64>,
    pub rs_ihsg_5d: Option<f64>,
    pub rs_ihsg_10d: Option<f64>,
    pub rs_ihsg_20d: Option<f64>,
    pub nonreg_ratio: Option<f64>,
    pub avg_ticket: Option<f64>,
    pub avg_ticket_z: Option<f64>,
    pub bid_offer_imb: Option<f64>,
    pub float_ratio: Option<f64>,
    pub foreign_float_5d: Option<f64>,
    pub foreign_net_shares_5d: Option<f64>,
    /// 5d foreign net shares over the REAL free float; set by the caller.
    pub foreign_float2_5d: Option<f64>,
    pub disclosure_5d: Option<i64>,
    pub disclosure_20d: Option<i64>,
    pub bkr_foreign_net_d0: Option<f64>,
    pub bkr_foreign_net_5d: Option<f64>,
    pub bkr_cr3: Option<f64>,
    pub bkr_foreign_net_lo: Option<f64>,
    pub bkr_foreign_net_hi: Option<f64>,
    pub day_value: Option<f64>,
    pub bkr_foreign_inst_net: Option<f64>,
    pub bkr_dom_retail_net: Option<f64>,
    pub bkr_cr1: Option<f64>,
    pub bkr_top_buyer: Option<String>,
    pub bkr_top_buyer_ticket: Option<f64>,
    pub bkr_top_buyer_inv_rising: Option<bool>,
    pub bpi3: Option<f64>,
    pub bpi5: Option<f64>,
    pub bpi_overlap3: Option<usize>,
    pub aggr_haka_share: Option<f64>,
    pub aggr_ratio: Option<f64>,
    pub aggr_coverage: Option<f64>,
    pub retail_net_lo: Option<f64>,
    pub retail_net_hi: Option<f64>,
    pub finst_net_lo: Option<f64>,
    pub finst_net_hi: Option<f64>,
    pub retail_div_state: Option<String>,
    pub insider_akum: bool,
    pub insider_dist: bool,
    pub substantial_akum: bool,
    pub substantial_dist: bool,
    pub insider2_akum: bool,
    pub insider2_dist: bool,
    pub substantial2_akum: bool,
    pub substantial2_dist: bool,
    pub ksei_foreign_trend_3m: Trend,
    pub ksei_retail_trend_3m: Trend,
    pub ksei_foreign_pct: Option<f64>,
    pub ksei_inst_pct: Option<f64>,
    pub ksei_indiv_pct: Option<f64>,
    pub ksei_foreign_d3m: Option<f64>,
    pub ksei_inst_d3m: Option<f64>,
    pub ksei_indiv_d3m: Option<f64>,
    pub ksei2_foreign_trend: Trend,
    pub ksei2_inst_d3m: Option<f64>,
    pub ksei2_indiv_d3m: Option<f64>,
    pub quadrant: Option<&'static str>,
    pub data_flags: Vec<&'static str>,
}

impl Components {
    /// `c.ksei_*` from `_ksei_metrics` and `c.ksei2_*` from `ksei2_from_rows`.
    pub fn apply_ksei(&mut self, v1: &crate::ownership::KseiSnap, v2: (Trend, Option<f64>, Option<f64>)) {
        self.ksei_foreign_trend_3m = v1.foreign_trend;
        self.ksei_retail_trend_3m = v1.retail_trend;
        self.ksei_foreign_pct = v1.foreign_pct;
        self.ksei_inst_pct = v1.inst_pct;
        self.ksei_indiv_pct = v1.indiv_pct;
        self.ksei_foreign_d3m = v1.foreign_d3m;
        self.ksei_inst_d3m = v1.inst_d3m;
        self.ksei_indiv_d3m = v1.indiv_d3m;
        (self.ksei2_foreign_trend, self.ksei2_inst_d3m, self.ksei2_indiv_d3m) = v2;
    }

    /// The broker-house fields of `compute_day`.
    pub fn apply_broker(&mut self, b: &crate::cohort::BrokerSnap) {
        self.bkr_foreign_net_d0 = b.foreign_net_d0;
        self.bkr_foreign_net_5d = b.foreign_net_5d;
        self.bkr_cr3 = b.cr3;
        self.bkr_foreign_net_lo = b.foreign_net_lo;
        self.bkr_foreign_net_hi = b.foreign_net_hi;
        self.bkr_foreign_inst_net = b.foreign_inst_net;
        self.bkr_dom_retail_net = b.dom_retail_net;
        self.bkr_cr1 = b.cr1;
        self.bkr_top_buyer = b.top_buyer.clone();
        self.bkr_top_buyer_ticket = b.top_buyer_ticket;
        self.bkr_top_buyer_inv_rising = b.top_buyer_inv_rising;
    }

    /// `_apply_scoring`: a measure that could not be computed stays `None`.
    pub fn apply_scoring(&mut self, s: &crate::SessionScore) {
        if let Some(b) = &s.bandar {
            (self.bpi3, self.bpi5, self.bpi_overlap3) = (Some(b.bpi3), Some(b.bpi5), Some(b.overlap3));
        }
        if let Some(a) = &s.aggressor {
            (self.aggr_haka_share, self.aggr_ratio, self.aggr_coverage) = (a.haka_share, a.ratio, Some(a.coverage));
        }
        if let Some(d) = &s.divergence {
            (self.retail_net_lo, self.retail_net_hi) = (Some(d.retail.0), Some(d.retail.1));
            (self.finst_net_lo, self.finst_net_hi) = (Some(d.foreign_institutions.0), Some(d.foreign_institutions.1));
            self.retail_div_state = Some(d.state.as_str().to_string());
        }
    }

    /// v1 direction flags of the ticker today (all false when it has none).
    pub fn apply_direction_v1(&mut self, f: crate::DirectionFlags) {
        (self.insider_akum, self.insider_dist) = (f.insider_akum, f.insider_dist);
        (self.substantial_akum, self.substantial_dist) = (f.substantial_akum, f.substantial_dist);
    }

    /// v2 direction flags (market buys and sells only).
    pub fn apply_direction2(&mut self, f: crate::DirectionFlags) {
        (self.insider2_akum, self.insider2_dist) = (f.insider_akum, f.insider_dist);
        (self.substantial2_akum, self.substantial2_dist) = (f.substantial_akum, f.substantial_dist);
    }
}
