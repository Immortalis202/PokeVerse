# JSON-only move implementation audit

Authorized 17 November 2026. Review the current implementation against all 892 move JSON cards. The user performs PDF comparison manually; PDF verification is outside this audit and is not a completion prerequisite.

## Authority and scope

- Read the actual files under `../Pokerole-Data/v3.0/Moves/`, using each ledger entry's source path and SHA256 to preserve identities, including colliding IDs.
- Compare all combat metadata, structured effects, Effect prose and any mechanically relevant Description text against catalog generation, runtime execution and public commands/UI.
- JSON is the rule reference. Existing explicit user rulings and exclusions remain applicable, but identify each departure from JSON separately with its provenance. Do not silently treat legacy PDF-derived corrections as JSON fidelity.
- Do not read PDFs or use `printed_review`, page numbers or printed-source certification as evidence. Historical PDF records may remain intact as historical information.
- Existing exclusions remain: Max/Z/Dynamax, Sappy Seed, lethal wounds, automatic Will recovery and discretionary narrative GM decisions. Explain exclusions individually; do not expand them by inference.

## Required procedure

1. Record the audited commit and tracked worktree state. Run the existing source/inventory checks. Check every source identity and application-owned catalog difference.
2. Review cards in stable source-path order, grouping shared implementation paths for efficiency. Trace each card's complete JSON requirements through the actual runtime. Route success and test-name existence alone do not establish semantic coverage.
3. Use existing tests as behavioral evidence and run relevant tests. Check prerequisites, target scope, timing, duration, costs, type/category/damage calculations, attributes, chance effects, compound clauses, persistence, public-command access and copied-cast behavior where applicable.
4. Record one result per source card in `rules/move-json-audit.json`: source, source hash, name, result (`verified`, `gap`, `excluded`, or `unresolved`), implementation references, test evidence and precise findings with JSON field/value references. Every card must have a result. An unresolved judgment is an explicit audit result, never a verified card.
5. Produce `docs/JSON-MOVE-AUDIT-RESULTS.md` with reproducible totals, validation commands/results, all confirmed gaps, all unresolved judgments and JSON departures. Distinguish missing mechanics from missing evidence and intentional rulings. Include mechanically relevant Description text even though the existing ledger omits that field.
6. Keep the existing semantic ledger conservative. Do not bulk-mark pending units automated, infer closure from dispatcher counts or change the closure gate to pass. Whole-card certification requires evidence for all in-scope clauses. A completed audit can identify implementation gaps; it does not require implementing them.

## Execution boundaries

This task prepares and completes the audit, rather than implementing mechanics or changing supplied JSON. Preserve existing untracked scratch files. Do not package applications, run Clippy or perform native/network acceptance. Add focused tests only when necessary to establish a specific disputed behavior. Run existing inventory checks and relevant Rust/frontend checks; report environment failures separately from behavioral failures. Commit only audit-owned artifacts after validation, with no push unless requested.

## Acceptance

The audit is complete when all source cards have individually justified results, totals reproduce from the report, known catalog differences and existing completion-block caveats have been reconciled against JSON, and validation results and remaining uncertainties are explicit. PDF review remains entirely separate and cannot block this audit.
