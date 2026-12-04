# Volicord repository work

Build and validate the root Cargo workspace. Preserve unrelated changes and keep
commits scoped to the requested work. Product runtime contracts govern the
software. Repository work follows a Volicord session protocol only when the
maintained trusted SessionStart and MCP integration is actually active.

## Contract owners

Read the relevant owner before changing a durable contract. Cross-subsystem
design changes also read architecture and domain-model.

| Scope | Owner |
| --- | --- |
| Product purpose, principles and accepted decisions | `docs/design/product-charter.md`, `docs/design/open-decisions.md` |
| Usability and acceptance | `docs/design/acceptance-scenarios.md` |
| Subsystem boundaries and dependencies | `docs/design/architecture.md` |
| Canonical identities, provenance and lifecycle | `docs/design/domain-model.md` |
| Repository snapshots, analyzers and capability | `docs/design/repository-intelligence.md` |
| Local, interactive and background-provider authority | `docs/design/privacy-and-provider-boundary.md` |
| Inquiry, Decision, Learning and Checkpoint interaction | `docs/design/inquiry-and-decision.md` |
| Reader navigation and presentation | `docs/design/reader-experience-design.md` |
| Recall, projections, document grounding and adoption | `docs/design/projections-and-documents.md` |
| Bundles, comparison and merge | `docs/design/portable-context.md` |
| Schema and format versions | `docs/design/versioning-policy.md` |
| Failures, recovery and retry | `docs/design/failure-and-recovery.md` |
| Validation contracts and evidence | `docs/design/validation-plan.md`, `validation/README.md` |
| Qualitative review | `docs/design/qualitative-review.md` |
| Cutover and final acceptance | `docs/design/cutover-plan.md` |

Keep subsystem dependencies aligned with these contracts. Preserve polyglot
capabilities. Keep Runtime Homes, local build evidence, raw captures and
generated outputs outside the tracked tree. Use `.local/` for disposable
repository-local evidence. Preserve original evidence and failed attempts
when recording later checks.

## Validation

Use the root workspace. Choose checks that exercise the changed product paths.

```sh
cargo metadata --locked --no-deps --format-version 1
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets --all-features
```

Use `scripts/validate focused <label> -- <command>` for retained focused
validation. `scripts/validate gate` owns the ordered Final and official V11
suite on the same exact clean candidate. Use `scripts/verify-validation-archive`
for the retained gate archive. Keep independent qualitative assessment and
actual user acceptance separate from technical checks. Obtain explicit current
authorization for source-bearing external tests. Report what ran, failures,
limits and outstanding checks.
