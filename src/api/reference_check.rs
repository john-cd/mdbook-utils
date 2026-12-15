//! Offline comparison of unresolved reference occurrences.
//!
//! TODO Reviewed ??-??-2026.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::Context as _;
use anyhow::Result;
use anyhow::ensure;
use serde::Deserialize;
use serde::Serialize;

use crate::fs;
use crate::parser;

/// Version both the JSON layout and the book-relative source path convention.
const SCHEMA: &str = "mdbook-utils/references/v1";

/// All unresolved occurrences of one label in one chapter.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceFinding {
    /// Slash-separated path relative to the Markdown source directory.
    pub chapter: String,
    /// Reference label returned by the Markdown parser.
    pub label: String,
    /// One-based lines in document order, including repeated uses on one line.
    pub lines: Vec<usize>,
}

/// A complete offline scan. Failed scans never produce a baseline.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceBaseline {
    /// Schema and path normalization policy.
    schema: String,
    /// Source directory relative to the book, independent of the checkout path.
    source: String,
    /// Findings ordered by chapter and label.
    findings: Vec<ReferenceFinding>,
}

/// Changes between complete scans of the same book source root.
#[derive(Debug, Serialize)]
pub struct ReferenceChanges {
    /// First appearances and increases in occurrence count.
    pub new: Vec<ReferenceFinding>,
    /// Remaining labels whose counts did not increase.
    pub existing: Vec<ReferenceFinding>,
    /// Labels absent from the current scan, with their former locations.
    pub resolved: Vec<ReferenceFinding>,
}

/// Normalize path separators without merging distinct Unix filenames.
fn relative_path(root: &Path, path: &Path) -> Result<String> {
    let relative = path
        .strip_prefix(root)
        .context("Source is outside the book root")?;
    let parts = relative
        .iter()
        .map(|part| part.to_str().context("Non-UTF-8 chapter path"))
        .collect::<Result<Vec<_>>>()?;
    Ok(parts.join("/"))
}

impl ReferenceBaseline {
    /// Scan a configured source directory using the full report's book-wide definitions.
    ///
    /// # Errors
    ///
    /// Returns an error on an empty or unreadable source tree or invalid source location.
    pub fn scan(book: &Path, source: &Path) -> Result<Self> {
        let root = book.canonicalize().context("Cannot resolve book root")?;
        let source = source
            .canonicalize()
            .context("Cannot resolve source root")?;
        let policy = relative_path(&root, &source)?;
        let sources = fs::read_markdown_sources_in(&source)?;
        ensure!(sources.locate(0).is_some(), "No Markdown chapters found");
        let handler = parser::Handler::new();
        for _ in parser::get_parser_with_broken_links_handler(&sources.text, handler.clone()) {}
        let references = handler
            .broken_links
            .lock()
            .map_err(|_| anyhow::anyhow!("Reference scan interrupted"))?;
        let mut groups = BTreeMap::new();
        for reference in references.iter() {
            let (path, line) = sources
                .locate(reference.offset)
                .context("Unknown reference location")?;
            let key = (
                relative_path(&source, path)?,
                reference.reference.to_lowercase(),
            );
            groups.entry(key).or_insert_with(Vec::new).push(line);
        }
        drop(references);
        let findings = groups
            .into_iter()
            .map(|((chapter, label), lines)| ReferenceFinding {
                chapter,
                label,
                lines,
            })
            .collect();
        Ok(Self {
            schema: SCHEMA.to_owned(),
            source: policy,
            findings,
        })
    }

    /// Compare counts instead of line positions so edits above a label do not flag it.
    ///
    /// # Errors
    ///
    /// Rejects incompatible schemas, changed source roots and invalid baseline rows.
    pub fn compare(self, baseline: Self) -> Result<ReferenceChanges> {
        ensure!(
            self.schema == SCHEMA && baseline.schema == SCHEMA,
            "Incompatible reference schema"
        );
        ensure!(
            self.source == baseline.source,
            "Incompatible book source roots"
        );
        let mut previous = BTreeMap::new();
        for row in baseline.findings {
            ensure!(
                !row.chapter.is_empty()
                    && !row.label.is_empty()
                    && !row.lines.is_empty()
                    && row.lines.is_sorted()
                    && !row.lines.contains(&0),
                "Invalid baseline location"
            );
            let key = (row.chapter.clone(), row.label.clone());
            ensure!(
                previous.insert(key, row).is_none(),
                "Duplicate baseline key"
            );
        }
        let mut new = Vec::new();
        let mut existing = Vec::new();
        for row in self.findings {
            let old = previous.remove(&(row.chapter.clone(), row.label.clone()));
            if old.is_some_and(|prior| prior.lines.len() >= row.lines.len()) {
                existing.push(row);
            } else {
                new.push(row);
            }
        }
        Ok(ReferenceChanges {
            new,
            existing,
            resolved: previous.into_values().collect(),
        })
    }
}

impl ReferenceChanges {
    /// Render each group as an indented code block so labels remain literal Markdown.
    ///
    /// # Errors
    ///
    /// Propagates formatting failures from the report writer.
    pub fn markdown(&self) -> Result<String> {
        let mut text = String::new();
        for (name, rows) in [
            ("New or increased", &self.new),
            ("Existing", &self.existing),
            ("Resolved", &self.resolved),
        ] {
            writeln!(text, "## {name} ({})\n", rows.len())?;
            for row in rows {
                writeln!(
                    text,
                    "    {:?} {:?} ({} uses) lines {:?}",
                    row.chapter,
                    row.label,
                    row.lines.len(),
                    row.lines
                )?;
            }
            text.push('\n');
        }
        Ok(text)
    }
}
