//! The evaluation command: its refusals and its withholding, end to end on a tiny synthetic export (no real data).

use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_vg-record"))
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vg-record-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The unforwarded 2026-12-09 and 8 sessions from the first forward one, one liquid ticker with a recorded B signal on 12-09 (ignored) and on
/// 12-10 (counted); prices are flat so every outcome is defined.
fn export() -> String {
    let mut s = String::from("#cal\n");
    for d in 9..=17 {
        s.push_str(&format!("2026-12-{d:02}\n"));
    }
    s.push_str("#price\n");
    for d in 9..=17 {
        // date, ticker, close, prev, high, low, volume, value, tier
        s.push_str(&format!(
            "2026-12-{d:02}\tABCD\t1000\t1000\t1010\t990\t1000000\t1000000000\t0\n"
        ));
    }
    s.push_str("#snap\n");
    for d in ["09", "10"] {
        s.push_str(&format!(
            "2026-12-{d}\tABCD\tt\tACCUMULATING\tt\tt\tt\t990\t1000\t995\t950\n"
        ));
    }
    s.push_str("#end\n");
    s
}

fn run_in(dir: &PathBuf, args: &[&str]) -> Output {
    bin().current_dir(dir).args(args).output().unwrap()
}

#[test]
fn forward_eval_refuses_without_the_approved_registry() {
    let dir = tmp("noreg");
    std::fs::write(dir.join("x.tsv"), export()).unwrap();
    let out = run_in(&dir, &["eval", "--tsv", "x.tsv"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("REFUSED"));
}

#[test]
fn a_draft_registry_without_the_approval_line_still_refuses() {
    let dir = tmp("draft");
    std::fs::create_dir_all(dir.join("docs/registry")).unwrap();
    std::fs::write(
        dir.join("docs/registry/FORWARD-QUESTIONS-1.md"),
        "# draft\nDisetujui pemilik: belum\n",
    )
    .unwrap();
    std::fs::write(dir.join("x.tsv"), export()).unwrap();
    assert!(!run_in(&dir, &["eval", "--tsv", "x.tsv"]).status.success());
}

#[test]
fn below_the_minimum_only_counts_are_shown() {
    let dir = tmp("approved");
    std::fs::create_dir_all(dir.join("docs/registry")).unwrap();
    std::fs::write(
        dir.join("docs/registry/FORWARD-QUESTIONS-1.md"),
        "# registry\nDisetujui pemilik: 2026-12-10\n",
    )
    .unwrap();
    std::fs::write(dir.join("x.tsv"), export()).unwrap();
    let out = run_in(&dir, &["eval", "--tsv", "x.tsv"]);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("WITHHELD"), "{text}");
    assert!(text.contains("B PRIME | 1 | 1"), "{text}");
    assert!(
        !text.contains("Mean r5"),
        "returns must not be printed below the minimum: {text}"
    );
    assert!(
        !text.contains('%'),
        "no percentage may appear below the minimum: {text}"
    );
}

#[test]
fn explore_mode_refuses_the_sealed_period_before_reading_anything() {
    let dir = tmp("sealed");
    for to in ["2025-01-01", "2026-12-02"] {
        let out = bin()
            .current_dir(&dir)
            .args([
                "eval",
                "--explore",
                "--tsv",
                "/nonexistent/never-read.tsv",
                "--from",
                "2024-01-02",
                "--to",
                to,
            ])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("sealed"), "{err}"); // refused on the range, not on the missing file
    }
}
