//! The frozen v2 parameters (freeze/v2.0.0.sha256, recorded in V2-FREEZE-1.md of the repo `idx`) must not change. If this test fails,
//! a frozen source file was edited: that is a NEW VERSION with the test clock restarted from zero, not a fix. Do not update the manifest
//! to make it pass; ask the owner.

#[test]
fn frozen_sources_are_unchanged() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new("sha256sum")
        .args(["-c", "freeze/v2.0.0.sha256"])
        .current_dir(root)
        .output()
        .expect("sha256sum");
    assert!(
        out.status.success(),
        "frozen parameters changed:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
