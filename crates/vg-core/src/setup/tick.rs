/// IDX price fraction (A.6).
pub fn tick_size(price: f64) -> f64 {
    if price < 200.0 {
        1.0
    } else if price < 500.0 {
        2.0
    } else if price < 2_000.0 {
        5.0
    } else if price < 5_000.0 {
        10.0
    } else {
        25.0
    }
}

const EPS: f64 = 1e-9;

pub fn floor_to_tick(price: f64) -> f64 {
    let t = tick_size(price);
    (price / t + EPS).floor() * t
}

pub fn ceil_to_tick(price: f64) -> f64 {
    let t = tick_size(price);
    (price / t - EPS).ceil() * t
}
