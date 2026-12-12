//! One session's computed setup rows, kept in memory between requests.
//!
//! Every page that shows arms or setups needs the recorder's inputs for a session: 250 sessions of bars for about 945 stocks (240 thousand
//! rows) and the frozen D rules applied to them. Loading takes about 1.1 s in the Postgres client and computing about 0.5 s, and the answer
//! only changes when the nightly batch writes. So the result is kept, keyed by the session and a fingerprint of three row counts that are
//! cheap to read (bars, flow and buyer ladders of that session), and dropped after `TTL`. A change of any of the three counts, or ten
//! minutes, makes the next request load again. The cache lives on the server thread only and is off unless `main` turns it on, so tests and
//! the other binaries behave as before. At most `KEEP` session is held (the newest used; about 90 MB), which bounds memory.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use vg_core::Date;
use vg_db::Source;
use vg_record::compute::{compute_rows, Inputs, Row};
use vg_record::load::{err, load_inputs, one};

pub const TTL: Duration = Duration::from_secs(600);
pub const KEEP: usize = 1;

pub struct Loaded {
    pub inp: Inputs,
    pub rows: Vec<Row>,
}

struct Entry {
    session: Date,
    print: String,
    at: Instant,
    data: Rc<Loaded>,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static STORE: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Turns the cache on or off for the current thread (off drops what is held).
pub fn enable(on: bool) {
    ON.with(|c| c.set(on));
    if !on {
        STORE.with(|s| s.borrow_mut().clear());
    }
}

/// Number of sessions held (for tests and the trace).
pub fn held() -> usize {
    STORE.with(|s| s.borrow().len())
}

/// The entry for `session` when its fingerprint matches and it is younger than `TTL`; otherwise runs `load`, stores the result (newest
/// first, at most `KEEP`) and returns it. With the cache off, always loads and stores nothing.
pub fn get_or_load(
    session: Date,
    print: &str,
    now: Instant,
    load: impl FnOnce() -> Result<Loaded, String>,
) -> Result<Rc<Loaded>, String> {
    if !ON.with(Cell::get) {
        return load().map(Rc::new);
    }
    let hit = STORE.with(|s| {
        s.borrow()
            .iter()
            .find(|e| e.session == session && e.print == print && now.saturating_duration_since(e.at) < TTL)
            .map(|e| Rc::clone(&e.data))
    });
    if let Some(d) = hit {
        return Ok(d);
    }
    let data = Rc::new(load()?);
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|e| e.session != session);
        s.insert(
            0,
            Entry {
                session,
                print: print.to_string(),
                at: now,
                data: Rc::clone(&data),
            },
        );
        s.truncate(KEEP);
    });
    Ok(data)
}

/// Three counts that move when the nightly batch (or a correction to the session) writes: bars, flow and buyer-ladder tickers.
fn fingerprint(src: &mut dyn Source, session: Date) -> Result<String, String> {
    let d = format!("DATE '{:04}-{:02}-{:02}'", session.year, session.month, session.day);
    one(
        src,
        &format!(
            "SELECT (SELECT count(*) FROM price_bars WHERE session_date = {d})::text || '/' || \
(SELECT count(*) FROM signal_components WHERE session_date = {d} AND bpi3 IS NOT NULL)::text || '/' || \
(SELECT count(DISTINCT ticker) FROM broker_levels WHERE session_date = {d} AND side = 'B' AND rank <= 3)::text"
        ),
    )
}

/// The inputs and computed rows of `session`, from memory when the cache is on and still current.
pub fn loaded(src: &mut dyn Source, session: Date) -> Result<Rc<Loaded>, String> {
    let print = if ON.with(Cell::get) {
        fingerprint(src, session).map_err(err)?
    } else {
        String::new()
    };
    get_or_load(session, &print, Instant::now(), || {
        let (inp, _) = load_inputs(src, session)?;
        let rows = compute_rows(&inp);
        Ok(Loaded { inp, rows })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u8) -> Date {
        Date {
            year: 2026,
            month: 12,
            day: d,
        }
    }

    fn empty() -> Result<Loaded, String> {
        Ok(Loaded {
            inp: Inputs::default(),
            rows: Vec::new(),
        })
    }

    #[test]
    fn off_by_default_loads_every_time_and_stores_nothing() {
        enable(false);
        let mut n = 0;
        for _ in 0..3 {
            get_or_load(day(11), "a", Instant::now(), || {
                n += 1;
                empty()
            })
            .unwrap();
        }
        assert_eq!((n, held()), (3, 0));
    }

    #[test]
    fn hit_needs_the_same_session_fingerprint_and_age_under_the_ttl() {
        enable(true);
        let t0 = Instant::now();
        let n = Cell::new(0);
        let go = |s: Date, p: &str, at: Instant| {
            get_or_load(s, p, at, || {
                n.set(n.get() + 1);
                empty()
            })
            .unwrap()
        };
        let a = go(day(11), "834/834/344", t0);
        assert!(
            Rc::ptr_eq(&a, &go(day(11), "834/834/344", t0 + Duration::from_secs(5))),
            "same key: served from memory"
        );
        go(day(11), "834/834/345", t0 + Duration::from_secs(6));
        assert_eq!(n.get(), 2, "a changed count loads again");
        go(day(11), "834/834/345", t0 + Duration::from_secs(6) + TTL);
        assert_eq!(n.get(), 3, "exactly the TTL old is expired");
        go(day(10), "830/830/340", t0 + Duration::from_secs(7) + TTL);
        assert_eq!(n.get(), 4, "another session is its own entry");
        enable(false);
    }

    #[test]
    fn holds_at_most_keep_sessions_newest_used_first_and_a_failed_load_stores_nothing() {
        enable(true);
        let t = Instant::now();
        for d in [8u8, 9, 10] {
            get_or_load(day(d), "p", t, empty).unwrap();
        }
        assert_eq!(held(), KEEP);
        let kept = STORE.with(|s| s.borrow().iter().map(|e| e.session.day).collect::<Vec<_>>());
        assert_eq!(
            kept,
            vec![10, 9, 8][..KEEP].to_vec(),
            "newest first, the oldest entries dropped"
        );
        assert!(get_or_load(day(11), "p", t, || Err("db down".into())).is_err());
        assert_eq!(held(), KEEP, "an error is not cached and evicts nothing");
        enable(false);
        assert_eq!(held(), 0, "turning it off drops what was held");
    }
}
