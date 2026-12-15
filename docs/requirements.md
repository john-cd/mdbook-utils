<!-- TODO Reviewed ??-??-2026 -->

# Requirements

## Offline reference checks for pull requests

Proposal [#299](https://github.com/john-cd/mdbook-utils/issues/299) | [Proposed design](architecture.md#proposed-design-for-offline-reference-checks-for-pull-requests)

A maintainer should be able to check only newly unresolved Markdown reference labels in a book
with existing defects. Use the configured source directory and require no network access.
Preserve the existing full reports.

Group new, existing and resolved labels by chapter with locations and counts. Require explicit
baseline creation. Keep input and baseline unchanged on comparison. Distinguish new findings
from invalid configuration, incompatible reports and incomplete reads.

**Acceptance example.** Move an unresolved label down ten lines in a custom source root and
introduce a second label. Flag only the latter as new. Repair the first definition and report
recovery on a complete scan. Repeat with an unreadable chapter and withhold the recovery claim.

**Proposed pilot.** Try the check on a book with known unresolved labels. Measure whether a
maintainer can identify the new defect from the review summary alone, with no network calls or
false regressions from moving lines.
