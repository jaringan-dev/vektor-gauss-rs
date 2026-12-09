//! Tag classification (`_classify` in Python). Each tag is forward-tested on its own; the rules are frozen.

mod classify;

pub use classify::classify;
