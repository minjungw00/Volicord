# Projections

`volicord-projections` owns Production read models for Candidate Inspection,
first-project-scoped bounded Recall, project understanding, and grounded
documents.

- `SessionRecallTrigger` is in-memory session state. Unrelated requests do not
  consume it; exactly the first Project-scoped request requests automatic
  Recall. It is never canonical.
- Candidate Inspection accepts only `CandidateReadBasis`, the immutable bounded
  snapshot exposed by Inquiry. It reports identity, kind, provenance, scope,
  observation, retention policy, disposition, promotion target, independent
  cleanup kind/basis/time, current opt-out, and explicit content
  omission/degradation. It has no Candidate lifecycle handle.
- Resume Brief reads canonical and Repository Intelligence snapshots and uses
  Inquiry's pure applicability/frontier evaluators. Each repeatable section is
  deterministically bounded with typed omission records and expandable
  identities. Source gaps return a separate proposal; Recall never promotes it.
- Project projection adds overview, Repository Map, Decision–Context–Code links,
  a Checkpoint timeline with independent work/verification/review/acceptance
  facts, canonical inspection, capability gaps, and Candidate Inspection
  aggregation. Deterministic section-bound omissions are represented once per
  affected scope with an exact omitted count; Analysis and Source degradation
  stays explicit and retains its concrete identity.
- `ProjectUnderstanding` is the bounded, human-oriented read model over that
  immutable projection. It directly separates current, completed, and
  remaining work; grounded next steps; active Decision rationale and code
  impact; material Questions; risks and limits; evidence/freshness; and a
  deterministic current-work architecture neighborhood seeded by Checkpoint
  changed paths and inspectable Goal/Decision/code links. Its actual Analysis
  Snapshot entities and one-hop relations are bounded before the separate
  generic Repository Map presentation bound; retained resolved relations keep
  both endpoints, while unresolved relations remain honest evidence without an
  invented target. Selection basis stays inspectable and generic Repository Map
  nodes never fill unused current-work capacity. Agent
  interpretations remain in a separate collection and never become canonical
  or repository facts.
- Document generation produces Project & Architecture Guide, Decision Report,
  Implementation Plan, and Handoff / Resume bodies. Structural Fact, Semantic
  Result, and explicit Agent Interpretation claims remain distinct and carry
  their Source, Decision, and Analysis Snapshot bases.
- Decision projections keep the chosen and agent-recommended alternative keys,
  their separate rationale ownership, and each displayed alternative's expected
  consequence through Recall, documents, and Viewer consumers.
- Arbitrary requested-language prose uses a fingerprinted `NarrativePlan` and
  an active-host `NarrativeRealization`. Realization must preserve the exact
  section/claim topology and protected code/path terms; grounding is copied
  from the plan and generator/agent/model provenance is required. Without a
  realizer, metadata reports `Unavailable` rather than treating the fixed
  English body as requested-language success. Structured Checkpoints become
  separate goal, work, verification, review, remaining-work, and next-step
  claims in closed evidence disclosures. Complete ordinary claims remain intact;
  oversized total output fails without a publication artifact. Narrative plans
  retain explicit bounded source-evidence excerpts and omission metadata.
- Markdown and self-contained HTML render from the same semantic body. Their
  ordinary reading path starts with current human meaning; versioned metadata,
  opaque identities, and direct per-claim basis remain in the machine-readable
  `GeneratedDocument.body` grounding sidecar and a closed HTML audit disclosure.
  Markdown also carries exact shared explanation provenance in closed disclosure. A resolved Question's
  former choice ambiguity remains historical audit basis rather than current
  uncertainty. The returned publication artifact may carry an explicitly
  requested destination, but this crate never writes it.

The crate has no dependency in the reverse direction from Context, Repository
Intelligence, or Inquiry, and it exposes no canonical write, CLI, MCP, viewer,
or external process responsibility. Its bounded Markdown/HTML renderer returns
artifacts but owns no filesystem publication authority.

Shared `work_answers` and `decision_answers` provide question-specific prose and
independently selected state/scope facts to ordinary Viewer, document, CLI and MCP
readers. `ExplanationSubject`, `ExplanationPlan`, `ExplanationRealization` and
`RetainedExplanation` share the current `volicord_explanation` version 10 format;
Operations owns explicit prepare/record/delete and managed privacy storage. Reads
have no generation or publication authority. See the Viewer README for generation
entry points, evidence budgets, lifecycle and fresh active-host proof instructions.

Ordinary Work facts retain independently selected verification, review and acceptance.
One optional `HistoricalAdversity` fact summarizes prior failure/rejection observations
and their exact per-dimension evidence keys, excluding each selected current observation.
It replaces repeated `AdverseObservation` timestamped logs for every shared consumer.
Full `WorkReading.states` remains unchanged and inspectable; counts do not assert
current blockers, distinct defects or recovery. Empty later verification does not
hide a still-selected failure. Coverage and Source insufficiency remain ordinary.

Contextual capability selection reuses one borrowed inventory subset for the
selected answer scope across language/capability reports. Repeated path seeds
are compared once; each Work observation, Source basis, coverage state and
chronology remains retained. Quotation excerpt boundaries and exact Unicode
omissions are computed in one text traversal without allocating an intermediate
prefix for complete text.

The internal canonical equality token still hashes every `Hash`/`Eq` field of
the complete read basis. Its 8 KiB fixed buffer avoids repeated growable-buffer
checks; buffering preserves the SHA-256 byte stream, including large writes and
UTF-8 text. The token remains current-build read/publication equality evidence,
not portable identity or authenticity.

Repository preparation uses separate source-first investigation guidance: discover
material responsibilities from actual repository evidence, inspect cross-boundary
mechanisms and distinct operations proportionate to complexity, then author an
integrative account with explicit omissions. Inventory and citation counts establish
neither topic coverage nor meaning. Existing cited narrative units express flows;
no format, ceiling or Source permission changes. See the focused breadth observations
under `validation/end-to-end/multi-repository/` for measured scope and limitations.
