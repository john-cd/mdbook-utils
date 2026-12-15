//! Offline regression checks for the reference comparison CLI.
//!
//! TODO Reviewed ??-??-2026.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::process::Output;

use anyhow::Result;
use serde_json::Value;
use serde_json::json;
use tempfile::tempdir;

/// Exercise configuration discovery without inheriting overrides from the developer.
fn links(book: &Path, args: &[&str], code: i32) -> Result<Output> {
    let output = Command::new(env!("CARGO_BIN_EXE_mdbook-utils"))
        .current_dir(book)
        .env_remove("MDBOOK_UTILS_BOOK_ROOT_DIR_PATH")
        .env_remove("MDBOOK_UTILS_MARKDOWN_DIR_PATH")
        .env_remove("BOOK_ROOT_DIR_PATH")
        .env_remove("MARKDOWN_DIR_PATH")
        .env("RUST_LOG", "debug")
        .arg("links")
        .args(args)
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output)
}

/// Capture repeated uses, move them, add another label and repair the old one.
#[test]
fn compares_locations_without_treating_line_movement_as_a_regression() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    let chapter = root.join("manual/nested/intro.md");
    fs::create_dir_all(root.join("manual/nested"))?;
    fs::write(root.join("book.toml"), "[book]\nsrc = 'manual'\n")?;
    let text = "[one][Known] and [two][known]\n\n`[ignored][code]`\n";
    fs::write(&chapter, text)?;
    let snapshot = links(root, &["reference-baseline"], 0)?.stdout;
    assert_eq!(snapshot, links(root, &["reference-baseline"], 0)?.stdout);
    let baseline = root.join("before.json");
    fs::write(&baseline, &snapshot)?;
    let check = ["check-references", "--baseline", "before.json"];
    fs::write(&chapter, format!("\n\n{text}"))?;
    let moved: Value = serde_json::from_slice(&links(root, &check, 0)?.stdout)?;
    assert_eq!(
        moved["existing"],
        json!([{"chapter":"nested/intro.md","label":"known","lines":[3,3]}])
    );
    fs::write(&chapter, format!("{text}\n[next][new]\n"))?;
    let changed = links(root, &check, 3)?.stdout;
    assert_eq!(changed, links(root, &check, 3)?.stdout);
    let report: Value = serde_json::from_slice(&changed)?;
    assert_eq!(report["new"][0]["label"], "new");
    let summary = links(
        root,
        &[
            "check-references",
            "--baseline",
            "before.json",
            "--markdown",
        ],
        3,
    )?;
    let summary = String::from_utf8(summary.stdout)?;
    assert!(
        summary.contains("nested/intro.md")
            && summary.contains("new")
            && summary.contains("lines [5]")
    );
    fs::write(&chapter, format!("{text}\n[extra][known]\n"))?;
    let increased: Value = serde_json::from_slice(&links(root, &check, 3)?.stdout)?;
    assert_eq!(increased["new"][0]["lines"], json!([1, 1, 5]));
    let repaired = format!("{text}\n[known]: ../guide.md\n");
    fs::write(&chapter, &repaired)?;
    let resolved: Value = serde_json::from_slice(&links(root, &check, 0)?.stdout)?;
    assert_eq!(resolved["resolved"][0]["label"], "known");
    assert_eq!(fs::read_to_string(chapter)?, repaired);
    assert_eq!(fs::read(baseline)?, snapshot);
    Ok(())
}

/// Incomplete input and incompatible baselines produce no comparison at all.
#[test]
fn errors_never_claim_recovery() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("src"))?;
    let chapter = root.join("src/page.md");
    fs::write(&chapter, "[missing][link]\n")?;
    let baseline = root.join("before.json");
    let snapshot = links(root, &["reference-baseline"], 0)?.stdout;
    fs::write(&baseline, &snapshot)?;
    let check = ["check-references", "--baseline", "before.json"];
    fs::write(&chapter, [0xff])?;
    assert!(links(root, &check, 1)?.stdout.is_empty());
    fs::remove_file(&chapter)?;
    assert!(links(root, &check, 1)?.stdout.is_empty());
    fs::write(&chapter, "Repaired")?;
    let mut invalid: Value = serde_json::from_slice(&snapshot)?;
    for (key, value) in [("source", "different"), ("schema", "future")] {
        invalid[key] = json!(value);
        fs::write(&baseline, serde_json::to_vec(&invalid)?)?;
        assert!(links(root, &check, 1)?.stdout.is_empty());
        invalid = serde_json::from_slice(&snapshot)?;
    }
    invalid["findings"][0]["lines"] = json!([0]);
    fs::write(&baseline, serde_json::to_vec(&invalid)?)?;
    assert!(links(root, &check, 1)?.stdout.is_empty());
    fs::write(&baseline, &snapshot)?;
    fs::write(root.join("book.toml"), "[book")?;
    assert!(links(root, &check, 1)?.stdout.is_empty());
    assert_eq!(fs::read(baseline)?, snapshot);
    Ok(())
}
