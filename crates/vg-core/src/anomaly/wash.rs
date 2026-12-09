use crate::params::{BPI_HIGH, WASH_OVERLAP_MIN};

/// The `AKUM-NETRAL-WASH` rule (`is_wash` in Python): two or more of the top-3 buyers are also top-3 sellers while the
/// concentration is high, so it is the same houses on both sides.
pub fn is_wash(bpi3: Option<f64>, overlap3: Option<usize>) -> bool {
    matches!((bpi3, overlap3), (Some(b), Some(o)) if o >= WASH_OVERLAP_MIN && b >= BPI_HIGH)
}
