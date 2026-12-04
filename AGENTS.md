# Volicord repository work

Follow the Volicord session protocol only when the trusted SessionStart hook and
MCP integration are both active.

Read the relevant contract from the [owner index](docs/design/architecture-inputs.md)
before changing it. For changes across subsystem boundaries, also read
`architecture.md` and `domain-model.md`.

## Commits

Create an atomic Conventional Commit for each independently reviewable and
revertible responsibility you complete. Use the exact subject form
`type: description`. Commit the implementation and its supporting tests and
documentation together. Stage only changes that belong to that responsibility.

## Validation

Follow `validation/README.md`. Use `scripts/validate focused <label> -- <command>`
to retain focused results and `scripts/validate gate` for Final and official V11
on the same exact clean candidate. Obtain explicit current authorization before
running source-bearing external tests. Keep technical results, independent
qualitative assessment, and user acceptance separate.

Keep Runtime Homes, raw captures, and generated outputs out of Git. Use `.local/`
for disposable local evidence. Preserve original evidence and failed attempts.
