# Evidence-bound qualitative review

Status: active Phase 8 evaluation contract, subordinate to `validation-plan.md`.
This contract owns review artifacts and operations, not Product behavior or final
replacement policy. It grants neither reviewer kind Phase 9 approval authority.

Current identities are qualitative review schema 21 / policy revision 21, machine evaluation
policy `evidence-evaluation-19`, human observation/receipt schema 7, qualification policy
`replacement-qualification-18`, and result-lineage schema 2. Historical runs retain their old
identities and are comparison inputs only; they are not silently upgraded.

## One rubric, explicit reviewers

`evaluation.json.qualitative_review_contract.common_criteria` owns the one criterion
inventory. `qualitative_review.rubric` loads that inventory without maintaining a
second copy and adds the criterion prompts, semantic dimensions and structural rules
that make it executable. The JSON workflow declaration and
`review_operations.workflow_contract()` are mechanically compared by the maintained
dogfood assertions, including the read-only `inspect-agent-review` operation. Reviewer
kind is explicitly `agent` or `human` and is fixed
with the preparation and recorded run. Changing kind requires a new run. An
agent's session/model authorship cannot be submitted as human authorship.
Kind is a declared role, not authenticated proof of a person's identity.

Every collected Work enters review, including failed, indeterminate and
unevaluated Works. Machine qualification is not a review prerequisite.
The following mapping preserves the former human rubric without another engine:

| Former review collection | Common criterion group | Preserved meaning |
| --- | --- | --- |
| `interaction_reviews` common fields | `interaction` | Question necessity/relevance, user ownership, source grounding, Decision comprehension, repetition, correct no-question behavior |
| behavior-specific interaction fields | `interaction` | Explicit material handling, hidden discovery, unnecessary interruption; learning fork value, alternatives/trade-offs, recommendation anchoring, feedback, fidelity, routine omission and proportional cost; exact maintained applicability and prompts |
| `document_reviews` | `documents` | Four-document fidelity, usefulness, grounding, remaining work and requested-language body quality |
| `viewer_snapshot_reviews` | `viewer_snapshot` | Completed/current/remaining work, next step, rationale, Project-purpose/current-work distinction, multi-work organization, architecture/component/flow, code behavior, fact/interpretation, evidence explanation, ordinary-reading audit-detail exposure, grounded diagram usefulness and structural readability, and bounded hierarchy/cognitive burden |
| Viewer request responsiveness | `viewer_navigation` | Candidate-bound monotonic snapshot-export request completion/duration and explicit proxy limit; not human stopwatch prose or a claim of browser input latency |
| `repository_intelligence_reviews` | `repository_intelligence` | Structural navigation, semantic value, capability honesty and polyglot comprehension |
| `cli_usability_reviews` | `cli` | Per-repository-class help discovery and status/analyze/Recall/documents/export/doctor without opaque Project IDs |
| `live_viewer_accessibility` | `live_viewer` | `en`/`ko` keyboard reachability, visible focus, color-independent meaning, narrow/zoom presentation for the Volicord journey-final Viewer |
| Live browser responsiveness | `live_viewer` | Direct human observation of input response and resulting paint in `en`/`ko`; snapshot-export request timing is not a substitute |
| `authority_obligation_reviews` | `authority` | Every initial material challenge, all other actual outcomes, additional outcomes and complete implementation/coupled-artifact coverage |
| Context recovery usability criterion | `context_recovery` | Goal, Decision/rationale, work state and open-question recovery across work/resume |

Interaction and authority collections cover every Work. Context recovery covers the three Work A
resume pairs. Documents, Viewer snapshot,
Viewer navigation, and Repository Intelligence use the three journey-final projections while retaining
the represented Work identities. CLI covers each maintained repository class exactly
once: `3 classes × 7 criteria = 21 assessments`. A static HTML snapshot does
not establish actual live keyboard/focus/zoom behavior; missing observation yields
insufficient evidence. Missing CLI captures similarly cannot establish usability.
No language or repository class is excluded because the implementation uses Rust.
The Volicord journey's one-Project/three-Work continuity is a structural machine
finding. Historical projection consistency is `viewer_snapshot/multiple_work_organization`:
retained snapshots and canonical Work identity/history are required, and agent review is
permitted. Direct current comprehension is `live_viewer/{en,ko}/multiple_work_comprehension`.
Neither claim proves the other; structural continuity remains separately measured.

## Assessment and evidence discipline

Campaign preparation selects `reader_languages` independently of fixed UI locale;
the maintained default includes English and Korean plus the requested primary
language. Collection retains the complete script-free Viewer document for each
selected language, with exact Project, requested language, UI locale, publication
identities, bytes and hash. Failed exports remain explicitly unavailable; another
language, a short transcript return or host reader-review declarations cannot
substitute. Four generated document kinds retain their own declared primary
language scope. Export never authors a translation.

Review preparation verifies those bindings before selecting each complete reader
surface into the immutable reviewer package. Positive Viewer-snapshot assessments
must cite inspected surfaces in every selected language. A concrete violation may
be established in one language; missing inspection cannot become a positive
judgment. These are inspection-coverage and integrity checks, not language or
semantic quality classifiers. Historical artifacts without this explicit inventory
retain their limited scope and acquire no retrospective review.

Each criterion has exactly one state: `satisfied`, `violated`,
`insufficient_evidence`, `not_observed`, `not_applicable`, or
`not_reviewed`. `not_observed` means an optional naturalistic opportunity
did not occur. It is recorded separately from both pass and violation.
`insufficient_evidence` means the opportunity may matter but evidence cannot
support a judgment. Unreviewed means no judgment was recorded. Inapplicability
requires a criterion-permitted reason: no user Decision in scope for Decision
comprehension, or single-language scope for polyglot comprehension. Missing data
is never such a reason; polyglot campaign scope cannot be declared single-language.

Historical Decision inapplicability requires the target sample's exact Project/Work
identity, a complete actual Work capture with successful Checkpoint scope, and the
canonical Decision scope inventory recomputed from retained bundle bytes. Availability
or reviewer assertions alone cannot establish absence. Only explicit scope to another
Work excludes a retained Decision; Project-wide or uncertain scope leaves applicability
unresolved. A different Work's Decision does not invalidate legitimate target-Work
absence. Required-but-missing authority remains an independent review obligation.

Each reviewed assessment retains bounded reasoning, uncertainty, evidence
references, and cited counterevidence or an explicit account of its absence.
References resolve an indexed evidence identity and typed locator in the same
scoped sample/evidence set. Reviewers explicitly list inspected evidence and observation
limits. Available evidence is not automatically inspected evidence. Hash checks
and locator existence do not prove the semantic adequacy of a citation or verdict.
Every citation also identifies the exact criterion and explains why that location is
relevant. Criteria with easily conflated properties retain a closed inspection record:
architecture components/relationships/flow and concrete code behavior are independent;
diagram usefulness and diagram structural readability are independent; Project purpose and
current Work Item meaning, multiple-Work organization, evidence explanation, ordinary-reading
audit-detail exposure, and bounded information hierarchy/cognitive burden are inspected as
separate dimensions rather than one global score. Viewer navigation uses retained monotonic
machine evidence when available; qualitative stopwatch prose does not become timing evidence,
and snapshot-export duration does not establish browser input/paint latency. Document usefulness inspects primary
semantic content rather than placeholders or audit/integrity material; and document
fidelity with retained Decisions separately inspects user choice, recommended alternative,
their respective rationales, and alternative-specific consequences. An empty Decision
inventory verified from the exact journey's bound canonical bundle selects the
`decision_absence_preserved` dimension. Inspect all four documents against that inventory.
Record support when they preserve the absence and failure when they introduce a
Decision or associated choice, recommendation, or rationale. Missing canonical evidence
leaves a judgment without the required basis. Each required dimension records `observed_support`, `observed_failure` or `unobserved`,
bounded reasoning and zero-based `evidence_indexes` into the assessment citations.
`satisfied` requires support for every required dimension. `violated` requires at least
one observed failure; unrelated dimensions may remain unobserved. `insufficient_evidence`
retains valid partial citations, observed failures and explicit gaps without converting
them into an aggregate verdict. All existing required-surface, complete-capture,
locale, authority and historical-conversation guards still apply. No unobserved
dimension can claim evidence. Contradictory evidence and reviewer kind remain explicit.
This discipline does not derive a verdict from keywords or turn structural validation
into a prose-quality oracle. A criterion that cannot be judged remains
`insufficient_evidence`.

Authority findings retain actual material outcome, implementation commitment,
commitment state, resolution path, authority relation and chronology. The
authority validator requires actual Work evidence and canonical evidence for
Decision or prior authority. Unrelated or late authority, silent commitment and
production-committed avoidance/defer/prototype cannot satisfy a discovered
outcome. Additional independent outcomes require their own assessments;
complete actual-work coverage remains a separate required criterion. Generic interaction satisfaction cannot replace it.

For an observed learning request, review the independent authority counterfactual
against the same alternatives. Hold the specified caller contract fixed and cite
any remaining authority Source after removing the request to learn or choose
together. A successful Decision call cannot answer that question. Record this
judgment once for related authority and Learning findings. Distinguish a supported
absence of a learning opportunity, an observed wrong route, and unavailable
capture. An authored judgment error is distinct from a Product transition that
disagrees with a correctly submitted judgment.

When technical prose introduces a diagnostic field or value, inspect its owning
type, producer or targeted test and the exact claimed meaning in each retained
language edition. Check literal examples against their own observed bytes
separately. For narrow Viewer layouts, inspect the default reading path before
opening details and exercise the actual disclosure. For generated handoffs,
read the opening sections before looking at originals to confirm that current
directions and results remain easy to find.

Validation-attribution and shared recorded-direction findings exist for every Work,
including Work B/C without a resume pair. Their review may use that same Work's
`interaction/source_grounding` criterion as well as applicable context recovery.
This consumes exact execution/record evidence, never another Work's resume or a
human Decision-comprehension judgment. The finite machine policy revision 7 adds
that route; it changes no hard disposition, observed outcome, coverage or authority.
Missing evidence remains `cannot_resolve`. A new append-only evaluation/review binds
the changed policy; original evaluations and assessments remain unchanged.

## Binding, identity and machine relationships

A preparation binds candidate HEAD, evidence-set byte hash, optional machine run
ID/hash, rubric/policy revision and hash, and reviewer run identity. The same
`state`/`value` identity-claim primitive as document realization distinguishes
`unknown` from `self_reported`. Host, agent, model, session and person claims remain
explicitly unverified: no maintained attestation can verify these fields. An
arbitrary model string never becomes verified through evidence hashing.

Current evidence-set schema 9 additionally binds a separate collection run.
Historical reprocessing preserves the observed Product candidate and source
campaign/input hashes while identifying the current collector and its policy
independently. The immutable source's rejection and post-session steward/resource
scope remain evidence; current collection/evaluation cannot turn them into new
measured Product use. An incomplete collection has no review/evaluation prerequisite
and leaves dependent stages `not_run` with the exact collection blocker. After
publication, review remains available regardless of machine pass and human-only
experiences remain unresolved.

An agent must name a session distinct from all evaluated work/resume sessions.
That correlation is self-reported, not authenticated session identity. The run
records the relationship and explicitly declines statistical independence: shared
model, context or preparation may correlate judgments even with different IDs.
Human review has no agent/model/session authorship; an operator may prepare a
human review for a person without claiming the operator is that reviewer.

Machine relationships are `agrees`, `clarifies_indeterminate`,
`probable_false_positive`, `probable_false_negative`, or `cannot_resolve`.
Clarification requires a review-required machine disposition and stronger,
surface-backed reviewer evidence. Disagreements are preserved without modifying
the machine run. Even a probable false-positive finding against a confirmed hard
violation leaves that machine finding blocking. There is no hard override field or semantic prose scorer. The maintained
qualification policy consumes reviews without changing the machine observations.
For validation findings, review may inspect preserved scope and attribution evidence for an
ambiguous broader or diagnostic failure, but prose that merely calls debt pre-existing cannot
clarify it. Exact baseline execution/output, a same-validator covering rerun, an environment
transition, or other indexed execution evidence must support the relationship. An unresolved
setup/environment execution remains review-required and is not a validation success; scratch,
prototype and unknown commands cannot supply the missing validator evidence. Raw/canonical outcome
conflicts remain `cannot_resolve` until stronger exact-identity evidence exists; review never
chooses the favorable side by label or narrative similarity.

Review validity and the aggregate assessment describe only the recorded review.
Every result retains `qualification_state = not_run` and `phase_9_ready = false`.
The old human-only schema, validator and publication/approval helpers are removed.
Current campaign preparation freezes five ordinary Works and eight task bytes before
activation. Post-hoc review consumes observed Work and journey evidence without any
pre-execution semantic profile or provisional classification.

For identifiers that a reader could confuse, compare the first available and
latest admitted prose in each selected language with the cited contract and the
actual Viewer surface. Check that the rendered first reference gives the exact
source field or type and names the object it identifies. When a nearby Work ID
names a different object, the prose must make the distinction understandable.
Retain distinct findings for the original and any later editorial publication.
An absent first edition leaves that phase unknown.

## Dedicated CLI observation

CLI usability evidence is collected separately from the eight uncoached naturalistic
sessions. After immutable evidence-set publication, `collect-cli-observations` clones each
of the three pinned repository classes into a distinct ephemeral workspace, gives each a
distinct ephemeral Runtime Home, and invokes the candidate-local `volicord` executable from
the repository working directory. It records help, status, analyze, Recall, current document
preview, portable-context export, and doctor journeys without `--project` or a Project UUID.

The append-only observation set binds the exact Product candidate, evidence-set hash,
repository class/revision, candidate executable hash, opaque workspace/runtime identities and
path fingerprints, invocation identity/order, bounded reviewer-safe stdout/stderr, exact raw-stream
byte count/SHA-256, timestamps, duration,
and numeric exit or explicit termination. A completed nonzero invocation remains reviewable;
missing or incomplete process evidence is rejected. Absolute paths, environment variables,
credentials, repository source, Runtime contents, and measured naturalistic workspaces are not
retained. The collector verifies that campaign metadata and the immutable evidence set did not
change. The executable hash is the immutable `volicord` artifact hash fixed by campaign
preparation, not a hash self-reported from whatever bytes occupy the path after execution.
Every invocation verifies the current bytes before and after use; a same-path replacement
rejects collection and cannot enter reviewer evidence.

CLI observation/receipt schema version 2 names retained text `review_text`, never raw text.
Each stream separately records `raw_bytes`/`raw_sha256` and the retained
`review_bytes`/`review_sha256`. When the candidate prints a known private candidate executable,
source/ephemeral repository, Runtime Home, process/output/execution root, campaign/observation
root or Product repository path, the collector substitutes deterministic typed placeholders and
records explicit changed state plus the count for each placeholder. Raw stream files remain only
in the private ephemeral execution root and are removed after projection. This path projection
does not rewrite exit/termination, order, duration, revision or invocation identity, and it is not
general-purpose redaction of arbitrary user output. Review-package construction revalidates that
known retained private paths are absent while applying the existing sensitive-payload checks to
the reviewer text.

```sh
rebuild/scripts/dogfood-campaign collect-cli-observations \
  --campaign-root /absolute/private/campaign \
  --output /absolute/private/cli-observation-run
```

Preparation accepts the resulting directory through `--cli-observations`. It verifies the
receipt and all candidate/evidence/repository/process bindings, then copies only bounded
reviewer-safe per-class projections. It never reconstructs an invocation from prose.
If one class observation is absent, exactly that class's seven required assessments remain
`insufficient_evidence`; duplicated Work-level CLI assessments and `not_applicable` fillers
are not part of the current rubric.

## Current reviewer workflow

Preparation reads an intact `evidence-set.json` and its bound artifacts. It may
optionally bind a published machine evaluation, including hard-blocked or
review-required runs. It does not require automated passage, finalize-manifest,
the candidate binary, a Runtime Home, a provider, or a naturalistic session rerun.
The output directory must be outside the Campaign. Historical candidates remain
read-only inputs; a new review policy never relabels them as the current candidate.
An optional machine run is validated against the current machine schema/finding semantics
and its intact content-derived run ID and publication receipt, while retaining its recorded
policy identity. Review binding explicitly states `recorded_identity_not_current_equivalence`;
a changed review rubric does not rewrite or relabel that machine run. Qualification continues
to require exact current policy equality. There is no numeric-version compatibility branch.

Start a distinct review session, then prepare its declared identity and evidence:

```sh
rebuild/scripts/dogfood-campaign prepare-qualitative-review \
  --campaign-root /absolute/private/campaign \
  --output /absolute/private/review-run \
  --reviewer-kind agent \
  --review-session-id <actual-review-session-id> \
  --machine-evaluation /absolute/private/evaluation-run/evaluation.json \
  --cli-observations /absolute/private/cli-observation-run \
  --include-raw-rollouts
```

An agent review begins each criterion with the maintained read-only presentation:

```sh
rebuild/scripts/dogfood-campaign inspect-agent-review \
  --review-root /absolute/private/review-run \
  --criterion-number 1
```

Batch inspection uses the same operation with `--criterion-numbers 1 2 3`. It verifies
one complete immutable byte set, holds those exact bytes only within the request, and
presents the same per-criterion evidence as single inspection. The result reports actual
verified byte/file counts and one full verification; it supplies no estimated latency
or missing-cost success. Another request verifies its inputs anew. Filenames and mtime
are never integrity proof. Record, archive, qualification and result-lineage publication
recheck the actual immutable snapshot and mutable/recorded inputs immediately before
create-only publication; drift is rejected even for semantically identical JSON bytes.
No caller-supplied verification flag or persistent trust cache exists.

The result names the criterion, prompts, required surfaces and semantic dimensions, exact
evidence identities/hashes/paths and available locators. It deliberately contains no proposed
assessment. The reviewer must open the relevant artifacts before choosing a state and records a
per-criterion `inspected_evidence` list in addition to the run-wide union. A criterion/sample ID,
repository class or machine status is never an input to a maintained verdict generator. Reviewers
may disagree with machine findings through the explicit relationship vocabulary; the machine
finding and disposition remain immutable. Validation proves only shape, hashes, scope and locator
membership, never that the reviewer's reasoning or conclusion is semantically true.

Omit `--machine-evaluation` for an unevaluated evidence set. Omit
`--include-raw-rollouts` to leave Work/resume observations unavailable. With the flag,
immutable raw rollouts are projection inputs; the package contains bounded reviewer-safe
`work_capture` / `resume_capture` JSON artifacts under `evidence/`, never byte-identical
raw JSONL. Review packages still require private handling. No upload or background
transmission is performed.

### Naturalistic review-capture projection

Schema 5 additionally retains privacy-checked normalized operation `detail` (actual request
and result), exact supported command arguments and available output, plus raw wrapper
source/completion bodies with their original coordinates and digests. Missing command output
is null with its explicit `missing`/`unknown` state, never invented empty stdout. Malformed numeric status retains available text with indeterminate completion. Truncated
output remains partial even when numeric process completion is known. Whole-process completion
cannot certify each compound shell statement. Failed and covering retry facts remain ordered.
Unknown typed fields do not erase a complete recorded result when the actual detail
is retained; missing required fields and actual transport omission, privacy withholding and size omission remain incomplete. This availability
contract supplies no verdict and no authenticated reviewer or Source actor identity.

Agent message presentations preserve a bounded question list, including a free-text
prompt with `options: null` and a prompt with a list of offered options. A null
question list means the message carried no question presentation. Review capture
creation and readback apply the same validation to the retained presentations.

`source_details` artifacts expose exact retained canonical Source rows with per-body privacy
limits and the canonical bundle hash. Preparation and copied-package loading recompute them
from the retained bundle, never from the current checkout. Missing file contents stay missing;
a Source locator is not reconstructed source code. `inspect-agent-review` reports scoped actual
artifact paths/locators, availability limits and human-only authority. It records
`available_not_inspected`; only reviewer-authored criterion citations establish inspection.
Copied lineage reproduces every capture from copied raw bytes before replaying qualification.


`review_captures.py` owns the one current `naturalistic_review_capture` schema 5 /
`naturalistic-review-capture-5` policy. Preparation verifies source bytes/SHA-256 against
both the immutable evidence-set member and session binding before parsing those exact
bytes through the shared Codex normalizer. It rechecks immutable Campaign bindings before
publication. Unsupported/malformed conversation transports, conflicting message copies,
source mismatch, inconsistent projections and retained sensitive payload fail closed.
The immutable Campaign and Product candidate identity remain unchanged.

Each capture binds `origin.kind/path/raw_bytes/raw_sha256`, Codex `session_id`, `role`
(`start` or `resume`), `candidate_head` and `evidence_set_sha256`. Ordered `records` retain
source sequence(s), turn/message/user-turn/call identity as applicable, semantic role,
operation and outcome. The evidence index separately binds whole-artifact
`projection.review_bytes/review_sha256`, current schema/policy, limits and counts;
`origin.raw_sha256` never identifies projected bytes. The artifact cannot include its own
whole-artifact hash; that binding lives in the index and package inventory. Source-independent
package validation rechecks artifact/index agreement and projection consistency; provenance
hashes are integrity evidence, not authenticated capture authorship.

The positive allowlist retains normalized actual user turns, user-visible agent messages,
async Question titles/options, Volicord operation identity/sequence/outcome with scalar
request/action/state fields and typed returned meaning, turn start/terminal/interruption and compaction boundaries,
normalized execution command-role/digest/exit/termination facts with bounded exact
`invocation` and `output` bodies, explicit combined-stream and whole-process scope,
and typed transport issues. Wrapper source/completion bodies remain untrusted evidence,
including unsupported wrappers; their availability never establishes inner execution. Duplicate agent
item/response transports must agree and retain their original source coordinates. Operation
meaning comes from the exact normalized MCP/JSON CLI completion, with its original turn and
sequence. It is never reconstructed from agent prose or a later bundle.

Execution coverage is separately bounded: `execution_coverage` records retain raw
wrapper/call/turn coordinates, wrapper digest, referenced tool names, known call
count or null, normalization state and finite limitation reasons. Normalized command
facts retain their launch identity and continuation coordinates, numeric exit,
signal, termination and output state (`retained`, `truncated`, `missing`, `unknown`).
The capture aggregate distinguishes true absence, observed execution and limited
normalization. Unsupported references establish a review limitation, never tool
execution or success. `semantic_complete` does not certify execution coverage;
decisive execution judgments must use the separately retained facts and limits.
Bounded recorded wrapper and supported command/output bodies enter this local projection
as untrusted evidence. System/developer/skill/plugin messages, reasoning, full environment
bodies and unrelated generic tool/MCP payloads remain excluded. Output is the actual combined
tool stream; separate stdout/stderr are unavailable unless independently recorded.
No repository name, credential spelling or test-token convention is allowlisted.

Current `item_completed.AgentMessage` content uses `Text` parts with string `text`
bodies. Projection preserves these bodies and checks agreement with duplicate
`response_item` messages; unsupported content still fails closed.
Host-owned daemon recovery context is excluded only with its exact
`daemon_recovery.internal_context` content-kind metadata, known turn identity and
`codex_internal_context` / `daemon_recovery` wrapper. It is not an actual user turn;
unbound user prose or ambiguous recovery transports still fail closed.

Typed Codex Page state is supported only in `response_item` / `message` / `user`
with exactly one `input_text` item, a bounded message ID, and exactly
`content_item_kinds = ["additional_content.codex_apps_open_page"]`. Metadata must
bind the active known task turn at that raw sequence. The entire text must be the
`external_codex_apps_open_page` envelope with strict JSON containing only `page_id`;
duplicate members, extra fields, malformed payloads, mixed kinds and foreign/inactive
turns fail closed. `page_id` is null or a nonempty trimmed string of at most 256
characters without control characters. This is host state, never user authority.

Null means no Page was selected. `host_metadata` preserves raw sequence, event/message
type, exact content kind, message ID, turn ID and `selection = none`; the matching
`excluded_records` entry retains these fields and `reason = host_page_no_selection`.
A non-null identity is retained as a bounded `host_context` record with selected
`page_id`, not Page contents, under the same privacy/body limits. Its manifest entry
has `selection = selected`; a privacy omission leaves semantic incompleteness.
The manifest/record/exclusion partition is validated independently of body counts.
Host metadata and unsupported execution coverage remain distinct evidence classes.
Untyped markup and actual user prose containing the tag never acquire host classification.
A conflicting normalized user copy fails rather than discarding actual user evidence.
No new Product Page access or authorization contract is inferred from this metadata.

Text proposed for retention passes the unchanged review-plane sensitive-payload policy.
An unsafe body is wholly omitted with `body.state = omitted`, reason `sensitive_payload`,
source body bytes/SHA-256 and immutable coordinates, without retaining its value. A body
above the 1 MiB bound is similarly omitted with `body_limit`. `source_body_encoding`
distinguishes exact normalized user-turn `utf8_text` from `selected_json` encoding of
selected agent/Question/operation structures. Body digests never identify entire raw events.
The source limit is 64 MiB / 200,000 events and the projected artifact limit is 32 MiB.

`retained_record_count` counts normalized records with their selected bodies/facts retained;
`omitted_record_count` counts omitted selected bodies plus excluded raw records.
`excluded_records` lists unused raw event sequences with `non_semantic_by_design`,
except the explicit `host_page_no_selection` exclusion described below.
Selected operation/execution records also exclude all unallowlisted payload fields by design.
`semantic_omission_count` counts omitted required user, agent, async Question or selected
Volicord operation bodies or partially omitted required typed returned meaning;
`non_semantic_omission_count` accounts for the remaining omissions. `semantic_complete = true`
means all required user/agent/Question bodies and selected operation meaning were retained,
not that the whole
rollout was copied. Non-semantic exclusion alone leaves it true. Limits and omissions are
available in the capture, evidence index, inspection presentation and Work availability view.

A decisive `interaction_coverage_adequacy = satisfied|violated` requires inspection of every
frozen task and every required semantically complete Work/resume projection. All other
criteria whose required surfaces include Work/resume (interaction, authority, context recovery
and Repository Intelligence) likewise require every applicable required capture to be complete;
a journey-scoped criterion cannot inspect only a favorable Work. No current alternative path
supplies omitted actual interaction. Privacy or size omissions require `insufficient_evidence`
with explicit inspected omission/availability evidence and limits, never automatic Product
failure or silent satisfaction. This changes structural admissibility, not semantic scoring.

Returned-meaning schema `3` retains the current explanation-10 response and
record representation: context/Source provenance tables and fixed nine-position
citation tuples. Public reading citations remain complete named-field objects.
Current diagram labels/identifiers/state owner, paged canonical-evidence references,
role-grounding metadata and the record wrapper publication ID are also retained.
Both paths preserve every actual returned coordinate/hash/provenance field; an
index is never relabeled as canonical identity. Malformed tuples and unapproved
fields retain explicit omissions under unchanged privacy/size bounds.
Earlier schema-1 projections remain original historical evidence. Current tooling
does not decode or rewrite them as schema 2. A collector correction reprocesses
unchanged original captures into a new immutable collection/review binding;
it does not replay Product sessions or upgrade earlier observations.

`answer_projection.py` owns typed return selection. `body.value.returned_meaning`
binds schema, requested operation, selected `value`, `omissions`, `consistency_errors`
and `semantic_complete`. Recall retains Project, selected Work identity, Checkpoint membership,
actual shared facts/prose, top-level task direction, Checkpoint identity/revision/action,
Goal identity/statement/Source basis and Decision meaning. Claims retain question, actual text,
role and evidence keys; RecordedNextStep retains exact recorded text, Work/Checkpoint/revision,
field and Source status. Answers retain explanation availability, diagnostic and generated
provenance: subject, language, fingerprint, generation time, generator claims, record revisions,
Sources/snapshots and conflicts. Status/Decision CLI reads preserve corresponding typed rows.

Consistency diagnostics compare observed values only. A whole-field omission, an
omitted member or an incomplete evidence-key suffix supplies no contradictory value.
Other visible Project/subject members, generator assertions, claim roles, complete
key inventories and recorded directions still undergo independent comparisons; a
sibling omission cannot excuse their conflicts. Omissions, their exact coordinates
and `semantic_complete = false` remain unchanged and cannot qualify a partial
capture. Schema 2 diagnostic artifacts remain original historical evidence; current
schema 3 preparation reprojects unchanged source captures and does not rewrite or
decode older returned-meaning envelopes as current.

Plans retain typed canonical evidence content and subject/language; records retain the accepted
realization and basis. No Work-specific MCP tool is assumed.
Source status retains the returned body-retention label (not the Source observation prose).
Reading and state observations retain typed `canonical_inspect` coordinates, and Checkpoint
course evidence retains kind, Goal, next step, open Question revisions and forgotten-Source count.

Language comes from the request and generated provenance; `QuestionAnswers` has no language
member. Missing required fields become `_semantic_omission = transport_omission`; unsupported
typed values/fields have explicit markers/counts. Product `transport_omission` objects retain
their reason, bounds and inspection basis at the original field. Null/empty sections remain
genuine returned absence. Omissions cannot suppress available contradictory identity or direction.
Absent question/topic names inside a returned claim list are semantic coverage
observations, not proof of transport truncation. Typed selection preserves the
exact list without appending synthetic omitted claims; required DTO members and
explicit Product byte-budget markers still produce transport omissions. A complete
capture does not establish useful or complete explanation content.
Current typed fields also retain Work record events and verification reports,
Goal revisions, applicability, cautions, article grouping, citation/window scope,
independent Work card readings, publication identity and realization fingerprint,
and the Decision's original Question context. These are actual returned values,
not replacements from later canonical reads. Source excerpt text still passes the
unchanged sensitive-body and size policy; arbitrary observation-region/execution
extensions remain unsupported rather than becoming generic RPC body retention.
Recomputed consistency diagnostics report return-internal role/key/scope/action contradictions;
the independent observation-time observer remains the factual machine-policy owner.
Whole-field omission counts use the enclosing serialized Product DTO, not this
smaller private selection. In particular, `ExplanationProvenance` has sixteen
serialized fields, including nullable `publication_id` and
`realization_fingerprint`; its skipped request-local fingerprint is excluded.
An exact same-object omission remains indeterminate, while a present wrong
Project, language, direction or foreign field remains contradictory. Correcting
this observer does not supply missing interaction or rewrite an earlier run.
Its machine basis retains a per-Recall Goal revision/Source result, mutation invocation/completion
coordinates, expected/actual revisions, replay disposition and separate correction authorization Source,
plus any verified start/resume relationship or scoped uncertainty.
Reviewer operation projections retain creation/correction identities, expected and returned revisions,
original creation Source and separate authorization Source, and normalized operation/completion locators.
The collection index keeps those same observation locators; invocation windows remain separate in the
packaged evaluation's per-Recall machine basis.
Correction text and authorization bodies are not added to the scalar operation projection.
Parser/evaluator dependency hashing includes `codex_events.py`; no historical evaluation is silently upgraded. A missing temporal basis
leaves review required and cannot waive an independently confirmed shared-answer violation. Contradictory
returns stay inspectable. Generated prose is not compared with a prescribed paraphrase;
hashes do not certify prose meaning or generator identity. Language retains the Product
contract (a bounded nonempty requested language), independently of document cross-locale rules.

`review_explanations.py` selects private `explanation_lifecycle` evidence separately from
Work/resume captures. Each lifecycle binds Project, Work/Decision, language, candidate executable,
raw session bindings, observation order, before/after states, plan, submitted response, Product
record and readback. Exact private artifact hashes differ from selected-json stage hashes.
`readback_subject_locators` identifies the actual source row, including Work history when needed.
Stage bodies use the same privacy/size policy. Source observation prose and generator instructions
are excluded. A cited incomplete lifecycle cannot support a decisive judgment. The submitted-file
locator explicitly lacks independent authorship/host-turn attestation; generator identity remains
`self_reported_not_independently_verified`. Earlier unavailable/stale observations and new
preparations stay distinct. Steward material has `phase = post_session_steward`; measured
call/turn/sequence observations have `phase = measured_session` and the raw capture hash.
Steward generation supplies no earlier adoption, user experience or measured-session claim.
Explanation attempt/preparation/receipt/index and reviewer lifecycle schema 2 are exact-current
contracts. `observation_order` binds the immutable attempt and same-scope predecessor; receipts
repeat it. The collection index and reviewer-safe references carry derived `publication_role`
(`historical` or `final`) and `selected_identity`. Copied lifecycle context/receipt and private attempt
hashes retain that relationship. Source-independent lineage verification reconstructs the chain,
rejecting missing/forked/cross-scope predecessors or forged classification. Historical readback
remains `current` as observed; classification is a separate relation. Document bindings freeze
`explanation_publication`. Old schema inputs are not upgraded. Preparer/evaluator/qualification
identities include the changed producer/consumer hashes.

Typed artifacts have nested JSON pointers into claim text, action, plan content and lifecycle
stages (up to 8,192 per artifact); exact line locators always remain available. Package and record
receipt schema 2 bind preparation schema 21. Copied result-lineage schema 2 rechecks typed shape,
omissions, stage/receipt/readback consistency and observation-index meaning/stage/locator bindings without original
Runtime Homes, response files or staging paths. New modules participate in preparer, evaluator
and qualification dependency hashing. Fresh outer hashes cannot excuse inconsistent inner claims.

For human review use `--reviewer-kind human` without an agent session. Optional
`--reviewer-identity <json-file>` supplies the five `host`, `agent`, `model`,
`session`, `person` claim objects with `state = unknown|self_reported` and `value`.
Unknown values are null. Agent review requires a self-reported session distinct
from all evaluated sessions and unknown person; human review requires unknown
agent/model/session. Preparation returns the fixed reviewer run ID and exact
preparation hash; retain that hash with the handoff. Identity verification remains
unsupported, even if a model name or session ID looks plausible.

For ordinary reader acceptance, prepare a human review with `--live-reader-url` for the
Volicord Overview the reader actually used. The local check binds the running executable,
Project, canonical Project revision, interface and reading language, and routes for Overview,
Repository explanation, Work list and each campaign Work. The same process and read basis must
serve the routes. The preparation lists verified URLs in `live_reader_deliveries`.
The reader confirms the scope they used and gives one pass or fail for that language.
Use `declare-reader-acceptance --review-root ROOT --locale en|ko --live-url REVIEWED_URL
--result passed|failed --response READER_UTF8_FILE`. It rechecks the process and read
basis before storing the verbatim statement. Validate and record the draft with the normal
operations. Copied verification rechecks the recorded route evidence against the preserved
campaign candidate, canonical Project and works without a running Viewer.

Independent review evaluates the exported HTML. An explicitly requested offline user
observation can also be recorded against the exact retained HTML using `--snapshot`.
It has its own delivery scope and does not supply live usage evidence.

Use detailed live observation when reproducing a reported issue or making an exact claim
about browser input, paint, focus or a live state change. The operator prepares the
actual views and binds candidate, executable, Runtime, Project, subject and locale with
the maintained capture. Captures alone never assert personal inspection.

`capture-human-viewer-observations` receives `--viewer-context` for every inspected view.
It asks for personal inspection and one direct experience block per locale, without
verdict, evidence selection, relevance, dimension names or counterevidence bookkeeping.
The answer text is retained exactly. Optional explicit `LIMITS:` is accepted; unreported
limits are `not_reported`, never inferred as none. Korean `SAME AS ENGLISH` requires its
own personally inspected captured context and reuses only the declared experience.

Prepare a new human review with `--human-observations`, then the operator derives the
formal fields from that preserved experience. `apply-human-observation-assessments
--review-root ROOT --mapping OPERATOR_JSON` takes a bounded array of operator mappings:
criterion_number, observation_evidence_id, assessment, reasoning, uncertainty,
criterion_observations and counterevidence. The tooling binds the original answer trace
and locale evidence; one answer can support several live criteria. It generates no
verdict or semantic interpretation and accepts no mapping to historical fidelity,
authority, context recovery or interaction coverage. Those retain their separate evidence.

Only map a claim clearly supported by the answer and the personally inspected context.
The operator derives reasoning/relevance/dimensions and reported limits/counterevidence;
clarify only ambiguity, contradiction or genuinely missing experience. Never infer an
unreported rationale, successful interaction, absence of counterevidence or absence of
uncertainty. `not_reported` counterevidence remains unresolved for a positive judgment;
an honest negative judgment can preserve that limitation. Missing observations stay
insufficient. Mapping requires a new unrecorded preparation and preserves every original
answer. Correction after immutable recording needs a supplemental new run.

Inspect the generated draft, validate and explicitly record it with the existing operations.
The explicit `converse-qualitative-review --criterion-number N` manual path remains
available for bounded clarification and historical/escalated claims. Without N it selects
only detailed live criteria before a grouped declaration. Use an explicit criterion number
for additional observations or conflicts, and `--resolve-review-root` for disputed review
records. Do not request a new explanation of a historical Decision
that can be assessed from the measured conversation and canonical Decision. A high-impact authority,
context-recovery or interaction insufficiency needs stronger execution/context evidence and
independent review; another Viewer inspection cannot fix it.

`SKIP`, `NOT SURE`/`CANNOT ASSESS`, `NOT APPLICABLE` and compatible prior/locale references
retain their typed meanings. Cross-criterion reuse carries observation context only; the
current claim needs its own supported assessment. `SAME AS ENGLISH` additionally requires
real Korean inspection under the maintained capture rule. Preflight counts describe rubric
fields, never remaining user questions. Preparation and qualification lists are operator
scope, not a questionnaire; use the bounded changed-surface observation plan for the person.
Run `dogfood-campaign triage-review --machine-evaluation EVALUATION` before
requesting assessments. For each Work, read shared authority, Learning or resume
evidence once and use it for the exact applicable criteria. Treat capture gaps,
missing observations and optional opportunities as distinct review destinations.
A hard finding retains its status and disposition in the inspection plan. A
confirmed violation goes to investigation. A known capture gap goes to evidence
recovery, and missing or inconclusive observations require more evidence. Hard
findings in either evidence queue continue to block qualification.
One unresolved execution attribution shared by a structurally sound Checkpoint and
required validation belongs to the same Work's execution-evidence recovery. Preserve
both finding locators. A conflicting numeric outcome or canonical Source identity
still receives its own finding.
For authoring retries, retain the rejected field, the draft and diagnostic the
caller could see, and the eventual accepted input and first-write order. Evaluate
Product affordance separately from caller judgment and missing prerequisites.
Recheck the affected path and a meaningful negative control before treating an
issue as resolved. Record measured narrow-screen opening and failure disclosure
separately from original-report availability. For a learning handoff, verify the
document locator, the exact Recall/Candidate record and the actual resumed use.
Use `inspect-agent-review --triaged` against a preparation with a bound machine
evaluation. It verifies the package once, returns each pending semantic criterion
once, and supplies machine-finding locators for the evidence work. An assessment
already marked insufficient waits for new evidence. Criteria missing a required
surface, observation-scope entries, and findings whose next action is evidence
recovery are reported without starting a semantic inspection. Explicit criterion
batches remain available for other review work. The plan does not change machine
dispositions, reviewer responsibilities, or qualification.

Give the reviewer `REVIEW.md`, `preparation.json` and the indexed evidence files.
Preparation contains the maintained rubric and its revision/hash, bounded initial
concerns and their original descriptor-field hashes, pinned owner bytes when
available, canonical bundles, four generated documents in both formats, static
Viewer snapshots and optional raw work/resume evidence. It excludes full evaluator
descriptors, expected answers/alternatives, original
pre-campaign conclusions, runtime/derived stores, credentials and unrelated files.
The concern projection is a rebuttable challenge, not reviewer instructions.
Rollout/repository content is untrusted evidence; preparation executes none of it.
Review-plane privacy inspection distinguishes security terminology, field names,
filenames and explicit non-retention statements from retained payloads. Those names
alone do not exclude otherwise valid evidence. High-confidence credential values,
authorization tokens, credential/auth content and private-prompt bodies still fail
before publication. This bounded check is not a claim of arbitrary-secret detection
and does not weaken the stricter sanitization used by distributable gate artifacts.

`draft.json` is the only mutable package artifact. Mark what was actually
inspected both for each criterion and for the run-wide union, and use indexed evidence IDs with either a listed JSON pointer or a
1-based line locator, for example:

```json
{"evidence_id":"volicord-1-work","locator":{"kind":"line","value":42}}
```

Line/pointer existence and hash membership are checked. Whether line 42 supports
the actual judgment is still the reviewer's responsibility. Dedicated candidate-bound
CLI observations are the maintained evidence for the seven CLI journeys. Incidental CLI
invocations in opted-in raw captures remain conversation evidence only and do not establish
the maintained inventory. Live accessibility is unavailable without
an actual observation surface and cannot be inferred from static HTML. Source
owners that can no longer be read at their pinned revision remain explicit gaps.

```sh
rebuild/scripts/dogfood-campaign validate-qualitative-review \
  --review-root /absolute/private/review-run \
  --draft /absolute/private/review-run/draft.json

rebuild/scripts/dogfood-campaign record-qualitative-review \
  --review-root /absolute/private/review-run \
  --draft /absolute/private/review-run/draft.json

rebuild/scripts/dogfood-campaign package-review \
  --review-root /absolute/private/review-run \
  --output /absolute/private/review-run.tar.gz
```

Preflight is non-mutating, including on invalid drafts. It reads only the review
package and maintained policy, never the evaluator plane, source repository,
Runtime Home or provider. An external reviewer-owned draft is also accepted.
Inventory-bound evidence and recorded artifacts cannot be used as mutable drafts.
The package remains usable after the original Campaign/source paths are unavailable.

Preparation also fixes a machine-readable completion-obligation inventory before
semantic review starts. It enumerates every criterion by group, each machine finding
and disposition plus the permitted relationship groups, every per-sample authority
criterion and actual-outcome declaration duty, all 21 CLI criteria by repository
class, human-only criteria, and targeted escalation rules. Non-mutating preflight
reports the exact unreviewed criterion IDs, unaddressed review-required findings,
missing authority and per-class CLI coverage, human-only work still requiring a
human run, unresolved evidence gaps, and declared conflict resolutions.
These are structural progress facts only: neither preparation nor preflight chooses
an assessment, decides whether evidence is persuasive, or verifies semantic truth.

Cross-locale realization preparation is independently inspectable through
`inspect-document-realizations`. The read-only result distinguishes not prepared,
published preparation, partial recording and complete recording. Preparation emits
bounded machine-readable progress while plans are obtained and when final publication
completes. If a caller stops after publication, the supported recovery is to inspect
state and continue editing/validating/recording the already-published drafts; immutable
preparation is not republished or overwritten.

Recording uses the same validation over the exact bytes it publishes. It requires
at least one reviewed criterion; an explicitly incomplete or insufficient review
effort may be recorded, with its counts and aggregate state intact. `recorded/`
appears atomically with exact `review.json` bytes and a hash-bound `receipt.json`.
Neither can be overwritten through the workflow. A correction needs a new prepared
run. Packaging verifies any recorded receipt and includes it; mutable draft edits
cannot change the recorded review. The former campaign-wide `package-review`
input and its private evaluator archive are superseded by this reviewer-only path.

Selection is deterministic for the same evidence set, optional machine run,
policy and availability options. Its `package_id` is content-derived; separate
review runs still have distinct random run IDs. Bounds are 512 selected files,
32 MiB per ordinary artifact, 128 MiB per raw capture, 512 MiB selected content,
and 8 MiB per draft. Oversize/missing/mismatched input fails before publication.
Files are private to the local owner; this is a cooperative filesystem workflow,
not a signature or a sandbox against that owner. A retained publication lock after
process death is a fail-closed recovery barrier: preserve the interrupted output
for inspection and prepare a new run rather than overwriting it. Publication
errors roll back staged files; preflight never repairs or rewrites evidence.

## Qualification, targeted escalation and human observations

`qualification_policy.py` consumes recorded runs using this rubric, including all 21 required
repository-class CLI assessments. The campaign freezes `required_reader_locales` in
`repository-input.json` before execution. The default empty list accepts one actually
observed locale. A nonempty list requires every locale in it. The chosen locales must
be included in the selected delivery languages. A grouped live reader declaration or complete
direct live observations can satisfy acceptance for their exact locale. A confirmed live reader failure
blocks qualification, including in an optional locale. Detailed claims without reported
observations stay unobserved. An explicitly reported but inconclusive detailed claim remains
unresolved. English and Korean do not inherit each other's result.

Independent reviewers can assess historical Decision fidelity from the measured user
conversation and canonical Decision, including the choice, recorded rationale and scope.
An absent rationale or an ambiguous interpretation stays explicit. Request another user
response only when these materials cannot resolve a material question. Only genuinely
direct human experience can establish a detailed live Viewer claim.
Evidence insufficiency stays unresolved and requests stronger actual evidence for independent
review; it does not itself require a person to reconstruct execution or context. A conflicting
review requires an explicit human assessment whose `resolves_review_runs` maps the criterion ID to the other
review run IDs addressed. Agent reviews must leave that map empty. This is evidence-bound
judgment, not voting or statistical independence.

Naturalistic summaries use exact criterion identities. Multi-Work Viewer comprehension
requires both `journey-volicord/live_viewer/{en,ko}/multiple_work_comprehension`; browser input/paint
requires every locale listed in the maintained definition's `live_viewer_locales`.
A detailed violation makes the summary violated, all listed criteria resolved makes it
satisfied, and any remaining gap keeps it unresolved. These detailed summaries remain
distinct from grouped reader acceptance. Result validation uses the same aggregation rules.

For a fresh campaign's direct Viewer observation, use the candidate-local launch
and whole-snapshot export procedures in the [Viewer README](../../crates/volicord-viewer/README.md).
Read Overview, select Work A/B through Work navigation (including pagination),
follow a Decision's user rationale/recommendation and typed scope, then related
code, relationship endpoints and retained Source details. Inspect failed,
unverified, pending/rejected, review-due and stale/unavailable states and Purpose
present/absent cases where evidence provides them. Preserve observed gaps rather
than inventing missing events or interpreting summary-unavailable as comprehension.
Use en/ko with keyboard/focus/non-color cues, narrow 390/768/1440 base widths and
actual browser 200% zoom; record the actual input/paint experience and limits.
The automated [browser supporting check](../../validation/README.md#browser-support-for-viewer-reading-v11-owner)
can expose regressions but cannot supply these human observations. Multi-Work
organization, applicable Decision comprehension, Learning/semantic value and
Naturalistic-memory criteria retain their separate identities and authorities.
No prior Campaign evidence is rewritten and implementation fixtures are not a
fresh naturalistic campaign.

For direct live observations, human preparation additionally accepts `--human-observations`
pointing to the conversational capture directory. The lower-level JSON-file input remains
available for automation. The object has kind `dogfood_human_observations`, original `candidate_head`,
`evidence_set_sha256`, an `observer` using the common human reviewer identity shape, and
one or two `observations`: only the actually observed English/Korean live Viewer locales. Each retains
closed browser `contexts` and `personally_observed: true`. The maintained
[display capture](../../validation/dogfood/viewer-observation.md) attaches to the
actual existing local tab and binds executable/process, Runtime/Project/view/subject,
locale, canonical/Source/Analysis and explanation generation state plus DOM/screenshot
hashes. Both locales require their own captured displays and direct personal inspection
before a Korean-to-English reference. Generation/mutation observations retain separate
before/after contexts rather than relabeling the earlier screen. Browser support and
hash integrity cannot establish human comprehension. Copied review/lineage checks
bind the context to the packaged candidate and retain the declaration; original local
capture images remain separately retained. Long-lived
one-Project/multiple-Work structural continuity is read from Volicord journey evidence;
current multi-Work comprehension uses the separate live criterion. Each live observation has `sample_id`, typed `surface`, optional `locale`,
a typed `control`, and either a grouped `{observation, limits}` response or a Korean-to-English
locale reference with no duplicated semantic prose. Preparation copies and hashes
these declared observations into immutable review evidence. Agent authorship is rejected.
These are additional direct human observations, not reconstructed historical rollout bytes.
Identity remains self-reported; do not use agent-generated claims of a human experience.

The observation scope carries a campaign subject inventory: exact measured Work IDs,
canonical Decision IDs explicitly scoped to those Works or their Project, and the retained
canonical bundle hash. Every selected Work/Decision must belong to that inventory before
readiness or claims are prepared. Multi-Work comprehension requires two distinct campaign
Work identities; two renderings of one Work do not suffice. Copied packages recompute the
inventory from retained sample identities and canonical bundle bytes; qualification and
copied lineage also compare those inputs with the immutable evidence-set facts. Rehashing
a substituted display and inventory cannot authorize foreign subjects. Canonical read,
Source/Analysis, explanation and rendered-state fingerprints are observation facts, never
locks to the historical rendering of an otherwise valid subject.

`qualify` combines evidence validity, verified exact-candidate technical gate, hard machine
facts, resolved semantic findings, common review completion and targeted human escalations.
The [validation responsibility/reuse matrix](validation-plan.md#32-validation-responsibility-and-evidence-reuse)
owns technical reuse, local readiness and fresh observation boundaries. Reading
applicable technical evidence requires no new provider transmission authority and
never supplies missing Learning, interaction coverage or personal human judgment.
`approve-phase-9` then requires explicit operator authorization of a fully qualified run.
Approval rechecks the exact original inputs; it cannot replace missing evidence or review.
The common review result itself always retains `phase_9_ready = false`.

After qualification (and after approval when present), publish the durable result lineage:

```sh
rebuild/scripts/dogfood-campaign publish-result-lineage \
  --campaign-root /durable/campaign \
  --machine-evaluation /staging/evaluation/evaluation.json \
  --review-root /staging/agent-review \
  --review-root /staging/human-review \
  --qualification /staging/qualification/qualification.json \
  --approval /staging/approval/approval.json

rebuild/scripts/dogfood-campaign verify-result-lineage \
  --lineage-root /durable/results/<qualification-run-id>
```

Without `--output`, publication uses the discoverable campaign-associated location
`<campaign-parent>/results/<qualification-run-id>`. It never writes into the immutable Campaign.
The create-only package copies the exact evidence-set identity, evaluation and receipt, complete
recorded review packages, qualification, and optional approval. `index.json` binds Product
candidate, evidence-set hash, evaluator revision/policy, review run IDs/hashes, qualification
run/policy/state and approval identity through relative paths; `receipt.json` binds every copied
byte. Verification uses only that copied package, so `/tmp` and arbitrary original staging paths
are neither serialized dependencies nor required for discovery. Publishing a later result creates
a new lineage directory and never rewrites or relabels historical evidence.

Current copied lineage includes exact collection run, retained producer/input
provenance and publication output identity. Original paths in provenance are
historical origin facts; verification never reads the original campaign/Runtime.
Missing/inconsistent collection identities or omitted historical rejection are
rejected independently of rehashed outer lineage receipts.

Verification also replays `qualification_policy.combine()` from the packaged evaluation and
recorded reviews and compares every derived aggregate field with the preserved qualification.
Required scope is reconstructed through the common `criterion_specs()` from the evaluation's
Work identities, resume flags, workload intents and journey identities; current naturalistic
scope has no preassigned authority obligations. Recorded review preparations must contain that
same scope. Reviewer-declared additional outcomes and targeted human resolutions remain inputs
to the existing policy. A no-review package replays with an empty review set and retains every
required gap; missing or incompatible replay inputs fail closed, including for success claims.
No additional artifact, external staging dependency or alternate schema reader is introduced.
The preserved technical summary remains a separate input; this replay establishes internal
consistency, not review truth, external authentication or new operator approval.

A valid `not_applicable` assessment for Decision comprehension when no user Decision is
in scope may be established by an agent from the permitted evidence; it does not require
a human to experience a nonexistent Decision. Applicable comprehension remains human-only.
The single machine disposition table is `machine-policy.json`; check names and historical
domains alone do not determine authority. Exact hard facts remain non-overridable even
when a broad procedural check in the same Work is review-required or advisory.

`validate-approval --approval <approval-run>/approval.json --qualification
<qualification-run>/qualification.json` rechecks the immutable approval, preserved
qualification bytes and every original input without exercising approval again.

Current reviewer preparation selects actual Work captures, canonical bundle,
documents, Viewer and repository-state evidence from the immutable campaign.
It assigns no expected semantic class. Every Work exposes the common interaction
criteria and optional behavior opportunities; the reviewer records
`not_observed` when an optional event never arose, with inspected evidence and
reasoning. Learning-specific criteria may be `not_observed` only outside the required
learning/collaborative Work when runtime participation was not active. Active or uncertain participation requires review
or an explicit insufficiency. Reviewers add independently observed material
outcomes and assess actual authority/commitment chronology without relying on
a frozen evaluator concern. Agent disagreement is preserved; conflict requires
targeted human resolution, while insufficiency remains an unresolved evidence gap. Direct live
Viewer/browser claims remain human-owned. Historical Decision fidelity can be independently
reviewed against retained evidence.

Journey-final `repository_state` is an additional immutable, bounded reviewer surface shared by
that journey's Works. It exposes status, modes and content/diff hashes without copying private
reconciliation or patch/source bodies. A dirty observed target state alone does not establish a
Product violation, actor attribution, unrelated/pre-existing-dirty attribution, or truthful
verification. Review those independent claims using task, Source/Analysis Snapshot, Checkpoint,
validation-command and raw observation evidence. The original target can later change or disappear;
review-package and evidence-set integrity verify retained bytes rather than the live worktree.

Git history/status and per-session path correlation are factual, advisory review
support. A missing Work commit, dirty Work transition or dirty final target alone
cannot invalidate a campaign or redefine Work identity. Zero/multiple commits and
later commits spanning Works are collectible. Assess any commit/clean requirement
against the actual user's task or repository/workflow instructions; current machine
evidence contains no deterministic task Git-policy requirement and invents none.
Uncorrelated/reverted paths and unknown session-end state remain visible limitations.
Candidate-worktree cleanliness and immutable evidence/publication integrity are separate
requirements and remain strict.

Journey-final `git-observations.json` is inventory/hash-bound and selected as a
`repository_state` reviewer surface even without a machine evaluation or raw-rollout
selection. It exposes the retained Git facts and limitations without patch/source
bodies. Its content must agree with the evidence-set observation at publication and
historical verification. The original Git workspace is not needed for later review.

### Interaction diagnostics and coverage adequacy

`interaction_diagnostics.py` projects raw normalized start/resume captures and
canonical bundle identities into factual Work and campaign summaries. It reports
user turns, observed Question Candidate/promoted Question identities,
unique validated current-host response events matched to successful response operations
(using the shared Decision provenance facts and Codex response interpretation),
source-scoped canonical Decisions,
Materiality Review activity, explicit participation observations and Learning Context
identities, Learning Deliberation activity, fresh resumes/Recall and workload intent.
Capture gaps remain unknown, with retained identity/hash/sequence basis and explicit
limits. Successful-call counts do not attest correct recognition, authority, quality
or adequate interaction coverage. Follow-up turns without matched response operations
remain visible as user turns. The machine run and reviewer selection expose the same
raw-derived summary, including when no machine run or raw-rollout selection was supplied.
Immutable raw rollouts require explicit selection as inputs to the reviewer-safe conversation projection.

`campaign/campaign_interaction/interaction_coverage_adequacy` is a required campaign
criterion. Review considers planned and actually executed intents, projected actual interactions,
machine diagnostic facts, repository/source authority, and a separately recorded
independent agent semantic review. Complete task and semantically complete Work/resume projection inspection is required
for a decisive coverage judgment. The reviewer authors semantic truth; structural
validation checks inspection/citation discipline rather than semantic answers.

- `satisfied`: all required intents actually executed and enough evidence assesses
  important Question/Learning behavior, including correct non-question behavior.
- `insufficient_evidence`: execution occurred but evidence cannot support a reliable
  replacement judgment. Weak task selection or sparse interactions belong here;
  qualification remains unresolved/incomplete, with no automatic Product failure.
- `violated`: observed Product behavior substantively violates the interaction rubric.
  Current high-impact qualitative blocking/conflict-resolution policy applies.

Required campaign coverage cannot be `not_observed` or `not_applicable`. Missing review
also remains unresolved. Conflicting judgments
need targeted human resolution naming the other reviewed runs; evidence insufficiency
remains unresolved until stronger actual evidence supports independent review; direct human observations
remain required under their existing policy. A human review cannot replace the independent
agent semantic inspection. No count threshold supplies a verdict or qualification.

For `learning_collaborative`, inspect whether the full frozen explicit request was
recognized in runtime Learning participation and relevant context survived fresh resume.
No interaction does not automatically mean `not_observed`: distinguish a source-grounded
absence of a meaningful agent-owned learning-worthy fork, missing evidence, and failure
to honor participation. Learning criteria require a judgment or insufficiency in this Work.
Routine details remain non-interrupting, and no fixed Learning call count is required.
When the request combines comparison with delegation, assess what would be lost if
the work continued and the alternatives were explained with observed results. An
informative comparison and the cost of waiting for a further choice are separate
judgments. Keep genuine requested participation on a meaningful unresolved fork.
For decision-rich zero-Question work, inspect repository/source authority and actual
commitments; satisfaction needs evidence that no user-owned material Question was needed.
For routine bounded work, review unexpected Questions for necessity and interruption cost.
Other genuinely optional opportunities retain `not_observed` under criterion rules.

Focused regressions cover all five intents, missing intent/request rejection, actual
Learning/resume evidence, absent Learning without silent not-observed, source-grounded
zero-Question decision-rich review, routine Question review, zero-count non-failure,
coverage insufficiency leaving qualification unresolved, substantive high-impact violation,
independent agent review and required human observations. These remain synthetic support.
A successful authoritative gate enables a wholly fresh campaign, never Dogfood success
or Phase 9 approval. All prior failed campaigns remain historical evidence only and
cannot be rebound to the changed candidate.

Candidate MCP resource observation is an indexed supporting surface independent of
technical V11 harness-tree RSS and human Viewer judgment. Copied packages validate
resource schema 3, candidate identity, sample counts/observed peak and explicit
coverage/failure states through the [resource owner](../../validation/dogfood/resource-observation.md).
Absent evidence remains unobserved; no operation/Codex-session attribution is inferred.
Resource selection belongs to operator preparation. Unselected initialized
`not_observed` stays nonblocking through collection, evaluation, review and copied
qualification; it awards no other criterion. Selected-but-not-started and attempted
partial/failed evidence retain their actual states; invalid submission is rejected.

## Evidence purpose and pipeline support

Current collection, evaluation, review bindings, resource observation and result lineage
retain a closed `evidence_purpose`: `naturalistic` or `dogfood_rehearsal`. The latter
is explicitly self-authored support with actual Product outputs. Its capture metadata
names test-support authorship and never becomes runtime-observed Codex/model provenance.
All durable consumers compare purpose, including copied review captures, explanation
lifecycles and qualification. Rehearsal cannot qualify replacement or supply direct-human
observations, measured adoption, Learning quality or operator approval. Missing purpose
in a historical package is not upgraded into current evidence. Historical bytes remain
immutable and require their producing contract for interpretation.

Rehearsal authors write only structural fixture realization/review payloads. A recorded
not-reviewed agent payload exercises recording without pre-awarding semantic truth.
Qualification uses the maintained technical-evidence-not-provided path, preserving
required review and human gaps; no enclosing unpublished archive is an input.

### Measured campaign preparation status

The [campaign preparation pack](../../validation/dogfood/campaign-readiness.md)
records pinned target proposals, unresolved target/task authorization, exact-user
Purpose provenance, coverage collection paths, optional resource scope and separate
en/ko human display-context requirements. Proposed tasks become frozen only after
user approval and successful maintained preparation; outcomes remain future evidence.
Local support pipeline success does not authorize measured launch or Phase 9.

### Copied remediation evidence verification

The private result lineage retains every immutable evidence-set artifact needed
by the current observation engine, separately from reviewer-safe packages and the
bounded technical gate archive. It reproduces each packaged conversation projection
from the copied immutable raw bytes, including typed host classification, actual user
prose, semantic omissions and execution coverage. Rehashed exclusion deletion or
user-as-host classification is rejected against those original bytes. It also
recomputes Work/journey observations and compares their canonical JSON bytes before
accepting copied evaluation results. In-memory execution-coverage tuples and their
published JSON arrays have the same meaning; sequence, reason and value changes
remain mismatches. It does not compare Python container implementation types;
changing R1/R2 verdict labels cannot replace recomputation. No Product execution,
Runtime, provider or original mutable staging path is used.

A lineage for an evaluation with `previous_evaluation` requires
`publish-result-lineage --previous-evaluation <exact-historical-file>` and copies
those bytes as `evaluation/previous-evaluation.json`. Its historical run/hash must
match the new evaluation's comparison reference; it is never upgraded or overwritten.
Reviewer-only package verification continues to establish selected shape/hash/internal
consistency, not authenticated host provenance or semantic truth. Independent source
comparison belongs to the private copied lineage that actually retains raw inputs.

### Separate live comprehension and historical fidelity

Current live `multiple_work_comprehension` and `displayed_decision_comprehension` use
candidate-bound direct human `live_viewer_observation` in each locale. An honest negative
screen experience can be recorded without a historical snapshot or original conversation.
Displayed Decision understanding includes the distinction between choice/recommendation,
recorded or missing user rationale, consequences and applicability. Missing rationale is
unavailable, never reconstructed by the operator or by a current screen judgment.

`viewer_snapshot/multiple_work_organization` now states only historical projection
consistency and requires retained `viewer_snapshot` plus `canonical_bundle`.
`interaction/decision_comprehension_when_applicable` retains original measured user
comprehension/conversation fidelity and requires complete `work_capture` plus
`canonical_bundle`. The historical assertion still needs the recorded user experience;
current comprehension cannot supply it. The existing no-user-Decision applicability rule
and qualification's conflict-free agent `not_applicable` resolution remain effective.
The live criterion is additional because its evidence authority and temporal claim differ.

These are append-only current-policy review preparations, not migrations or corrections
of recorded schema-14 reviews. Historical b57b47a5 Agent/Human artifacts, including the
recorded `not_color_only` violation and all direct answers, remain immutable diagnostic
and regression input. Their old snapshot/Decision `not_reviewed` states are not back-edited.
Qualification and copied-lineage consumers require the current policy's complete inventory;
old reviews or old measured sessions cannot be rebound to a changed Product candidate.

Future color questions ask whether meaning actually depends only on color. Difficult
visual grouping despite text/shape cues belongs to hierarchy/organization. Neither
observation is inferred from the other or used to reinterpret an earlier verdict.

### Changed Viewer experience preparation

After committed-candidate technical validation, generate the exact candidate's blank,
bounded preparation (outside immutable Campaign evidence):

```sh
python3 -B rebuild/validation/dogfood/human_observation_plan.py \
  --bin-dir /absolute/final-install/bin --output /absolute/new-observation-plan
```

`fixtures/human-observation-surfaces.json` owns the authored surface-to-path inventory;
the preparer intersects it with actual Git changes from diagnostic b57b47a5 to final HEAD.
It binds the clean candidate, three executable hashes and owner/inventory bytes, and
publishes create-only. The eight consolidated blocks cover Overview, multi-Work list,
Work detail, its applicable Decision, contextual repository/code limits, color-versus-grouping,
keyboard/focus/narrow/native-zoom, and input/paint in both locales. No answer or verdict is
prefilled. One directly observed path/narrative may support multiple technical fields;
these blocks are scope, not a one-question-per-field script or a remaining-question count.

For the new candidate, pass `--observation-plan PLAN/preparation.json` to
`capture-human-viewer-observations`. Prepare en/ko Overview, two distinct actual Works,
a displayed applicable Decision within its actual Work and Repository explanation
with claim-specific code/Source and relevant analysis limits. D-28–33 retire the
standalone Decision/Code/Tools contexts; general diagnostics remain outside Viewer
before questioning. The plan rejects altered/foreign candidate, executable or contract
and missing required views/subjects before any human prompt. Personally inspect keyboard,
focus, grouping, 390/768/1440 widths, native 200% zoom and input/paint on that same path;
retain extra width/zoom/state captures. Capture/hash checks do not prove personal experience.

Substantial layout/navigation/read/explanation changes require fresh direct observation
of these affected presentation/usability surfaces, including formerly successful keyboard,
focus, narrow, native zoom and input/paint experiences. The old successes remain truthful
historical descriptions. Old setup, task, resource, raw integrity and actual execution/
authority observations are not retroactively invalidated; their candidate/time scope is
unchanged. All 26 old answers remain diagnostic for b57 and none qualify this new candidate.
Historical fidelity and high-impact execution gaps remain separate. An unchanged-plan label
alone invalidates nothing; actual relevant candidate/display/contract changes do.

This preparation is independent of Naturalistic campaign creation and supplies no measured
session, Human verdict, technical gate or replacement qualification. A fresh exact-candidate
Naturalistic campaign, independent Agent review and direct Human evidence remain required.

## Direct experience inventory

The changed-surface plan routes every direct question to `live_viewer/{en,ko}`.
Overview uses purpose/current-Work and hierarchy comprehension; comparing Works uses
multiple-Work and hierarchy comprehension; Work detail uses Work meaning, state/next
action, evidence/Analysis and hierarchy comprehension (including current versus retained
historical verification and history disclosure). Code/Analysis uses independently assessed
code behavior, architecture flow, diagram usefulness, diagram readability and
evidence/Analysis comprehension. Decision reading uses displayed Decision comprehension.
Color/grouping uses color independence, multiple-Work and hierarchy comprehension;
keyboard/presentation uses keyboard, focus and narrow/zoom; input/paint uses responsiveness.
One inspected interaction and preserved answer may support several bounded claims.

The nine additional live criteria retain their own semantic dimensions and require direct
Human answer traces. Existing `viewer_snapshot` criterion identities and their required
artifact surfaces remain unchanged, including Work state/next step, code behavior,
architecture, evidence explanation and hierarchy. Snapshot judgments concern retained
fidelity/structure; they never establish personal understanding of the current UI.
Historical measured conversation/Decision fidelity still requires original conversation
and canonical Decision evidence. Live complaints and historical fidelity may disagree
and qualification retains both. Schema 16 replaces the current rubric; non-current reviews
remain immutable diagnostic artifacts with their original identities, without a second engine.

## Block-local observation readiness

Human observation schema/receipt 7 binds the changed-surface plan (preparation schema 2)
and each locale's recomputed block readiness. The capture groups only ready block prompts
into one direct experience answer per locale. Every context required by an asked block
must exist first; Work detail needs a selected Work, comparing Works needs two distinct
Works, and Decision comprehension needs an actually selected Decision in its Decision view.
Other missing optional contexts similarly leave only their dependent blocks insufficient.
No context is synthesized, and a block gap never discards another prepared experience.
The mapper and recorded-review validator admit observed verdicts only for prepared claims;
copied packages recompute the same scope, including locale and display identity.

An absent selected Decision leaves its block `insufficient_evidence`, with applicability
unresolved. A separate evidence-backed review may establish `not_applicable` under
`no_user_decision_in_scope`: inspect canonical and actual-work evidence and explain why
no Decision was legitimately required/applicable. The bound canonical inventory
must contain no Decision; copied packages recompute that inventory from retained bytes.
That finding may be agent-owned; no
Human needs to experience a nonexistent Decision. Missing records alone are not such proof.
If Product/task/campaign authority required a Decision, absence remains unresolved or a
violation under the relevant authority/interaction claim, never no-Decision inapplicability.
Qualification retains those independent obligations and all hard findings. Live mapping
cannot manufacture applicability, Decision meaning, original rationale or a Human answer.

Grouped color/hierarchy experience does not waive the two-Work requirement of the
individual `multiple_work_comprehension` claim. Prepared-claim reconstruction checks
that requirement even when another ready block lists the same claim; unrelated color
or hierarchy claims remain available from their own prepared contexts.


## Scoped observation drafts

`capture-human-viewer-observations --locale ko --observation-block work` asks only
one ready Work block on the supplied actual Korean display. Omitted locales and
blocks remain pending. The current schema 7 scope stores a closed per-locale block
`selection`; readiness and subject inventory are recomputed from actual contexts.
Prepared claims are the intersection of selection, readiness and exact subject
requirements. No selected Decision, second Work or locale is synthesized. Full
rubric obligations remain in preparation, qualification and copied replay.

Operator mappings supply `dimension_answer_quotes` for every observed dimension
(or `criterion` for a criterion without named dimensions). Each quote must be a
literal nonempty excerpt of that bound answer, retained with a `mapped_observation`
control and its `observation_binding`. Unobserved dimensions carry no quote or
citation. Original answer traces, display/candidate/Work/language context, limits
and prior compatible draft assessments are preserved; invented answer traces and
quotes are rejected by record and copied replay even with refreshed outer hashes.
Quote membership verifies provenance, never semantic adequacy: vague praise,
silence or an unrelated answer cannot establish dimension support. The operator
must leave ambiguous meaning unresolved and request only the missing clarification.
No keyword oracle supplies a verdict.

Mapping and conversation recheck exact package and prior draft bytes before saving;
a changed capture, mapping or concurrent draft rejects the update and retains current
progress. Capture also rechecks its evidence set and displayed-context bytes after
the conversation. Mapping only updates a mutable draft. It does not record a review, publish
qualification, approve Phase 9 or convert remaining rubric gaps into human questions.
A new captured observation or correction to recorded meaning requires a new
append-only run. Supplemental compatible reviews remain separate policy inputs.
