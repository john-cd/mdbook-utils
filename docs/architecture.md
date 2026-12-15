<!-- TODO Reviewed ??-??-2026. -->

# Architecture

`mdbook-utils` is one crate with a library (`src/lib.rs`) and a thin CLI
(`src/main.rs`, `src/cli/`).

## Layers

- `cli/`: argument parsing (`clap`), configuration precedence (CLI, environment,
  `.env`, `book.toml`), and one `*_commands.rs` module per command group. It
  only calls the library.
- `api/`: the public library surface (`links`, `refdefs`, `markdown`,
  `categories`, `sitemap`, `debug`). Each function takes a source directory and
  a destination file.
- `lib.rs::helper`: the shared pipeline. It checks the source directory, reads
  all Markdown files, builds one `pulldown-cmark` parser, runs a writer closure
  into an in-memory buffer, and writes the destination atomically, so the
  destination is untouched on failure.
- `parser/`: parser construction and link extraction, including broken
  reference handling.
- `link/`: the `Link` model, builders, formatting, and URL classification rules.
- `write_from_parser/`, `generate/`: writers that turn parsed links into
  reference definitions, badges, indexes, and crate lists.
- `fs/`: directory checks, Markdown discovery, atomic writes.
- `sitemap/`, `dependencies/`: sitemap generation and `cargo tree` based
  dependency lookup.

## Data flow

source dir -> `fs` (read all `.md`) -> `parser` (events) -> writer
(`link`, `write_from_parser`, `generate`) -> buffer -> atomic write.

## Decisions

- Library functions perform file I/O themselves; moving to pure
  `String`/`Vec` returns is tracked in issue 259.
- Writing is atomic (temp file then rename) to avoid half-written outputs.
- No unsafe code (`unsafe_code = "deny"`).

## Examples and benchmarks

- `cargo run --example generate_indexes`
- `cargo run --example link_report`
- `cargo bench` (std-only timing in `benches/parse_links.rs`)

## Design for offline reference checks for pull requests

Implementation [#299](https://github.com/john-cd/mdbook-utils/issues/299) | [Requirements](requirements.md#offline-reference-checks-for-pull-requests)

`ReferenceBaseline::scan` in `src/api/reference_check.rs` shares the full report's book-wide parser.
`ReferenceBaseline::compare` returns `ReferenceChanges` for JSON serialization or Markdown rendering.
Resolve paths with the existing configuration precedence. Key a finding by normalized chapter
path and parser-normalized label. Retain all line locations and occurrence counts so an
additional use in the same chapter is visible.

Keep baseline creation explicit and separate from comparison. Version the schema and source-root
policy. Sort findings by key. Report regressions and incomplete scans separately and never infer
recovery from absent input after a read failure.

Render a short Markdown summary and machine-readable output from one comparison. Write only to
an explicit safe destination or standard output. External HTTP availability stays with
book_tooling.
