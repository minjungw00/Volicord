# Projection과 document 계약

- 상태: active specialized architecture owner
- 소유 범위: first project-scoped Recall, bounded Resume Brief, user/agent read
  projections, Candidate Inspection, Project Understanding Viewer, Decision–Context–Code map, generated-document
  grounding, draft/preview, review/correction, explicit adoption과 output format boundary
- 상위 architecture 기준: [논리 아키텍처](architecture.md)
- core domain 기준: [핵심 도메인 모델](domain-model.md)
- Inquiry 기준: [Inquiry와 Decision 계약](inquiry-and-decision.md)
- analysis 기준: [Repository Intelligence 계약](repository-intelligence.md)
- privacy 기준: [Privacy와 provider 경계](privacy-and-provider-boundary.md)
- validation 기준: [기술 검증 계획 V06·V09·V11](validation-plan.md)
- 비소유 범위: canonical mutation semantics, Inquiry transition, UI framework,
  renderer/template technology, portable conflict resolution, storage/API와
  background-provider policy; portable boundary는
  [Portable Context 계약](portable-context.md)이 소유함

이 문서는 Canonical Context, Candidate Inspection에만 top-level architecture가 허용한
bounded Session Candidate metadata와 permitted Derived State를 사람이 이해하고 agent가
다시 사용할 수 있는 read projection으로 만드는 계약이다. Projection은 source
record의 authority나 identity를 복제하지 않으며 generation/render/export를 canonical
write의 숨은 경로로 사용하지 않는다.

## 1. Projection invariant

모든 Recall, map, view와 generated document에 다음 불변 조건을 적용한다.

- Projection input은 Canonical Context, Candidate Inspection에만 허용된 bounded Session
  Candidate metadata와 permitted Derived State로 제한한다. Candidate Inspection 외의
  projection은 Session Candidate read authority를 얻지 않는다.
- canonical record identity와 revision을 새 projection-local identity로 대체하지 않는다.
- Source basis, Repository/Analysis Snapshot, capability와 coverage를 보존한다.
- freshness, uncertainty, contradiction, supersession와 availability를 숨기지 않는다.
- included/omitted state와 omission reason을 inspect할 수 있게 한다.
- user projection과 agent projection이 표현 깊이나 layout이 달라도 같은 canonical
  identity, Source basis와 validity state를 사용한다.
- projection read, render, preview, export 또는 failure가 canonical record를 mutate하지
  않는다.
- Derived cache나 preview를 삭제해도 Canonical Context가 손상되지 않는다.

Projection은 current truth의 별도 authority가 아니다. Projection과 source record가
달라지면 source record와 current analysis를 다시 읽고 projection을 stale/rebuild
대상으로 다룬다.

### Project Understanding read model

`Project Understanding`은 Canonical Context와 Repository Intelligence를 같이 읽어
사람이 Project를 이해하고 작업을 이어 갈 수 있게 구성한 derived/read-side
interpretation이다. Runtime Home, database, opaque record 목록을 기본으로 탐색하는
browser가 아니며 새 canonical truth, Decision 또는 Repository Fact를 만들지 않는다.

기본 Viewer는 다음 user question에 자연어로 답한다.

- 무엇을 달성했고 완료한 work가 무엇인가
- 현재 Project와 work의 상태, 남은 work, blocker와 next meaningful step은 무엇인가
- 어떤 Decision을 왜 내렸고 어디에 적용되며 어떤 code가 영향을 받는가
- code가 어떻게 동작하고 component, boundary, architecture와 flow가 어떻게 연결되는가
- 설명의 evidence basis, coverage, freshness, known gap과 uncertainty가 무엇인가

Record identity, raw envelope, hash, provider request, audit field와 lifecycle detail은 모두
inspectable하게 유지하되 ordinary reading hierarchy 뒤의 explicit detail/audit disclosure에
둔다. 이 hierarchy는 grounding을 삭제하거나 low-level inspection을 막지 않는다.

Production read interface의 `ProjectUnderstanding`은 bounded section으로
`project_purpose`, `current_work`, `completed_work`, `remaining_work`, `work_history`,
`unresolved_work_grouping`, Work Overview의 `next_steps`,
`active_decisions`, `open_questions`, `risks_assumptions_and_limits`, inspectable
architecture `components`/`relationships`, `generated_interpretations`와 `evidence`를
분리해 제공한다. Architecture topology는 Repository Intelligence entity/relation을
복제한 read basis이고, realization이나 Viewer가 node/edge를 추가하는 authority가
아니다. 각 section bound의 exact omitted count를 별도로 제공하며 이 read interface는
canonical, Candidate, analyzer, publication 또는 provider mutation capability를 받지
않는다.

`project_purpose`는 `Project Purpose` 역할의 canonical Context Item과 그 Source basis만
읽는다. Work `Goal`, latest Checkpoint goal, recent Decision text 또는 chronological latest
record를 Project Purpose로 승격하지 않는다. Purpose가 기록되지 않았으면 빈 값과 gap을
정직하게 표시하며 최근 work Goal을 대신 보여 주지 않는다.

Work projection은 Goal Context identity를 `work_item_id`로 사용한다. 같은 identity의
Checkpoint를 하나의 history로 aggregate하고 그 그룹 안의 latest Checkpoint에서 state를
계산하며, explicitly work-scoped Decision과 Checkpoint-applied Decision을 연결한다. Work마다
title, state, Checkpoint/Decision identity, changed path/component, verification, next step과
open Question을 제공한다. Goal만 있고 Checkpoint가 없으면 `open`이다. Work association이
없는 Decision/Checkpoint는 `unresolved_work_grouping`에 record identity와 이유를 표시하며
chronology, equal text 또는 path overlap으로 임의 배치하지 않는다.

Recall/continuation, Project Understanding, 네 generated document와 Viewer Work grouping은
이 canonical identity를 그대로 사용한다. Git commit count, shared commit, HEAD 변경과
repository chronology는 grouping key가 아니며 stale repository evidence도 Work identity를
rewrite하지 않는다. Commit 없이 남긴 Checkpoint와 여러 commit을 거친 같은 Work의
Checkpoint는 같은 history이고, 같은 path 또는 나중의 combined commit을 공유한 distinct
Work는 별도 history다. Git evidence의 freshness/baseline/provenance는 계속 표시한다.

`ProjectProjection.repository_map`은 계속 repository-wide entity/relation inventory에서
고른 일반 Repository Map topology를 소유한다. 별도 `current_work_topology`는 같은 Analysis
Snapshot의 실제 entity/relation 중 latest meaningful Checkpoint path/identity, Goal Context와
active Decision scope에 grounded된 seed 및 bounded one-hop relation을 일반 Repository Map
presentation bound보다 먼저 선택한다. 이는 repository-wide 두 번째 map이나 새 topology
authority가 아니라 current-work 전용 bounded selection evidence다. `current_work_code`는 이
선택 결과의 entity locator와 canonical seed basis를 연결하고, `ProjectUnderstanding.architecture`가
이를 사용해 현재 작업 설명 surface를 소유한다.
Latest Checkpoint가 stable `work_item_id`를 가지면 latest meaningful Checkpoint basis는 같은
Work Item history 전체에서 읽는다. 따라서 later verification/resume Checkpoint에 새 changed
path가 없어도 earlier same-work Checkpoint의 path와 exact Checkpoint identity는 grounding에서
사라지지 않는다. Work association이 없는 latest Checkpoint는 그 record 하나만 사용하며
chronology나 path overlap으로 다른 Checkpoint를 합치지 않는다.
실제 Repository Intelligence relation이 그 seed끼리 연결하거나 seed에서 한 홉 떨어진
endpoint를 설명할 때만 관계와 이웃 component를 포함한다. Current-work seed가 하나도 없으면
generic Repository Map node를 대신 채우지 않고 bounded empty/gap 결과를 제공한다.

Current-work architecture의 각 component는 `selection_basis`에 changed path와 exact
Checkpoint identity, Decision identity, Goal Context identity 또는 grounded one-hop relation
identity/seed identity를 bounded provenance로 보존한다. 이 basis는 공개 scoring formula가
아니며 relevance 이유를 검사하고 Viewer에서 current-work 강조를 설명하기 위한 typed
근거다. Repository entity는 precise Source range가 없는 경우에도 portable area `locator`를
보존하여 path grounding을 잃지 않는다.

Architecture bound는 component를 먼저 자른 뒤 우연히 남은 endpoint 사이의 relation만
보존하지 않는다. 실제 Repository Intelligence relation과 그 양 endpoint를 하나의
deterministic selection으로 선택하고, current bound가 endpoint 둘과 relation 하나를
표현할 수 있으며 qualifying relation이 존재하면 최소 하나의 연결된 topology를
보존한다. Active Decision linkage, source-grounded component kind, connection structure와
stable identity를 relevance/tie-break basis로 사용할 수 있다. 선택된 relation의 양 endpoint는
항상 같은 bounded component set에 있으며 component/relation omission count를 각각 exact하게
보고한다. Target이 resolve되지 않은 실제 relation은 topology edge가 아니라 별도의 bounded
inspectable explanation evidence로 identity와 source endpoint를 보존할 수 있으며 target
component를 발명하지 않는다. 이 bounded subgraph는 repository-wide completeness를 뜻하지
않는다.

Current-work diagram은 선택된 grounded relation endpoint를 우선 보존한다. Component
topology는 relation이 없는 current-work seed를 축약된 node로 보여 줄 수 있지만,
request/data/control-flow diagram은 남는 용량을 disconnected generic component로 채우지
않는다. Qualifying grounded flow가 없으면 node/edge를 발명하는 대신 reduced diagram과
explicit gap을 제공한다.

`ProjectUnderstanding`의 local deterministic explanation은 verified canonical,
Structural Fact와 Semantic Result만 조합한 `deterministic_derived` presentation layer다.
각 item은 사용한 entity, relation, Decision, Source와 snapshot identity를 보존하고,
optional model/agent `generated_interpretation`과 합치지 않는다. 이 path는 background
provider를 요구하거나 새 topology를 만들지 않으며 bundled Viewer의 fixed English/Korean
locale만 실현한다. 그 밖의 requested-language generated body 성공은 host realization
계약을 계속 사용하고 local deterministic explanation으로 임의 충족했다고 표시하지 않는다.

### Work reading and selection

#### Independent question answer specifications

These specifications precede the selection/explanation replacement. The oracle is
the canonical field meaning and self-authored source material, never renderer
output. `fixtures/viewer-reading/answer-cases.json` supplies independent expected
claims. All questions use exact Project/Goal identity; equal titles, paths and Git
commits confer no association. Detail retains original text and revision evidence.

| Question | Required meaning and exact evidence | Time/scope rule | Forbidden claim / absent behavior | Placement |
| --- | --- | --- | --- | --- |
| What was reported? | Latest nonblank `Checkpoint.state_change`, its revision and Sources; purpose/effect from clear source material | Same Work, result observation time then identity; correction uses current revision | Blank/null later records cannot erase earlier result; reported change is not verified achievement; no result means no reported result | Ordinary explanation; quotation in evidence |
| What is the latest state? | `work_state` with exact Checkpoint revision/Sources | Latest same-Work observation; Goal-only derives Open | Cannot derive state from change text, verification, review or acceptance | Ordinary |
| What was verified? | Latest nonempty `verification` observation; individual fact state, Command Source and outcome | Independently selected; subsequent meaningful change makes coverage historical/unknown; no silent inheritance | No record differs from explicit NotRun, failure and historical pass; cannot infer coverage from filename or kind | Full evidence with historical warning and complete history |
| Was it reviewed / accepted? | Latest independent `user_review` / `user_acceptance` facts and their Source, including explicit reset to NotRequested | Latest same-Work observation per dimension | Review is not acceptance; accepted is not passed; absent Checkpoint is no observation | Full evidence; independent current facts and history |
| What next? | Latest Checkpoint `next_step` and exact revision/Sources | Latest observation, no fallback to obsolete earlier direction if blank | No recorded direction means missing next-step information | Full evidence; generated uncertainty stays in narrative |
| What is current/completed/remaining? | Complete canonical Work classification before category bounds; category total/displayed/omitted and completeness | State observation time for current/remaining, result time for outcomes, identity only as tie-break | Catalog page and unrelated completed Works cannot erase classification; unknown completeness is not zero | Shared read model; recent cards link to exact records |
| What does this Work mean? | Purpose, reported change, expected effect, verification limits and unresolved next step, each grounded in exact selected evidence | Current question/evidence revisions and language; interpretation remains derived | No invented feature for generic implementation-changed prose; excerpt/unavailable alone fails sufficient-source explanation | Ordinary answer with deeper grounding |

Null/blank history prefixes and later changes must be observed through Operations
and Viewer. Source-rich multilingual audit prose and independently reordered or
paraphrased cases test reading meaning, rather than lexical match with a fixture
key. A stale realization, generation/authorization failure, selection failure and
genuinely absent information are distinct outcomes.

The current experience requirements are [Reader experience design](reader-experience-design.md),
D-01–D-37 / AC-01–AC-35. One right-aligned navigation includes precisely Overview,
Repository explanation and Work. The brand is left;
read-only status belongs outside navigation and describes the actual surface.
Overview shows PROJECT OVERVIEW, the actual canonical Project name, canonical
Purpose or short absence, Recent Work and All Work. It has no duplicate repository
summary, RECENT WORK eyebrow or Project Decision list. Unassociated Decisions, administrative inspection and protected operations
remain available through existing CLI/MCP/Operations, outside Viewer.

Normal Work cards require a host-authored name and problem/actual-approach/outcome
synopsis, exact lifecycle and separate creation/latest-record event bases. No
renderer clipping or copied Goal supplies generated wording. Missing content is
explicitly incomplete; permitted original Goal/facts remain behind inspection.
A selected document connects the same Work's problem, mechanism, result, Decisions
and limits in reader order. Expected effect is distinct from observed result.
The original Goal, independent verification/review/acceptance and complete history
retain authority in native evidence disclosures. Reading never generates.

Each Source citation opens a claim-specific Source point beside the document on
wide screens and across the viewport on narrow screens. Its exact claim quotation,
Source identity, observed file coordinates and original bytes are preserved, with
truthful bounded/before-state notices and a return to the cited paragraph. Native
fragments provide script-free offline navigation; browsers without relational CSS
selectors retain the inline appendix. Offline publication contains the same page
components, selecting one screen at a time through fragments rather than stacking
all routes into Overview. Evidence remains available without a running Runtime.
Live pages add only a bundled presentation script for disclosure opening, origin
scroll/focus restoration, Escape and narrow-panel keyboard containment. The exact
script digest is the sole HTTP script grant. It performs no requests, persistence,
generation, retention renewal or domain-state writes. Interpretation language and
canonical/source authority are independent of UI locale. Repository explanation
CLI reads pass the selected fixed locale to deterministic facts while selecting
generated prose by its exact requested language. Locale changes neither
publication identity nor Source lifetime, and cannot supply a missing language.
An unavailable-publication notice is fixed UI text: its HTML language follows the
UI locale, including when the requested article language is absent. The request
and publication namespace retain the original language selector; a notice never
becomes an authored interpretation or acquires citations/provenance.
The current route/CLI/
snapshot contract is maintained in the [Viewer README](../../crates/volicord-viewer/README.md).

Shared projection selection has three meanings: `LatestWork` resolves the actual
Goal identity associated with the latest Checkpoint, or the newest Goal when no
Checkpoint exists; `ExactWork(ContextItemId)` validates an existing Goal
in the selected Project; `Repository` reads repository scope without selecting a
Work. Latest selection preserves an unassociated latest Checkpoint as unresolved,
never attaching it by chronology. An exact missing, forgotten, non-Goal or foreign
identity is not-found; malformed identity input is a distinct invalid-selection
error. Neither error falls back to LatestWork. These are read-side selectors, not
canonical entities, HTTP view names, approval states or persistence formats.

Exact selection precedes **every** display bound. The upstream canonical reader
must supply complete Project history; filtering a globally bounded timeline,
Resume Brief or parent Work list is insufficient. Resolve same-Work Checkpoints,
explicit WorkItem Decisions and Checkpoint-applied Decisions, Goal and Source
seeds, and actual snapshot topology before bounded presentation. Keep ProjectWide
and Unresolved scope labels even when a Checkpoint applies such a Decision. Do
not use an unrelated Decision or Goal as a topology seed. An explicitly selected
Work remains available separately from bounded lists. Goal-only Work is open and
readable; no code seeds produce an explicit code gap. Earlier changed paths remain
basis after a same-Work verification-only Checkpoint.

Derived reading records separate original text from display text and exact
record kind/identity/revision/field, Source, Repository and Analysis Snapshot
basis. Whole quotations, labeled excerpts and deterministic structured-fact
explanations are different representations. Excerpts report exact omitted UTF-8
bytes and characters and do not claim semantic comprehension. Missing interpretation produces an explicit unavailable answer and supported structured facts, never a fabricated result/rationale. Hash-like
substrings are preserved; a first sentence is not automatically a result.
User selection and rationale, agent recommendation and rationale, related code,
and implementation evidence remain independently inspectable. Missing user
rationale is not supplied by recommendation rationale. Original record language
is preserved; fixed English/Korean explanatory labels do not attest that quoted
source text was translated or that arbitrary requested-language realization ran.
Document NarrativeRealization is not a Work-summary realizer.

Work, verification, review and acceptance are independently sourced dimensions.
Each history observation retains its Checkpoint revision and Source basis; latest
state does not erase failed/rejected/unverified historical states. Earlier passed
verification is historical evidence and never silently covers later changes.
Ordinary shared Work answers distinguish independently selected current facts
(`VerificationState`, `UserReview`, `UserAcceptance`) from one optional
`HistoricalAdversity` fact. The latter summarizes counts of prior failed-verification
and rejected-acceptance observations, with exact per-dimension Checkpoint/revision
evidence keys. Exclude the selected observation for each dimension independently;
a later empty verification array does not turn the still-selected failure into
history. Counts refer to observations, not unique defects, test executions or
proof of recovery. No adverse prior observation means no historical summary.
Prior history does not assert a current blocker or independently prove resolution.
Current failures, rejections, unverified states, Source gaps and verification
coverage limitations remain ordinary, including compact Work cards.

Exact state arrays, event chronology, Unix-microsecond observation times,
Checkpoint identities/revisions and Source/outcome provenance remain unchanged in
`WorkReading.states` and CLI/MCP `selected_work.evidence.states`. Viewer live and
offline Work details expose every full observation in a closed native
`details.work-state-history[data-reading-role="audit-history"]` disclosure.
English/Korean labels carry equivalent ordinary meaning; audit preserves original
values. Shared ordinary answer text, including document and CLI consumers, contains
the concise history summary rather than repeated `AdverseObservation` event logs.
Classification uses exact structured state and independently selected observation
identity, never display-language prefixes. No new primary timestamp or time-format
contract is needed. Canonical selection, state transitions and evidence retention
are unchanged.
Availability, freshness, supersession, review-due and exact omissions remain
visible independently of prose shortening. All reads are mutation-free and may
use canonical-only remainder when analysis is unavailable. No GET analysis or
provider call, new Viewer store or canonical state is required.

Current shared Recall and four-document default behavior remain supported through
one projection implementation. The Viewer uses the same selector implementation.

### Implemented Work reading interfaces

`volicord-projections` exports `WorkSelector::{LatestWork, ExactWork(ContextItemId),
Repository}`, `WorkSelection { selector, work_item_id, basis }` and
`WorkSelectionBasis`. Exact parsing is `WorkSelector::exact(&str)` and accepts
exactly 32 ASCII hexadecimal digits. `WorkSelectionError::InvalidIdentity`
distinguishes malformed text from `WorkNotFound { project_id, work_item_id }`.
`build_project_projection(ProjectProjectionInputs)` now returns
`Result<ProjectProjection, WorkSelectionError>`; inputs include `selection`.
Latest resolves by `(recorded_at, identity)`, retains an unassociated latest
Checkpoint as `UnassociatedCheckpoint`, and uses `LatestGoal` only when no
Checkpoint exists. No available Goal gives `NoWork`. Exact basis retains Goal
revision; latest-Checkpoint basis retains Checkpoint identity and revision.

Local Operations exposes `project_projection_selected(project_id, WorkSelector)`
and `project_projection_selected_profiled`, the latter returning the projection
and existing `ProjectProjectionProfile`. Its error offers `work_selection_cause()`.
Existing `project_projection` and its profiled form use `LatestWork` through the
same implementation. Viewer adapters map their typed views to these selectors.

The Store reader supplies complete canonical Checkpoint history without a SQL
display limit. Operations validates the selection before analysis and Candidate
reads. Exact scope retains all same-Work Checkpoints, explicit WorkItem and
Checkpoint-applied Decisions, including superseded history, before Resume/list
bounds. Goal/source/path/component seeds select topology from the complete
selected Analysis Snapshot graph before graph bounds. Operations loads its
existing latest Analysis Snapshot per Project; this is not historical-snapshot
selection or an analysis refresh. Related code remains evidence of scope overlap,
not proof that a Decision was implemented.

`ProjectProjection` and `ProjectUnderstanding` expose `selection`, `selected_work`
and `selected_work_decisions` independently of bounded parent lists.
`ProjectProjection.work_overview` classifies the complete history before each
independent category bound (eight), ordered by relevant observation/result time
with Goal identity only as a tie-break. `WorkSection` retains complete/total/items/
omitted; no catalog page participates. `ProjectUnderstanding.work_overview` applies
its own tighter section bound while preserving totals. `WorkAnswers` selects
nonblank recorded result and its observation time, latest state, latest nonempty
verification, review and acceptance independently with exact Checkpoint revisions.
A subsequent nonblank change, changed path or changed Source is a conservative
verification coverage boundary. Blank state_change authoring is rejected by the
current canonical writer; null history is supported and does not erase a result.
The replaced renderer `changes.last()`/`states.last()` selections and the
Understanding ID-sorted paginated-catalog categorization are removed. History
vectors are evidence only.

`ProjectProjection.work_history` aggregates complete history before its list bound;
the selected Work's reading retains all its observations and quotations. Global
Checkpoint timeline presentation keeps the recent suffix with exact omissions.
Unassociated/unknown-Goal Checkpoints and unresolved Decisions are grouped from
complete canonical input before their own bound. Work code links retain exact
`CurrentWorkPathBasis { checkpoint_id, checkpoint_revision, path }` pairs, avoiding
invented combinations between path and Checkpoint lists.

`UnderstandingWork.reading: WorkReading` retains independently selected evidence
(`answers`), Goal, original changes, next step, state observations and code basis.
`ReadingText` is a quotation/evidence DTO with exact revision, field, Sources,
status, actor/observer and snapshot binding. Its optional 384-character excerpt is
used only for labeled quotation inspection and navigation; it does not supply an
ordinary result or rationale. The semantic-summary flag, redundant status text and
flattened historical verification/change vectors have been removed.

`work_answers` and `decision_answers` produce the sole shared `QuestionAnswers`
ordinary-reading contract: generated question-specific prose, deterministic facts,
availability/diagnostic and exact provenance. State labels use `FixedLocale`;
generated prose selects the exact requested language. Goal-only Open is derived,
no verification record differs from NotRun, failed/rejected observations stay visible,
and historical checks do not establish coverage of later changes. Decision user
rationale and agent recommendation remain separate; ordinary facts explicitly label
user choice, agent recommendation, declared consequences and Decision state; missing user rationale is never
supplied from recommendation. Declared Work/Project scope does not establish wider
applicability. Original text is explicit supporting evidence.

Overview categories, Work/Decision detail, offline snapshot, all four documents,
CLI status/decisions and MCP repository_understanding use these complete answers.
Their JSON has `answers` and separate `evidence`; human CLI prints answer paragraphs
and facts. CLI/MCP Recall uses the purpose-specific `reading_profile: resume`
representation below, selecting its ordinary state facts, independent name/summary
and recorded action from the same answer producer without embedding the full article.
Recall retains bounded typed Checkpoint evidence for host resumption. Its selected Work
uses the common LatestWork selector over complete canonical history: the latest
Checkpoint’s explicit Work association, or a latest Goal when no Checkpoint exists.
An unassociated/unknown latest Checkpoint never falls back to an older Work or prose.
The shared `QuestionAnswers::next_step_answer` selects the `RecordedNextStep` fact
(or the distinct `NextStepAvailability` gap), never generated `NextStep` prose or
`ExplanationAvailability`. Its `recorded_action` contains exact untruncated
`recorded_text`, Work identity, latest same-Work Checkpoint identity/revision/field,
Source identities and availability/freshness/snapshot status. The fact's evidence
key is `checkpoint:ID@REV:next_step`; it exists without generated provenance.
Ordinary reading labels this text as a recorded quotation in its original language;
fixed en/ko labels do not translate it. Recall's top-level `next_step` is the exact
`recorded_next_action().recorded_text`, or null when no action is recorded.
Current generated `NextStep` paragraphs remain separately labeled interpretations
with generated provenance and evidence keys. They never override the canonical
direction. Explanation repair stays in `ExplanationAvailability`.
Viewer next-step section headings explicitly identify host interpretation. Its empty
Overview direction notice states only that no Checkpoint next action is recorded;
this does not establish whether task instructions or further suggestions exist.
An observed task-file instruction retains Source-content authority, not an inferred
author or a fabricated Checkpoint action. No original explanation wording or binding
is rewritten by these display labels.

Blank/missing latest Checkpoint direction produces `NextStepAvailability`, without
inheriting an older action; Goal-only Work identifies the absence of a Checkpoint.
Missing selected Work yields no action. Unavailable/stale Source support remains
explicit historical support status alongside a surviving canonical recorded action,
not current repository proof. Forgotten canonical records are excluded upstream;
no quoted Source body or deleted action is reconstructed from generated content.
Corrupt, unsupported, absent and stale interpretations preserve this recorded fact
and their separate repair diagnostic. Freshness checks remain strict, including
punctuation-only canonical corrections. Whole-field transport omissions must carry
the typed byte-budget reason and enclosing field/identity scope; they cannot stand
in for the minimum Work identity, direction and basis in restart verification.
Code questions continue to use source-grounded entity/relation explanations and
real graph identities, without generated ownership or runtime-flow claims.
Documents tag sections Reading or Evidence; raw Checkpoint/Decision originals use
closed disclosure in Markdown/HTML. Generated answer text is never silently clipped
into a purported complete answer; total-size failure returns no publication artifact.
Snapshots include the union of the catalog and Overview Work targets from one
projection. Request-specific graph materialization and exact omission states remain.

### Shared explanation lifecycle

`prepare_explanation(CanonicalReadBasis, ExplanationSubject, language)` produces
`ExplanationPlan` for `work_outcome`, independently of document NarrativePlan.
`LocalOperations::{prepare_explanation, record_explanation,
delete_explanations}` expose the lifecycle. Public CLI entry points are
`work explain prepare`, `work explain record --input FILE`, and `work explain delete`;
prepare/record require `--work` and accept `--language` (default `en`); delete requires `--work`.
They use the usual explicit Project/runtime or bound-repository resolution.

Explicit Work summary production reviews the current state, next action and
language in its exact realization. The review records the current same-language
Work article publication when one exists. A later article edition requires
another comparison for complete handoff status. It leaves the independently
admitted summary readable. An opening summary can be reviewed before an article
exists. At final handoff review the summary after finalizing the article, then
read back both. Review metadata is an active-host attestation of the exact
material it reviewed. It grants no authority, changes no canonical record and
establishes no independent semantic verdict.

Preparation contains full selected result prose, Goal, next step, separately selected
state/verification/review/acceptance, historical observations, same-Work limits,
Project Purpose, canonical contradiction/supersession relations and immutable Source
observations. Each evidence key identifies record kind, identity, revision, field and
Sources; Source entries preserve snapshot, availability, freshness, actor and observer.
Current-host user-turn observation metadata contains only kind/host/session and
policy-withheld state; raw turn text is never copied into a payload Debug string.
Only independently selected canonical fields supply explanatory user facts.
Preparation also exposes `question_grounding`: the subject's permitted reader roles, each with exact
`required_any_evidence_keys`. Every authored unit needs nonempty prepared canonical
keys; a role with listed keys must include at least one of them. Roles are optional;
unsupported sections are omitted rather than filled with absence prose. The same selection drives validation:
Work purpose uses `goal`, reported change/effect uses `result` or same-Work `change:*`,
verification uses `verification`, and next step uses `next_step`. Without result or
verification, that question falls back to `goal` only to describe the request and
the explicitly unrecorded canonical state. Decision questions retain their own keys.
Optional limits still requires relevant prepared evidence. These relationships are
structural admission requirements, never automatic semantic support for arbitrary prose.

Canonical Work meaning and independently retrieved code/command evidence are separate.
Source citations supplement canonical keys and cannot replace them. Select further
relevant `course:*`, `change_scope:*`, `history:*` or `limits:*` evidence for the
actual assertion and chronology. Do not mechanically attach `goal` to technical
paragraphs. A Source-only technical paragraph has no faithful standalone representation
under this contract: integrate it with a genuinely supported canonical statement
explaining its Work relevance, or report that limitation. Do not fabricate a report,
verification or canonical key to admit it. Work advice belongs as qualified advice
within `next_step` or `limits`; `recommendation` is a Decision question only.
An unavailable Checkpoint action does not establish absent task instructions or
future work, and a Source path does not establish authorship. Host-level provider
authorization is outside canonical preparation; missing plan evidence establishes
neither authorization nor its absence. Task-file instructions do not supply consent.
The preparation is bounded at 131,072 bytes and fails rather than silently truncating
source material. Its SHA-256 fingerprints these inputs, scope, question, instructions
and exact language. Unrelated Work/catalog insertion does not change this basis.

Large historical Work fields use explicit lossless transport rather than repeating
their complete bodies in preparation. `history:*`, `course:*`, `change:*`,
`change_scope:*` and `limits:*` content above 1,024 compact-JSON UTF-8 bytes is a
`paged_canonical_evidence` reference carrying the exact byte length and SHA-256.
Every original evidence key, record identity/revision/field and Source list remains
in preparation; current selected facts remain inline. This is neither missing
evidence nor a semantic summary, and it removes no historical failures or limits.
Read complete fields with `work explain read-evidence` or the `read_evidence`
action of `work_explanation` / `decision_explanation`, joining exact `next_offset`
chunks and checking length/hash before interpretation. Each page contains at most
2,048 UTF-8 bytes. The plan fingerprint binds Project, subject, language and current
dependencies; a separate field fingerprint is mandatory for continuation. Changed
basis, mixed fields, invalid offsets and foreign requests fail explicitly.
These reads do not access observed Source bodies, author, create intents, mutate
canonical records, dispatch providers or renew retention. Fingerprints establish
byte identity, never prose truth or proof of host comprehension. Retained publication
metadata and its exact canonical validation remain unchanged; historical content
is not rewritten or decoded through a second stored format. The complete reference
manifest must still fit the unchanged preparation bound; unsupported shapes fail
before generation.

The current active host interprets this plan under its existing interaction authority.
There is no production deterministic free-prose engine: the audit-heavy source cases
showed that truthful first-384-character quotations do not answer the task, and the
canonical fields do not separately encode feature purpose or expected effect.
Inventing source-specific lexical rules would not generalize to the reordered variant
and independent export case. Deterministic selection and state explanations remain
appropriate for structured facts; explicit host realization supplies Work prose.

`ExplanationRealization` uses exact-current `volicord_explanation` version 6,
plan fingerprint, language, host/session and nullable agent/model provenance, and
question/text/evidence-key/citation units in reader-selected order. A document has
1..32 grounded units; heading and synopsis are optional singletons. Purpose,
reported change, expected effect, verification, next step and limits are optional
roles subject to their prepared grounding rules. Observation, comparison and
reading-point units require exact Source citations.
Recording recomputes the plan under the existing mutation lock, rejects stale/foreign
keys or mismatched language/version, and bounds the response at its prepared capacity,
at most 32,768 bytes. This
validates structure and grounding references, **not** prose entailment, translation
quality, model identity, authorship or implementation success. All generator identity
is `self_reported_not_independently_verified`; unknown model stays null.

The existing Privacy managed `CachedSummary` store retains disposable Derived content
under exact Project/subject/language purpose. `RetainedExplanation` preserves subject,
question, evidence revisions/fields/Sources, snapshot/status, conflicts, fingerprint,
recording time and generator status without duplicating original evidence text.
Canonical links cover every used record and Source. No canonical schema, Viewer
database, provider invocation, background opt-in or adoption authority is introduced.

#### Ordinary authorized host production

Ordinary Work handling includes explicit active-host production, under the actual
current interaction authority. `work_explanation produce` binds exact Project,
Work publication scope, requested language and reason (`initiation`, `progress`,
`boundary`, `refinement`). Name/summary are useful at initiation; meaningful
progress updates summary; switch/pause/completion prompts assessment of needed
articles, repository and applicable related Decision explanations. These are host
judgments about useful content, not per-turn/per-Checkpoint quotas. Goal and
Checkpoint responses advertise the follow-up without executing it or blocking Work.
Learning participation, Decisions and provider authority remain independent.

An explicitly authorized explanation-only request may investigate and publish
Derived reading for existing subjects while ordinary implementation remains
blocked. It requires no new Goal, Engineering Choice Discovery, Decision or
Checkpoint merely to author prose. It neither clears that blocker nor authorizes
repository implementation writes; existing evidence, retention and publication
guards still apply. Both SessionStart and MCP guidance must preserve this boundary.

When the Work article and summary are both unavailable, the live reader and
script-free export show the original recorded Goal alongside the Work heading.
The quotation retains its original wording and carries no publication identity or
translated-edition claim. It provides context while the Work awaits a choice or
reading publication, and does not change Work state or publication availability.

`produce` persists a content-minimal intent in the existing managed CachedSummary
store under `explanation-production:SUBJECT:LANGUAGE`, then returns an ordinary
request-local plan awaiting host interpretation. It invokes no model, collects no
Source and creates no prose. `status` is read-only; it distinguishes missing,
awaiting host, restart recovery, changed basis, failed, complete/current and an
unavailable publication. CLI Work/Decision/Workless Repository expose the same
`explain produce`, `production-status`, `production-fail` and guarded
`record --production-id` operations. Existing explicit prepare/generate/compose/
record remain available for deliberate authoring.

A changed preparation reports `basis_changed` without reusing its previous
production's diagram assessment as a current one. Preserve that original assessment;
explicit new production and a fresh assessment remain necessary before article
recording. Status and restart recovery must not fail merely because an intact old
assessment belongs to the prior preparation. Foreign/corrupt current assessments
and stale production IDs remain rejected.

Normal production skips an intact publication from the identical preparation,
without persistence, reauthoring or deadline renewal. Explicit refinement requests
another edition on the same basis. A pending/failed refinement remains incomplete
even if independently valid prior prose remains readable. Exact current insertion,
canonical dependencies, language and preparation determine recovery; article text
never supplies a new name. Failure is explicitly recorded by the host as a typed
cause, without private logs or inferred model execution. After restart, invoke
produce again and retrieve cited Sources in the new live request. Superseded
production IDs cannot record; checking intent and recording share the mutation
lock. Success is actual retained admission, not preparation, composition or a
claim of semantic quality. Reads, GET, canonical writes and composition never
start/retry generation, capture, transmit or renew retention.

The chosen seam resolves the former activation wording: “no automatic generation”
means no hidden server/read/write model dispatch, not omission of authorized
ordinary host authorship. The active host follows the explicit production handoff;
absence/failure remains incomplete content. This introduces no daemon, queue,
canonical entity or separate store. Requested languages are selected explicitly;
no universal bilingual regeneration or automatic provider authorization exists.

#### Independent Work progress publications

`WorkName` selects only the exact Goal statement/revision/Sources. `WorkSummary`
selects fields before article/history materialization, within the same Project/Work,
ordered by `(recorded_at, checkpoint_id)`. It never receives article prose, Decisions,
Project Purpose or complete chronological evidence as a substitute for progress.

| Key | Selection and exact field | Meaning / absence |
| --- | --- | --- |
| `goal` | Current Goal `statement` | Request, never achieved outcome |
| `result` | Latest nonblank `state_change` | Reported approach/result; later blanks do not erase it; absent remains unreported |
| `latest_state` | Latest Checkpoint `work_state` | Independent lifecycle, never inferred from checks; Goal-only is Open |
| `verification` | Latest nonempty `verification` | Individual recorded facts/outcomes and their own Sources; no command body needed |
| `verification_coverage` | Latest meaningful change after selected verification: `state_change,changed_paths,changed_source_basis` | Historical verification after change even with blank report; absence is no proof of coverage |
| `review`, `acceptance` | Latest Checkpoint `user_review`, `user_acceptance`, independently | Preserve explicit NotRequested reset and rejection; no inherited approval |
| `limits` | Latest Checkpoint `known_limits,non_goals` | Current qualifications, including empty replacement |
| `result_limits` | Selected report's `known_limits,non_goals`, when nonempty and distinct from latest | Do not drop the earlier report's qualifications when later progress is recorded |
| `next_step` | Latest Checkpoint `next_step` | Current direction; blank never falls back to an older direction |

Each key preserves exact record identity/revision/field and only that field's Source
basis. Verification coverage uses the shared reported-change predicate, including
changed paths or changed Sources; it does not infer execution or assertions from
paths. Selected revisions, content, field Sources and relevant conflicts/status enter
the summary fingerprint, even when a new Checkpoint has no report. A correction,
forgetting, material state/check/review/reset/limit/direction change requires explicit
fresh preparation and admission. Earlier unselected history and unrelated article
Sources do not become dependencies. The single synopsis must reference Goal and all
selected qualification keys. This establishes structural grounding, not prose truth;
authoring must keep material qualifications and the missing report meaningful.
Record-only facts survive disposal of uncited command/file bodies. Actual Source
citations independently retain all currentness, expiry, deletion and forgetting
consequences. Replacement is exact Project/Work/scope/language, with independent
name/summary/article validity. Reads and state changes never initiate generation.

#### Explanation byte contract

All dimensions are UTF-8 bytes, including JSON string escaping. Character count,
raw-file length and compact realization length are different measurements.

| Boundary | Inclusive limit | Measurement / action |
| --- | ---: | --- |
| Preparation | 131,072 | Complete compact `ExplanationPlan`, including its final fingerprint and retention budget; reject unrepresentable evidence before generation |
| Response | 56,320 maximum | Complete compact `ExplanationRealization`, including every Source/claim citation; actual admission uses the plan's `response_byte_capacity` |
| CLI / Dogfood input file | 65,536 | Raw JSON bytes, including formatting; compact-response validation still applies after parsing; remove whitespace for transport excess |
| Retained content / decoder | 164,864 | Complete compact `RetainedExplanation` in managed Derived `content`; same limit at record, Privacy body admission and explanation decoding; inspection preserves accepted bodies |
| Privacy short fields | 16,384 | Purpose, retention basis and unrelated existing short metadata retain their independent bounds |

The retained bound is 164,864 bytes independently of the response ceiling;
neither Privacy short fields nor Source body bounds expand. Citation metadata can
use available envelope space instead of displacing a short grounded explanation.
Preparation publishes mandatory
`retention_budget` with `response_byte_limit`, `retained_byte_limit`,
`metadata_byte_reserve` and `response_byte_capacity`. The reserve is measured by
serializing the same retained representation used for recording, subtracting the
serialized realization, with the longest possible signed i64 recording timestamp
(20 bytes). It includes the complete subject/question, evidence identity/revision/
field/Source lists, Source status, conflicts, JSON keys/escaping and recorder-assigned
identity limitation. Only original evidence bodies and Source `observation` are
excluded, as already required by retention; grounding is never pruned.

An admitted plan still guarantees the **full** 16,384-byte response. Its exact
capacity is `min(56,320, 164,864 - metadata_byte_reserve)`, so previously supported
metadata-heavy plans retain at least their guaranteed capacity without pruning
grounding. If required metadata plus the guaranteed response cannot fit,
preparation rejects the evidence shape
with measured/reserved and allowed sizes before requesting host generation. Metadata
alone exceeding the envelope is the same pre-generation insufficiency. Seek Product
support for an unrepresentable basis; repeated shorten-and-retry cannot repair it.
Record recomputes the current plan and budget under the mutation lock, validates the
exact fingerprint/language/grounding, then measures the actual complete envelope
before opening/writing storage. Size fit never admits a changed/stale plan.
Individual paragraphs keep the MCP limit of 16,384 characters on both CLI and MCP.
The budget is part of the **new-publication** preparation fingerprint. A changed
resource policy makes an older preparation ineligible for compose/record, without
invalidating an already admitted permitted publication. Reading selects the same
canonical dependencies through a request-owned `ExplanationBasis`, independently
of producer instructions, preparation JSON size and response reservations. It
compares the complete retained evidence identities/revisions/fields/Sources,
Source status, conflicts, subject/question and recorder statuses, then applies the
shared language, unit, claim-hash and diagram-seal validator. Operations separately
checks managed/latest identity, current authority and every Source dependency.
The original well-formed preparation hash remains unchanged provenance; it is not
recomputed from today's instructions or treated as cryptographic proof of an
unavailable original preimage. No old-policy numeric branch or conversion exists.
Canonical correction, forgetting, deletion, withdrawal and replacement still block
their affected content. Expired evidence bodies stay absent. New or repeated
publication requires explicit fresh preparation and current permitted evidence.
This read/admission separation was explicitly accepted on 2026-11-05 in
[open decisions](open-decisions.md#retained-reading-and-new-publication-admission--accepted-2026-11-05).
A caller preserving an actual host output must retain its original request, prose, Source selections
and failure, and disclose any purely mechanical fingerprint rebinding; that
rebinding is not another model invocation or semantic approval.

The earlier causal-reading correction reproduced a distinct retained-envelope constraint:
the complete English article with a guarded publication-failure path needs 39,450
response bytes, while its current 113,874-byte metadata reserve leaves only 33,582
under the former 147,456-byte bound. Shortening conditions or dropping permission/
lifecycle code would change the required explanation. The bounded correction adds
16 KiB to retained content (160 KiB total). A separately authored Korean Music Deck
variation grows prose 27.2% and the complete conditional-transmission claim 80.0%,
preserving distinct bindings and all original code, but needs 50,185 compact response
bytes against the previous 49,152. The response ceiling therefore adds 4 KiB (52 KiB
total). Preparation, input, per-Source/aggregate code, SVG and transport ceilings
remain unchanged. A metadata-heavy subject still uses its smaller exact remainder.
This also gives realistic wording/claim variation space; actual multilingual
publication and expanded-wording measurements must accompany boundary tests.
Privacy's managed body storage uses the same bound; its short fields, Source
permissions, retention and canonical authority do not expand. The budget changes
preparation fingerprints, so any new or repeated article/name/summary publication
requires explicit fresh preparation/composition/recording; existing permitted
publications retain independent readability. No stored
format revision, older decoder or automatic conversion is introduced. Earlier
144 KiB envelope and 48 KiB response measurements below remain historical, not
the current capacity policy.

The 2026-11-05 capacity correction follows preserved original refusals and actual
complete-wording controls. The original Korean Music Deck draft needs 53,871
response bytes; its untrimmed expansion needs 55,653, with prose +22.99% and a
critical explanation +55.97%. The Volicord expansion needs 50,741 response /
164,611 retained bytes, with prose +22.97% and a critical explanation +95.43%; its
113,874-byte metadata reserve previously limited the response to 49,966. The
response policy therefore adds 3 KiB (55 KiB total) and retained content adds
1 KiB (161 KiB total). All code, distinct claim bindings and diagram meaning remain.
Preparation, raw input, Source collection, code windows, public transport and
qualification ceilings remain unchanged. Exact current writer/decoder is still
format 9; existing permitted v9 publications retain their original identity,
meaning and preparation provenance. Historical capacities below are measurements,
not the current policy. Downstream resource, boundary and lifetime evidence is in
[the bounded-capacity report](../../validation/end-to-end/multi-repository/explanation-capacity.md).

The 40 KiB realization policy follows feedback-guided revisions of two independently
reviewed real-repository articles, needing 35,732 and 40,138 compact bytes for missing responsibilities
and claim bindings. Their 32 KiB refusals remain preserved. This is a resource-policy
change, not a larger preparation, retained envelope, Source copy, citation page,
HTTP or MCP transport grant. Source-first quality and cost must still be assessed
on each actual publication; fitting the new ceiling establishes no semantic pass.

An earlier ceiling was 48 KiB. The Source-first execution-location overview,
overlapping-sync scene, received-close effects and browser-request state view needed
42,501 English / 43,104 Korean compact bytes and was refused at 40 KiB. The distinct
claims retain their own bindings, including execution wiring, content/MAIN-world
mediation, waiter versus queue/request effects and conditional transmission. Shared
labels already select ordinary grounded units, and complete read transport already
interns identical Source bindings. Collapsing distinct claims or omitting those
conditions is not a size correction. An additional 8,192 bytes of response capacity
avoids a new durable dictionary format solely for this pressure; it changes neither
the 147,456-byte retained envelope nor preparation, input, Source, excerpt, SVG,
HTTP/MCP, node/edge or official qualification limits. Metadata-heavy plans still use
the exact smaller envelope remainder. Fresh preparation is mandatory. Focused actual
publication checks must preserve failed originals, measure storage/read/export costs
separately, and exercise at least 20% authored-text growth and 50% growth of a critical
explanation with its conditions and evidence intact. These probes are capacity
controls, not semantic or human approval.

Shared answers and Viewer use the same decoder. CLI `status`/`decisions` and local
Operations inspection expose full retained provenance. Existing bounded CLI/MCP Recall
surfaces keep their separate 56 KiB brief / 80 KiB structured / 256 KiB total transport
bounds and typed whole-field/suffix omissions; an omitted field is not complete
explanation evidence. Use full local status/decisions or Viewer evidence disclosure
for that subject/language. `RecordedNextStep` remains independently selected from
canonical facts. Four documents preserve full generated answer text and fail total
publication rather than clip it (Markdown 3 MiB, HTML 8 MiB). Viewer HTTP's 64 KiB
request-body bound applies to mutation requests, not explanation read responses.
Dogfood retains up to 32 MiB process stdout / 1 MiB stderr; private review body bounds
remain 1 MiB per selected stage / 32 MiB per projection with explicit incompleteness.
Those aggregate bounds are not new per-explanation storage/decoder limits.
`repository_understanding` uses full shared answers and section cardinality bounds.
A current Repository article, including the scoped article read, uses the complete
256 KiB MCP result bound without Recall-style field omissions. Over-bound reads
report measured size and exact local CLI/Viewer reading alternatives; preparation
or regeneration is not recovery for a retained document. External host capture
limits remain separately observable and cannot be inferred from local decode success.

Reads select the latest locally inserted envelope per publication subject/language and recompute
its basis; tied/rollback UTC and random IDs cannot select an older output. Publication
uses the same selection. `ExplanationReading` distinguishes Current, Stale, Missing
(no recording in the requested language), Deleted, Withheld (canonical forgetting
barrier), Unavailable, Unsupported and
Corrupt; only Current carries displayable prose. New/corrected/forgotten evidence,
changed Source status or conflict relations hide old prose. Missing generation is
distinct from missing result evidence and dependency failure. Privacy forgetting
barriers and managed deletion remove linked content; explicit delete removes all
languages/history of this Work and sanitizes local storage. Lost cache can be explicitly
regenerated from available evidence; GET/navigation/snapshot export never generate.
Generation/recording failures remain separate operation failures and preserve the prior
permitted output. An awaiting-host request is neither prose nor a completed generation.

`WorkReading.explanations` and `BriefDecision.explanations` use one store and decoder.
The CLI adds `decision explain prepare/record/delete --decision ID`; Work entry points
retain `--work ID`. Decision plans contain exact choice, separate user and recommendation
rationale, displayed consequences and declared scope/assumptions/triggers/review basis.
They require `user_rationale`, `recommendation`, `consequences` and `applicability`
paragraphs, including an honest missing-rationale answer. Work requires purpose,
reported change, expected effect, verification and next step. There is no old-format
reader, alias or second store; unsupported disposable derived content must be deleted
and regenerated. Recording and Current reads verify each publication's whole retained binding,
not only a response hash.

Document metadata version 10 and Viewer publication carry exact explanation provenance
and a current-build canonical read equality token. Operations verifies canonical basis
and current retained provenance immediately before atomic no-replace publication under
the mutation lock. Correction/forget or explicit cache deletion invalidates prepared
artifacts; newly served document generation also checks current bindings. A previously
exported offline copy remains under the user's control. No GET/export generates prose,
invokes a provider, or acquires new transmission authority.

The fresh fixture/public CLI/browser reproduction is maintained in
`rebuild/crates/volicord-viewer/README.md`. Fake test responses exercise lifecycle only;
fresh active-host Work and Decision recordings with independent claims in two languages
establish this implemented path, not human comprehension or gate qualification.

## 2. First project-scoped automatic Recall

새 agent session의 첫 `project-scoped` 요청에서는 bounded, read-only Recall을
자동으로 수행한다.

- Project identity와 current binding이 확인된 요청만 trigger가 된다.
- 단순 인사, unrelated conversation과 Project를 특정하지 않는 요청에는 실행하지
  않는다.
- 한 session의 first project-scoped trigger를 hidden canonical state transition으로
  기록하지 않는다.
- 사용자는 Recall이 사용됐다는 사실, 핵심 basis와 펼쳐볼 record/source path를 알 수
  있다.
- 매번 전체 Project history를 강제로 출력하지 않는다.

Automatic Recall은 user가 명시적으로 요청하는 later Recall을 막지 않는다. Trigger와
bounded selection의 구체적인 host wire/API는 이 문서가 선택하지 않는다.

## 3. Bounded read-only Resume Brief

`Resume Brief`는 Project를 계속하기 위한 최소한의 source-grounded projection이다.
Bounded는 content budget 안에서 중요한 basis를 선택하고 omission을 보고한다는
뜻이며 record를 truncate해 다른 의미로 바꾼다는 뜻이 아니다.

### Minimum meaning

Resume Brief는 최소 다음을 포함한다.

- **goal and why:** current goal, user value와 관련 Source/Context
- **behaviorally relevant user context:** authority, Question behavior, learning interruption 또는
  bounded work를 바꿀 수 있는 canonical Learning, Preference와 Constraint의 statement role,
  identity와 Source basis
- **active Decisions and rationale:** applicability가 맞는 Decision, chosen alternative identity,
  recommended alternative identity, user rationale, recommendation rationale, alternative별 expected
  consequence와 supersession state
- **current state and recent Checkpoint:** meaningful work state, recent change,
  verification, review/acceptance의 독립 상태
- **open Questions:** canonical identity/revision, current frontier/blocked distinction과
  what each answer unlocks
- **risks, assumptions and known limits:** statement role, Source basis와 review trigger
- **next meaningful step:** selected Work의 latest same-Work Checkpoint에 기록된 행동과
  identity/revision/Source basis; current generated interpretation과 explanation repair는 별도
- **sources, capability, freshness and omissions:** used Sources/snapshots, analysis
  capability/coverage, stale/unavailable/failed scope, omitted count와 reason

Brief는 사용자 판단, agent recommendation, observed fact, semantic result와 generated
interpretation을 구분한다. Source repository가 unavailable해도 goal, Decision과
Checkpoint를 제공하고 current code relation을 unavailable로 표시한다.

CLI와 interactive-host Recall은 같은 bounded Resume Brief의 minimum meaning을
전달한다. `goals`의 statement 목록에는 `goal_basis`의 identity/role/Source basis를
함께 제공하며, Decision rationale/review basis, Checkpoint의 verification·user review·
acceptance, Question frontier, risk/assumption, snapshot capability/coverage/freshness와
omission reason을 adapter에서 버리지 않는다. `used_sources` identity 목록의
`source_details`는 provenance와 availability/freshness를 제공하지만 raw user turn이나
repository body를 복제하지 않는다.

`reading_profile: resume`는 transport 용도 구분이며 canonical 또는 retained
explanation format이 아니다. Selected Work는 shared selector와 answer producer의
독립 name/summary, 현재 상태 fact와 canonical next action을 사용한다. Goal/result의
원문 인용과 정확한 revision/Source basis, independently selected verification/review/
acceptance observation, Checkpoint 목록과 한계를 유지한다. Decision은 canonical
선택지·예상 결과·선택/권고 identity·각각의 이유와 Source basis를 먼저 전달한다.
전체 Work/Decision article, 그 provenance와 전체 검증 이력을 Recall에 중복 복제하지
않고, subject/language가 고정된 `explanation_read` 및 정확한 canonical inspection
참조와 전체 `work verification` 조회를 제공한다. 현재가 아닌 설명의 본문이나
publication을 이 참조에서 되살리지 않는다. 검증 요약은 Checkpoint report 개수와
scope를 명시하며 test 개수, 해결 여부 또는 최신 변경의 coverage로 해석하지 않는다.
기존 full reader와 canonical history는 lossless 조회 책임을 유지한다.

독립 상태 observation은 해당 dimension만 전달한다. Work에는 work state와 Source
basis, verification에는 검증 상태와 Source identity, review/acceptance에는 각각의
상태와 Source identity를 둔다. 네 observation마다 다른 dimension이나 검증 원문을
반복하지 않는다. 각 observation은 정확한 Checkpoint identity/revision과 dimension
field의 offset 0 inspection을 유지한다. 검증 observation 아래의 각 fact는 같은 상위
inspection을 공유하고 해당 field 안의 원래 index를 유지한다. 선택된 Work의 evidence는
일반 detail field보다 우선하며 기존 Brief 및 Work 응답 상한을 지킨다.
검증 fact의 `outcome_recorded`는 원문의 존재만
나타내며 결과의 성공이나 해결을 뜻하지 않는다. 원문과 scoped run은 verification
field inspection 및 fact index로 lossless 복원한다. 이 분리는 selection이나 canonical
상태, 전체 이력 및 기존 byte budget을 변경하지 않는다.

인간용 Recall은 같은 shared fact의 독립 상태와 recorded action을 표시하고 전체
검증 조회 경로를 제공한다. 큰 generated article이나 반복 검증 report는 canonical
Decision 이유와 행동보다 먼저 budget을 소비할 수 없다. 비정상적으로 큰 canonical
field는 기존 whole-field omission과 inspection 계약을 그대로 따른다. Resume profile이
없거나 잘못된 참조·role·identity가 있는 응답을 정상적인 full answer로 추정하지 않는다.

### Bounded selection과 omission

Selection은 Project/scope relevance, active applicability, recency of meaningful
Checkpoint, open material Question와 declared risk를 사용할 수 있다. Access frequency는
ordering input이 될 수 있지만 Decision validity나 Question outcome을 바꾸지 않는다.

각 candidate item은 최소 `included` 또는 `omitted`로 판정되고 omission에는
budget, scope, superseded/history, unavailable basis 또는 user filter 같은 reason을
연결한다. Deterministic section bound로 생긴 omission은 omitted identity를
하나씩 projection에 복제하지 않고 bounded scope, exact omitted count와 reason을
하나의 stable report로 표현한다. 사용자와 agent view는 같은 input scope에
대해 같은 inclusion/omission basis와 count를 사용한다. 더 깊은 view는
authoritative input과 scope를 다시 읽어 omitted item을 펼칠 수 있지만 aggregated
report나 hidden memory를 identity authority로 사용하지 않는다.

동일한 input state, scope와 bound에서는 stable tie-breaker로 reproducible selection을
만든다. Ranking/model의 concrete algorithm은 V09 evidence 뒤의 implementation choice다.

### Host-facing serialized Recall budget

MCP Recall result는 complete machine-readable `structuredContent`와 짧은 `content` text
안내를 모두 포함해 **262,144 bytes (256 KiB)** 이하다. 전체 JSON을 text에 다시 복제하지
않는다. 관찰된 약 1 MiB host 경계나 더 작은 실제 capture 경계는 서로 다른 관찰이며,
이 ceiling이 모든 host/capture의 무손실을 보장하지 않는다. Shared CLI/MCP Resume Brief는 56 KiB,
Candidate Inspection의 compact learning resume는 15 KiB, workflow는 8 KiB를
사용하고 health/envelope를 포함한 structured payload는 80 KiB 이하다.
Envelope와 text 안내 비용도 이 상한에 포함된다. Text는 상태/구조화 결과 위치를 알리는
presentation이며 데이터의 대체 요약이나 success 근거가 아니다. 짧은 error message는 전체를
표시할 수 있지만 긴 message를 prefix로 자르지 않고 structured result에서 그대로 읽는다.
CLI의 shared brief와 MCP의 structured payload, existing whole-field omission/expansion basis는
동일하며 data, history, graph 또는 required authoring contract를 text 크기에 맞춰 줄이지 않는다.

동일 state에서는 identity/state/authority와 Goal, behavior Context, Decision,
Checkpoint/work/verification/review/acceptance, next action을 history와 repository
metadata보다 먼저 유지한다. 큰 object의 identity/state field를 먼저 보존하고
반복 array는 stable prefix 뒤 `transport_omission` report로 exact suffix count와
가능한 first omitted identity를 제공한다. 큰 field는 전체 field omission과 exact
JSON byte count를 제공한다. 문자열이나 record를 mid-value로 자르지 않는다.
이 report는 semantic item이나 complete authority가 아니며, enclosing Project/record/
Analysis identity와 field scope로 기존 canonical/candidate/repository inspection을
다시 읽는다. 비정상적으로 큰 현재 field도 의미를 추측한 축약문으로 대체하지 않는다.
CLI와 MCP는 같은 shared brief, omission과 expansion basis를 사용한다.

Naturalistic observer는 이 serializer contract의 exact whole-field byte marker,
same-object field-count marker와 stable array suffix marker를 구분한다. Field-count
marker는 같은 current DTO의 absent field와 일치하는 count만 설명하며 다른 ancestor나
sibling의 marker는 generated provenance의 subject omission 근거가 아니다. Present
Project/Work/subject, language, revision 또는 Source contradiction은 marker로 면제되지
않는다. 유효하게 생략된 subject와 결합된 grounding field는 marker 원문, field와 scope를
review evidence에 보존한 bounded indeterminate 관찰이다. 다른 visible grounding 검사는
계속 수행하며 omitted value를 prose나 later response/export에서 추론하지 않는다.
Generated prose adequacy는 계속 qualitative review다.


Learning resume는 Candidate Inspection의 content/forgetting boundary 안에 있는
전용 subprojection이다. Full `CandidateInspection`을 Recall에 복사하지 않는다.
Candidate/revision, Goal/baseline/discovery/review/dimension identity, current learning
state와 selected/delegated/skipped outcome, current response Source와 2,048-byte 이하의
whole current feedback만 노출한다. 더 큰 feedback은 전체 omission으로 표시한다.
Pending learning, newest observation, stable identity 순으로 최대 64개를 선택하고
count/byte omission과 withheld count를 구분한다. Full discovery graph, dimensions,
interaction review, alternative accounting, rounds와 executable artifacts는 기존
`candidate_inspect`/`learning_deliberation` detail 및 explicit Work Candidate Inspection
detail에만 남는다. 이 projection은
canonical Decision, permanent lesson 또는 새 learning authority를 만들지 않는다.

`candidate_inspect`와 `learning_deliberation` detail은 compact resume state와 별도로
`learning_explanation_basis`를 제공한다. 이 read-side basis는 problem, established facts,
actual alternatives와 technical consequences, affected code/design scope, Source/Analysis Snapshot,
selection outcome, latest rationale/feedback/recommendation과 remaining uncertainty를 보존한다.
Availability는 `available`, `degraded`, `unavailable` 중 하나이며 selection completion이나
workflow readiness에서 추론하지 않는다. Content forgetting/withholding은 explicit `unavailable`,
부분 grounding은 `degraded`이고, 어느 상태도 learning selection을 canonical authority 또는
generated interpretation으로 바꾸지 않는다. Host/agent는 이 material로 설명을 만들 수 있지만
projection은 arbitrary natural-language pedagogy의 품질을 보증하거나 score하지 않는다.

## 4. Projection purity와 no-mutation

Projection operation은 다음을 하지 않는다.

- Source, Question, Decision, Context Item 또는 Checkpoint create/correct/supersede/forget
- stale Source를 current로 갱신하거나 Decision `review_due`를 자동 resolve
- Inquiry frontier나 Question terminal outcome 변경
- Semantic Annotation을 canonical fact로 promotion
- access/omission을 user preference나 acceptance로 기록
- generated output을 preserved Source로 자동 채택

Projection은 disposable cache, layout, selection trace와 preview를 Derived State로
만들 수 있다. Operational observation이 필요해도 canonical mutation과 별도이며
projection result의 성공 조건이 아니다. Canonical correction, Checkpoint 생성 또는
adoption은 explicit intent와 Kernel operation을 사용하는 별도 command다.

여러 subsystem read 중 일부가 실패하면 available section과 omitted/failed section을
구분한다. Projection 실패를 repository work나 canonical transaction failure로
바꾸지 않는다.

## 5. User와 agent projection

User projection은 comprehension과 inspectability를, agent projection은 accurate
continuation에 필요한 structured depth를 우선할 수 있다. 차이는 표현과 depth에만
있다.

두 projection은 다음 basis를 공유한다.

- canonical identity, revision과 relation
- Source와 statement role/provenance
- Decision applicability, supersession와 revisit state
- Repository/Analysis Snapshot과 capability/coverage
- freshness, uncertainty, contradiction와 known limit
- inclusion/omission state, reason와 bounded count

Command Source는 human-readable label과 exit/termination을 ordinary presentation에 사용하고,
machine correlation이 필요한 audit detail에서는 Volicord-derived invocation fingerprint를
Source identity와 함께 표시할 수 있다. Projection, Viewer와 generated document는 raw exact
command invocation/argv를 읽거나 표시하지 않으며 label을 fingerprint 대신 비교하지 않는다.

Agent-only hidden summary를 user-visible record보다 높은 authority로 사용하지 않는다.
User view의 단순화가 uncertainty나 failed scope를 complete success로 바꾸지 않는다.

### Candidate Inspection projection contract

`Candidate Inspection`은 local Project context의 Session Candidate를 읽는 named,
read-only projection이다. Projections and Documents가 이 read projection을 소유하고
`domain-model.md`의 Candidate meaning/lifecycle과
`privacy-and-provider-boundary.md`의 collection/retention policy를 그대로 사용한다.
Read는 domain owner가 정의한 user-inspectable Candidate metadata와 applicable
collection, retention, deletion 및 privacy policy가 명시적으로 허용한 bounded Candidate
content로 제한된다. Full prompts, full tool arguments, full Source bodies, unlimited
stdout/stderr, provider-private payloads, expired/deleted content와 authorized Project/scope
밖의 content를 읽는 blanket authority가 아니다.

각 visible Candidate에 대해 최소 다음 attributes를 노출한다.

| Inspectable attribute | Projection obligation |
|---|---|
| `existence_and_identity` | Candidate가 현재 존재하는지와 local Project 안의 candidate identity |
| `candidate_kind` | observation, hypothesis, semantic claim, Engineering Choice Discovery, Materiality Review, Learning Deliberation, Question/Checkpoint candidate 또는 promotion proposal kind |
| `origin_and_provenance` | actor/subsystem/session과 Source/snapshot/command/host/provider basis |
| `collection_scope` | 이 Candidate를 수집한 Project/session/source/operation scope |
| `creation_or_observation_basis` | created/observed time과 bounded evidence/request basis |
| `retention_or_expiry_state` | retention policy, expiry basis와 cleaned state |
| `promotion_disposition` | pending/retained, promoted, dismissed 또는 expired/retention-cleaned 상태와 result basis |
| `scope_opt_out_state` | 해당 collection scope의 current opt-out state와 effective basis |

Engineering Choice Discovery에는 exact Goal/baseline, choice identity, credible alternatives,
consequences, affected scope와 Source basis를 bounded content로 표시할 수 있다. Materiality
Review에는 learning participation, choice-to-dimension mapping, authority disposition과 독립
learning-value state를 표시한다. Learning Deliberation에는 problem/facts/alternatives,
current ordered state, user response/rationale, 이후 agent feedback/recommendation과 terminal
result를 표시하되 canonical Question/Decision으로 label하지 않는다. 최초 user response 전
projection은 agent recommendation을 포함하지 않는다.

Candidate Inspection read는 Candidate를 promote, correct, dismiss, expire, delete 또는
reinterpret하지 않는다. Projection access/omission도 retention clock, promotion
authorization 또는 opt-out state를 바꾸지 않는다. Mutation은 각각의 explicit domain,
privacy 또는 lifecycle operation으로 분리한다.

Candidate source/body가 privacy boundary로 unavailable하거나 일부 Candidate read가
실패하면 available metadata와 affected scope를 `partial`/`degraded`로 표시한다.
Inspection failure는 projection degradation일 뿐 Candidate나 canonical record를
promote, delete, rewrite 또는 reinterpret하지 않는다. Direct scoped inspection이나
later retry path를 제공하되 hidden cache를 더 높은 authority로 사용하지 않는다.
Candidate dependency read 자체가 실패하면 `unavailable`, `unsupported`, `corrupt`,
`repair_required` 또는 `failed` 원인과 `candidate_inspection` affected scope를 안정적으로
보존하고, 안전한 canonical 및 repository section은 계속 제공한다. Candidate가 없다는
empty success는 current Candidate dependency를 성공적으로 읽은 경우에만 표시한다.
Canonical forgetting cleanup의 read barrier가 남아 있으면 usable Candidate metadata가
있더라도 projection은 `repair_required` degradation과 content omission을 함께 표시한다.

## 6. Decision–Context–Code map

`Decision–Context–Code map`은 다음 identity를 연결하는 read-only projection이다.

```text
Decision ──applies_to/assumes───────────────▶ declared scope / assumption Context
Decision rationale ──supported_by───────────▶ Source
    │                                             │
    └──declared path/component scope──────────────┤
                                                  ▼
                          Repository/Analysis Snapshot의 Code Entity / Relation
                                                  │
                                                  ▼
                                  relevant Checkpoint / open Question
```

Map은 최소 다음을 표현한다.

- Decision identity, active/superseded/review_due와 applicability scope
- rationale, assumption, risk, constraint와 known-limit Context identity
- supporting Source와 current availability/freshness
- snapshot-bound Code Entity/Relation과 capability/provenance class
- relevant Checkpoint와 open Question reference
- missing link, unsupported/failed area, uncertainty와 omission

Graph adjacency나 visual proximity는 causal fact가 아니다. Path scope가 Code Entity와
겹친다는 이유만으로 Decision이 구현됐다고 주장하지 않고, Agent Interpretation으로
추론한 architecture link를 Structural Fact처럼 표시하지 않는다. Layout과 graph
storage는 Derived State다.

### Diagram grounding

Component, dependency, request/data flow, Decision impact처럼 관계가 본질적인 설명은
관계와 흐름을 이해하는 데 필요한 flowchart/UML 도식을 제공해야 한다. 모든 문서에
같은 도식을 강제하지 않으며 채택 여부를 다시 묻지 않는다. Diagram topology의 각 node와 edge는 inspectable
Repository/Analysis Snapshot의 Code Entity/Relation, manifest/config/document relation 또는
canonical Decision/Context relation에 연결된다.

- Structural/Semantic Fact에서 온 topology와 Agent Interpretation인 label,
  grouping, emphasis와 narrative를 구분한다.
- Generated model은 source relation에 없는 component, dependency, call 또는 flow edge를
  설명을 자연스럽게 만들기 위해 발명하지 않는다.
- Inferred grouping이 유용하면 topology edge가 아닌 explicit interpretation layer로
  표시하고 Source, uncertainty와 known gap을 제공한다.
- Unsupported, unavailable, failed 또는 stale scope에서 없는 edge를 채우지 않고
  gap으로 보여 준다.

Semantic relationship reads preserve the exact resolved target or unresolved reason,
Source/range, Analysis/Repository Snapshot, producing semantic provenance, diagnostic,
freshness and uncertainty. Search and grounded explanation evidence expose target and
producer explicitly; Projection maps and MCP resolved/unresolved relationship reads retain
the same basis. An unresolved relationship has no Code Entity target and supplies no
confirmed diagram edge. Generated interpretations using that relation retain its uncertainty
and unresolved limitation. Superseded semantic producers remain historical/stale even when
source bytes match. Existing retained prose and authored Source-cited figures retain their
original publication identity and basis; renderer admission or a valid citation alone never
certifies symbol binding or claim entailment. No automatic generation occurs during reading.
Java anonymous receiver limitations follow this same path: unresolved calls retain their
exact occurrence and producer, with no asserted enclosing-class target or confirmed edge.
Analyzer `7` results remain inspectable as stale historical evidence after the `8` correction;
reading or renderer admission cannot silently repair or republish their target meaning.

## 7. Initial generated documents

첫 generated-document contract는 다음 네 유형을 포함한다.

### Project & Architecture Guide

Project goal, component와 boundary, repository structure, key flow, active architecture
Decisions, capability coverage와 known limits를 설명한다. Architecture claim마다 Source,
Structural/Semantic basis 또는 explicit inference marker가 필요하다.

### Decision Report

Question, displayed alternatives, Agent Recommendation, explicit user Decision/rationale,
applicability, assumptions, Source basis, expected consequence, revisit trigger와
supersession trail을 구분한다. Chosen alternative와 recommended alternative identity를 각각
보존하고 expected consequence는 해당 alternative에 연결한다. User rationale가 없으면
recommendation rationale로 채우지 않고 missing으로 표시한다.

Decision Report, Architecture Guide, Implementation Plan, Handoff / Resume은
같은 Decision 설명에서 본문과 근거를 가져온다. 각 문서는 표시할 Decision과
배치할 section을 선택한다. Decision Report는 영향 코드 연결에서 관측한
추가 불확실성도 보존한다.

### Implementation Plan

Current goal과 active Decisions에서 도출한 ordered work, affected path/component,
prerequisite, verification, risk, known limit와 next step을 제시한다. Projection은
계획을 작업 완료나 repository mutation으로 기록하지 않는다.

### Handoff / Resume Document

Resume Brief의 minimum meaning을 다른 agent/session/environment가 독립적으로 읽을 수
있는 형태로 제공한다. Recent Checkpoint, open Question/frontier basis, unfinished work,
verification state, omissions와 source availability를 포함한다.

Work 요약 뒤의 다음 행동 section에는 미완료 Work마다 해당 Work의 최신
Checkpoint에 기록된 원문을 인용한다. 선택한 미완료 Work를 먼저 표시하고,
같은 Work를 한 번만 포함한다. 각 인용의 근거에는 해당 Work와 정확한 Checkpoint
revision 및 Source가 연결된다. Checkpoint가 없거나 최신 Checkpoint에 다음 행동이
비어 있으면 그 상태를 표시한다. 문서 범위에서 생략된 미완료 Work 수를 표시한다.
완료된 Work의 당시 지시는 HTML의 접힌 Checkpoint timeline과 감사 JSON에서 읽을 수
있다. Markdown은 해당 문서에 포함된 기록 건수와 읽기 경로를 표시한다. 검증 전용
보고는 상세 이력에서 작업 상태 전이와 구분한다. Implementation
Plan은 선택한 미완료 Work의 기록된 방향을 같은 근거로 인용한다. 이 기록은
generated recommendation 및 작성할 계획과 구분된다.

문서 유형 이름은 template/renderer 선택이 아니며 사용자가 요청한 natural language를
인위적인 allowlist로 제한하지 않는다. Code identifier, path와 API name은 원문을
유지한다.

Requested-language 성공은 title, prose, explanation, option/trade-off, caption과
diagram label 중 번역 가능한 generated body가 요청 언어로 실제 실현된 경우다.
Identifier, path, quoted source와 API name은 원문을 유지할 수 있다. Connected model이
요청 언어를 실현하지 못하거나 실현 여부를 확인할 수 없으면 result와
affected generated section을 `unavailable` 또는 `degraded` actionable outcome으로
표시한다. Requested language 메타데이터, HTML `lang` 또는 fixed-string locale만
맞춘 영어 본문을 requested-language success로 표시하지 않는다.

Active-host realization은 `requested_language`가 plan의 exact request와 같고
`all_generated_prose_realized`가 true라는 host attestation을 요구한다. Projection은 이
attestation만으로 prose 품질이나 언어를 추측하지 않고, 검증된 section/claim text 전체에서
계산한 body fingerprint와 plan fingerprint를 `host_realized` state에 함께 보존한다. 따라서
attestation은 다른 body나 language request에 재사용할 수 없다. False/missing attestation은
heading이나 metadata가 번역돼 있어도 requested-language success가 아니다.

Production host interface는 이 경계를 두 단계로 표현한다. 첫 단계의
`NarrativePlan`은 requested language, exact document/section/claim identity와 순서,
Source/Decision/Analysis grounding, source body와 번역하면 안 되는 code/path term을
하나의 fingerprint에 bind한다. Active host/model은 두 번째 단계에서 그 exact
identity별 realized text와 generator/agent/model identity를 반환한다. Projection owner는
fingerprint, topology, field bound와 protected term을 검증하고 grounding은 host payload가
아니라 plan에서 복사한다. Mismatch나 extra/missing claim은 failed realization이고,
realizer가 없는 caller는 typed `unavailable`을 받으며 requested-language success
artifact를 publish하지 않는다. 이 interaction은 current-host authority이며 background
semantic-provider opt-in이나 transport를 사용하지 않는다.

`NarrativePlan`은 authoritative typed projection의 크기를 transport 상한으로 바꾸지
않는다. 반복 path/component/affected-area material은 안정적인 원래 순서에서 대표 항목을
선택하고 exact omitted item count와 item/per-item bound를 source text에 기록한다. Checkpoint처럼
구조가 있는 source는 goal, work/state change, verification, review/acceptance, remaining work,
next step의 별도 grounded claim으로 먼저 나눈다. 그래도 한 source claim이 크면 가능한 마지막
문장·줄 경계까지의 bounded semantic excerpt를 명시적으로 표시하고, 나머지는
`exact_source_utf8_bytes`, `exact_source_character_count`, full-source digest가 있는 bounded
remainder로 표시한다. 의미가 일부만 전달됐음을 숨기거나 digest-only placeholder로 전체
semantic content를 대체하지 않는다. 따라서 같은 크기의 다른 source claim도 같은 plan으로
오인하지 않는다. Full typed claim과 Source/Decision/Analysis grounding은 그대로 남는다.
Public realization field 4,096-byte contract를 늘리지 않고 host realization을 위한
headroom을 남기기 위해 plan `source_text`는 3,072 UTF-8 bytes 이하다. Protected code/path
term도 deterministic representative set만 plan에 포함하며 term/item bound 때문에 제외된
수는 exact하게 기록한다. 이 bound와 omission metadata는 plan fingerprint에 포함된다.

### Active-host realization provenance in campaign evidence

Work/Decision explanation evidence uses the existing CLI `work explain
prepare/record --work ID` and `decision explain prepare/record --decision ID`.
It is independent of document NarrativeRealization; same-language explanations
may also require the authorized current host. Campaign collection retains the
before-generation shared answer, exact Product plan, submitted response, Product
record receipt and after-generation shared answer as separate immutable artifacts.
Project, subject, language, executable, revisions, Source/snapshot basis, times and
raw call/turn locators remain bound. A later generation never rewrites a measured
absent/stale/current answer. Steward generation is explicitly post-session and
does not establish earlier use, adoption or user experience. Explanation observation order is an append-only, hash-bound predecessor relation
within exact campaign candidate/executable, raw inputs, journey/Project, subject kind/identity,
requested language and evidence purpose. Each attempted Product preparation is declared
before invocation; IDs, file ordering and timestamps do not select publication. Every retained
completed lifecycle is validated against its own original plan, response, receipt and current-at-recording
readback. The unique chain tip is selected for final publication and alone must match a fresh
Product plan and the currently returned realization. Earlier completions remain historical without
rewriting their bytes or original current state. Repeated preparation on an unchanged basis still
creates a new publication obligation. Pending/failed preparation, failed recording and unrecorded
responses block readiness; no abandonment or success-fallback operation exists. A later success
cannot erase an earlier unresolved obligation. Document preparation freezes the selection; final
collection rechecks the same readiness and selection. Complete requested
explanation lifecycles before document realization and final document/Viewer
capture; no per-session generation quota applies. Model/host claims remain
self-reported or unknown; a record receipt proves local retention and structural
linkage, not authorship, translation quality or semantic adequacy.

Naturalistic identity observation distinguishes an empty Project, a new Goal/Work without a
meaningful Checkpoint, a Work with a Checkpoint, and an existing-Work resume. Project
initialization and observation-time record receipts establish these states independently
of the answer. Supported null Work/Checkpoint values are absence, rather than identity
contradictions. Unproved lifecycle/temporal state stays indeterminate; a later export cannot
make a future Work mandatory at an earlier read. Independently expected resume identity,
present wrong Project/Work/Goal/Checkpoint and conflicting visible Source evidence remain
hard findings. These observer rules do not change Product serialization or Work selection.

Naturalistic observation-time `LatestWork` follows the Product selector: the latest
applicable, independently ordered Checkpoint selects its associated Work; only established
Project-wide Checkpoint absence permits the newest Goal fallback. A new Goal without its
own Checkpoint does not prove Project-wide absence or override another Work's Checkpoint.
Missing request/publication chronology or prior-state coverage leaves selector expectation
unknown. Retained initialization, Goal and Checkpoint receipt coordinates establish the
basis; later final exports only corroborate exact immutable records. The basis retains
`latest_checkpoint`, `latest_goal`, `empty_project` or `unknown` separately from the
independently bound resume Work. Resume contradictions and known Checkpoint existence
remain checkable even when the latest selector is unknown.

Naturalistic Recall evidence checks Goal grounding at each observed read, using prior successful
creation/correction receipts and supported capture relationships rather than the first creation or
latest export for every read. Successful CAS correction advances the same identity's revision while
preserving original Goal Sources; its user authorization Source is separate. Failed/replayed/later
operations cannot manufacture a new historical basis. Missing or overlapping temporal evidence is
scoped indeterminate evidence; independent identity/action/typed-grounding contradictions remain
hard findings. Request/completion coordinates and completed handoff/fresh resolution/capture bounds
support temporal conclusions without certifying Source freshness, semantic equivalence or prose truth.
The global Goal list is bounded separately from selected Work. An exact `context_goal`/`bound`
omission for that Goal permits checking its selected-Work Goal reading basis against independently
witnessed identity, revision and supporting Sources. Missing selected basis stays indeterminate;
generic/foreign omission reports, duplicates and visible scope or grounding contradictions cannot
excuse an identity failure.

Phase 8 recorder는 preparation의 candidate/local MCP executable binding과 realizer의
identity claim을 구분한다. Verified preparation은 exact plan/route의 local evidence일 뿐
active-host authorship 또는 exact model identity의 attestation이 아니다. 현재 control path가
독립 검증하지 못하는 host/agent/model/session/runtime은 `self_reported` 또는 `unknown`으로 immutable하게
기록하고, 기존 Product generator metadata에도 unverified 상태를 명시한다. Arbitrary
non-empty model string이나 환경의 session ID만으로 verified model provenance를 만들지 않는다.
Unknown exact identity는 language failure가 아니다. Fingerprint, topology, protected-term,
field/language attestation 검사는 유지하며 provenance 검증이 prose quality classifier가 되지 않는다.
이 local MCP route hash는 campaign preparation의 닫힌 candidate-artifact binding에 있는
`volicord-mcp` hash와 동일해야 한다. Plan preparation, immutable realization record와 final
generation은 MCP 사용 전후에 그 binding을 다시 검증하며 같은 path의 replacement를 realized
document evidence로 publish하지 않는다.
Codex의 maintained rollout이 `session_meta` source/originator/session과 일관된
`turn_context.model`을 제공하면 mutable draft는 exact rollout SHA-256에 bound된
`runtime_observed` host/agent/model/session/runtime claim으로 갱신할 수 있다. Session은 rollout의
session identity를, runtime은 host-recorded Codex CLI version을 보존하며 generic model string과
합쳐 쓰지 않는다. Recorder는 preflight와 record
때 같은 rollout bytes를 다시 확인한다. 이 state는 host-recorded runtime observation이며
authorship attestation이 아니므로 Product metadata도 그 한계를 표시한다. Runtime observation과
충돌하는 self-report는 거부하고, exact metadata가 없으면 `unknown` 또는 명시적
`self_reported`를 유지한다. Model value에는 이름 allowlist를 적용하지 않는다.
Preparation은 plan별 bounded progress와 final publication 완료를 stderr의 machine-readable
event로 보고한다. 별도 read-only state inspection은 `not_prepared`, published preparation,
partially recorded와 fully recorded를 구분한다. Caller가 final publication 뒤 중단됐으면
inspection 결과에서 기존 draft의 validate/record로 계속하며 immutable preparation을 다시
publish하지 않는다. Publication 도중 불완전한 artifact 조합은 `repair_required`로 fail closed하고
완료된 publication으로 추정하지 않는다.

## 8. Grounding metadata

각 generated draft, preview와 export는 최소 다음 grounding을 가진다.

- Project identity
- generation time과 generator/agent/model identity
- canonical read revision 또는 동등한 generation basis
- Repository Snapshot과 사용한 Analysis Snapshot
- included Decision identities/revisions와 applicability state
- used Source identities와 availability/freshness
- capability별 language/area coverage
- excluded, unsupported, unavailable, partial, failed와 stale scope
- known gaps, uncertainty와 explicit inference marker
- bounded scope별 exact omitted record/source count, reason와 user-specified scope
- output document type, language와 requested destination basis

Metadata는 claim마다 필요한 direct Source reference를 대체하지 않는다. Core claim은
어떤 Source/Decision/analysis basis에서 왔는지 추적할 수 있어야 한다. Snapshot이나
Decision이 바뀌면 existing document를 current로 가장하지 않고 stale/review
projection으로 표시한다.

사람이 읽는 기본 경로는 문서 목적에 맞는 Goal, current Decision과 consequence,
work/verification state, open material Question 또는 blocker, next meaningful step과 material
gap을 먼저 제시한다. Opaque identity, hash, snapshot identity, 전체 capability inventory와 claim별 direct
basis는 구조화된 `GeneratedDocument.metadata`와 `GeneratedDocument.body`에 유지한다.
Markdown의 감사 부록은 게시, Source 상태, 주장별 근거의 요약 수치와 범위·제약 정보를 보여 준다.
HTML은 상세 claim과 게시 근거를 기본 closed audit disclosure에 둔다. 본문 단순화는 typed grounding을 삭제하거나 failed,
unavailable, partial, stale, known-limit와 omission을 숨기는 근거가 아니다.

네 initial document는 stable Work identity에 연결된 bounded work summary를 공통으로
제공한다. Decision Report는 현재 결정과 결과를, Implementation Plan은 작업 순서를,
Handoff / Resume은 남은 방향과 질문을 공통 Work 본문보다 앞에 둔다.
Current/open/paused Work를 completed Work보다 먼저 둔다. 각 Work의 상태, 별도로
승인된 요약, 작업 설명에서 보고된 변경의 발췌 또는 기록된 결과 중 하나를 제공한다.
범위가 지정된 영향 경로와 검증 보고 수를 간략하게 제공한다.
이전 검증의 이후 변경 적용 여부와 기록된 사용자 검토·수락 상태는 각각 유지한다.
결정 보고서에는 관련 결정 수를 포함한다. 다음 단계는 구현 계획과 인계의
전용 섹션에 둔다. 전체 글과 검증 원문은 Project Viewer의 Work와 정확한 작업 식별자가
있는 감사 자료에서 확인한다. 선택된 작업의 코드 인용은 요약에 인용 본문을 싣지 않아도
감사 자료에 Source 식별자와 검증된 availability 및 freshness를 유지한다. 전체 작업 설명
게시본의 정확한 식별자도 감사 자료에 유지하며, 게시본의 삭제·근거 변경은 문서 게시 전에
같은 읽기 보존 조건으로 재확인한다.
Handoff / Resume의 Work 본문은 요청 언어에 정확히 일치하는 현재 Work 게시의 검증 한계를
보여 준다. 해당 설명이 없고 Checkpoint 한계가 기록되어 있으면 이 언어에서의 설명 가용성을
밝힌다. 원문은 Checkpoint와 revision에 연결된 별도 펼침 항목에 보존한다. 작업별 학습 조회는
해당 Project와 Work Goal로 제한한 Recall 요청을 제공한다. Recall에서 제공하는 revision과
Candidate 참조를 사용해 선택과 이유, 현재 함의를 확인한다. 문서에는 Candidate 내용을 복사하지 않는다.
Project & Architecture Guide의 current-work architecture 본문은 arbitrary repository inventory를
나열하지 않고 `ProjectUnderstanding`의 source-grounded deterministic explanation을 사용하며,
optional generated interpretation은 별도 claim class로 유지한다. Capability gap 본문은 coverage
요약과 우선순위가 높은 gap/issue 및 exact omission을 bounded하게 보여 주고, 전체 capability별
상태와 provenance는 typed grounding sidecar에 남긴다.

Current Decision으로 originating Question이 terminally answered/delegated된 경우, 그
Question을 열어 두었던 choice ambiguity는 current unresolved uncertainty로 표시하지 않는다.
그 ambiguity는 Decision의 historical displayed basis로 audit에서 inspect 가능하게 유지하고,
current assumption, revisit trigger, applicability review와 genuinely unresolved Question은
계속 본문에 표시한다. Decision revision에 보존된 known limit에는 결정 당시 기록이라는
표시를 붙인다. 최신 Work 검증 및 현재 적용 검토의 판단 근거는 별도로 표시한다.

## 9. Draft, preview, correction과 review

Generated output의 기본 lifecycle은 다음과 같다.

```text
source-grounded generated draft
→ read-only preview/export candidate
→ user/agent correction or review annotation
→ optional regenerated/reviewed draft
→ explicit adoption request
```

- `generated draft`와 preview는 Derived State다.
- Preview/render failure는 draft Source basis나 canonical records를 변경하지 않는다.
- User correction은 generated wording/selection에 대한 review input이며 underlying
  Decision/Context/Source를 자동 correction하지 않는다.
- Underlying canonical 오류를 발견하면 별도의 explicit canonical correction,
  supersession 또는 forgetting operation으로 route한다.
- Agent review/recommendation은 user review/acceptance와 구분한다.
- Regeneration은 prior user correction과 review basis를 조용히 버리거나 underlying
  provenance를 rewrite하지 않는다.

Generated draft가 file로 export됐다는 사실만으로 preserved Source가 되지 않는다.
Product Repository write는 user가 exact destination을 지정한 경우에만 수행하고,
publication 결과와 document adoption은 별도 사실로 남긴다.

## 10. Explicit adoption과 preserved Source boundary

Generated 또는 user-edited document를 장기 basis로 보존하려면 explicit adoption
intent와 Canonical Context Kernel operation이 필요하다.

Adoption은 최소 다음을 확인한다.

- adopted artifact/document identity와 exact revision/content basis
- adopting current-host user Source와 intent
- origin generated draft와 grounding metadata
- user/agent edits, review status와 editor provenance
- document가 support하거나 제안하는 canonical target/scope
- known stale source, gaps, uncertainty와 exclusions

성공한 adoption은 artifact를 preserved `Source`로 만들거나 별도의 explicit Context
promotion basis로 사용할 수 있다. Adoption은 다음을 하지 않는다.

- generated claims를 observed fact로 변환
- included Decision을 rewrite/supersede
- original repository Source를 document로 대체
- user-edited text를 original agent/model output으로 표시
- document acceptance를 implementation completion이나 user Decision으로 일반화

Adopted document와 underlying Sources는 각각 identity/provenance를 유지한다. Generated
explanation/draft는 사용한 Source 또는 canonical basis를 향해 `derived_from`하고,
adopted statement-bearing Source나 Context는 supporting Source를 향해 `supported_by`한다.
Document 수정이 semantic meaning을 바꾸면 adopted Source의 새 revision/adoption 의미를
명시하며 원래 Source basis를 조용히 rewrite하지 않는다.

## 11. Portable output format boundary

- Markdown은 네 initial document의 portable default다.
- Self-contained HTML은 preview 또는 공유/export 형식이다.
- HTML은 필요한 presentation asset을 자체 포함하고 external runtime dependency를
  강제하지 않는다.
- Markdown과 HTML은 같은 grounding metadata, identity, omission과 uncertainty basis를
  보존한다.
- Generated-content language request는 allowlist 없는 사용자 지시로 그대로 보존하고,
  HTML `lang` syntax metadata와 분리한다. `lang`은 보수적으로 검증·정규화한 language
  tag만 사용하며 요청을 tag로 표현할 수 없으면 bundled fixed locale의 안전한 `en` 또는
  `ko` fallback을 쓴다. Fallback은 generated-content language request를 변경하지 않는다.
- Syntax metadata fallback은 generated body 언어 fallback 허가가 아니다. Body
  realization이 불가능하면 명시적 `unavailable`/`degraded` outcome을 내고
  requested-language success artifact를 생성하지 않는다.
- Markdown/HTML renderer는 claim, diagnostic, name과 metadata의 각 동적 field에
  deterministic UTF-8 byte policy를 적용한다. Ordinary answer text는 complete하게 렌더링하고 total byte limit을 넘으면
  publication artifact 생성 전체를 실패시킨다. Audit-only metadata/diagnostic field는 전체 text 대신 exact omission marker를
  사용할 수 있다.
- Section별 claim 수, rendered metadata item 수와 per-field bound를 함께 적용해 output
  format별 deterministic total byte contract를 만든다. 이 contract는 authoritative typed
  projection이나 repository 전체 크기의 상한이 아니며, 더 깊은 inspection은 source
  projection을 다시 읽는다.
- Markdown 본문에는 opaque claim/source/Decision/analysis identity를 claim마다 interleave하지
  않는다. 감사 부록에는 범위가 제한된 요약과 문서의 생성기·에이전트·모델 출처를 표시한다.
  호스트 작성 Markdown은 계획과 본문 fingerprint를 포함하며, 같은 두 fingerprint의
  HTML을 찾아 접힌 감사 부록에서 상세 근거를 확인할 수 있다.
- `volicord document export KIND --with-audit --output ABSOLUTE_NEW_DIRECTORY`는 Markdown과
  `audit.json`을 같은 admitted document에서 얻어 한 디렉터리로 게시한다. JSON에는 문서 이름,
  정확한 UTF-8 바이트 수와 SHA-256, 생성 식별 정보, 주장별 근거와 적용 가능한 게시 출처가
  들어 있다. 분석 범위와 진단은 capability 상태, 우선 확인할 제약과 정확한 건수로 제공한다.
  문서가 인용한 근거는 출처와 범위까지 보존한다. 두 파일을 내부 임시 디렉터리에서 동기화한 뒤 대상 이름으로 원자적으로 게시하며
  이미 존재하는 대상은 보존한다. 단일 파일 내보내기와 동일한 canonical 및 게시 근거 검사를
  거친다. 감사 JSON은 내보내기 당시의 근거를 담은 오프라인 자료다.
- PDF와 DOCX는 initial required output이 아니다.

Portable document reading places each complete linear diagram at its admitted
caption before later prose and supporting facts. It preserves explicit node names
and identifiers, directed endpoints, kinds, guards, state owner and sequence/parallel
group meaning without exposing internal diagram/node/edge IDs as primary prose.
Those inspection coordinates remain in the unchanged structured publication and
its provenance, and in the existing full CLI inspection text. Generated-document
claims select the readable representation explicitly; inspection text must still
include the complete diagram alternative with exact node/edge/message identities.
Markdown uses explicit row breaks; HTML preserves whitespace and
wraps long names. This is the document's labelled linear reading, distinct from
the Viewer's graphical layout. It changes no diagram admission, stored meaning,
Source scope, metadata shape or adoption authority.

Local Viewer는 필요한 current Project explanation projection과 bounded admitted Sources의 human-first
hierarchy를 하나의 self-contained read-only HTML snapshot으로 user-specified local
destination에 publish할 수 있다. 이 Viewer snapshot은 네 generated document를 대체하거나
그 metadata/adoption lifecycle을 공유하는 artifact가 아니다. Snapshot은 live listener,
mutation/Guarded/document-export form, authenticity token, live endpoint, JavaScript 또는
external runtime asset을 포함하지 않으며 생성 뒤 Runtime 없이 읽을 수 있다. Project,
canonical revision, Repository/Analysis Snapshot, generation time, degradation과 omission
basis는 ordinary reading path를 방해하지 않는 closed audit disclosure에서 inspect할 수 있다.
Snapshot 생성과 local publication은 background provider opt-in이나 external sharing/upload가
아니며 자동 network transmission을 수행하지 않는다.

Production Viewer의 first reading section은 `ProjectUnderstanding`의 Project Purpose,
completed/current/remaining work, next step, active Decision rationale와 affected code,
open material Question, risk/limit, architecture, interpretation과 evidence를 이 순서의
human explanation으로 구성한다. Verified canonical/structural/semantic layer와 generated
interpretation layer는 `data-statement-role`과 서로 다른 visual treatment로 구분한다.
Component/dependency와 flow figure는 self-contained accessible inline SVG이며 각 node는
Repository Intelligence entity, 각 edge는 resolved relation identity와 endpoint를
`data-entity-id`/`data-relation-id`로 보존한다. Narrative realization은 이 topology를
추가·삭제할 수 없다. Raw canonical rows, opaque identity와 exhaustive relation audit은
CLI/MCP/Operations 또는 맥락에 필요한 closed evidence disclosure에 남는다.

이 계약은 Markdown dialect, HTML renderer, template engine, CSS, sanitizer, viewer
framework 또는 conversion library를 선택하지 않는다. Output format은 canonical
portable-context bundle format이나 storage schema가 아니다.

## 12. Freshness, failure와 omission

Projection은 input별 current state를 보존한다.

- stale Source/analysis를 current evidence로 표시하지 않는다.
- unavailable repository에서는 canonical-only section을 계속 제공하고 code section의
  unavailable basis를 표시한다.
- 분석 cache가 corrupt, unsupported 또는 unreadable이면 safe canonical-only projection을
  유지하고 `derived_analysis` failure/omission과 실제 supported repair action을 표시한다.
  Read는 cache를 삭제하거나 재생성하지 않으며, 이전 cache를 current로 대신 사용하지 않는다.
- partial/failed analyzer area는 coverage와 omitted claim scope를 함께 표시한다.
- superseded Decision은 current recommendation에 섞지 않되 history omission 또는
  explicit trail로 inspect 가능하게 한다.
- provider 부재/실패는 provider-backed annotation을 degrade할 뿐 local/canonical
  projection 전체를 막지 않는다.
- rendering/export 실패는 generated draft나 canonical source mutation으로 보고하지
  않는다.

Projection이 source gap을 발견하면 Question/Context/Checkpoint Candidate를 제안할 수
있지만 read operation 안에서 promotion하거나 frontier를 변경하지 않는다.

## 13. Later-validation hooks

### V06 — Source-grounded documents

V06은 single-language, polyglot와 partial/failed analyzer fixture에서 다음을 검증해야
한다.

- 네 initial document의 required meaning과 grounding metadata
- architecture claim의 Source 또는 explicit inference marker
- Structural Fact, Semantic Result와 Agent Interpretation 분리
- included active/superseded Decision completeness와 applicability
- coverage/known gap/uncertainty/omission visibility
- generated draft/preview의 canonical no-mutation property
- explicit adoption 전후 Source identity와 provenance boundary
- Markdown portability와 self-contained HTML equivalence
- user-specified destination이 없을 때 Product Repository write 부재
- requested-language generated body의 실제 실현 또는 explicit
  `unavailable`/`degraded` outcome; metadata-only language match는 성공으로 취급하지 않음
- Project Understanding의 completed/current/remaining work, next step, Decision rationale,
  affected code, architecture/flow, evidence, gap, freshness와 uncertainty가 human-first
  body에 있고 audit detail은 더 깊은 inspection으로 남음
- Diagram node/edge topology가 inspectable repository/Decision relation에서 오고
  generated interpretation이 relation을 발명하지 않는 성질

### V09 — Recall과 Checkpoint 정확성

V09는 다음을 검증해야 한다.

- unrelated greeting과 first project-scoped trigger 구분
- bounded Resume Brief의 goal/rationale/state/open Question/risk/next-step recovery
- deterministic selection, scope별 exact omitted count/reason과 authoritative expansion basis
- user/agent projection의 identity/source/freshness/uncertainty/supersession/omission 일치
- Recall no-mutation property와 Checkpoint non-frontier authority
- stale Source, superseded Decision, unrelated dirty change와 verification state 표현
- Candidate promotion authorization/disposition과 Candidate Inspection의 existence, kind,
  provenance, collection scope, retention/expiry, opt-out 및 no-mutation behavior

### V11 — Combined journey

V11은 Volicord, single-language와 polyglot repository에서 다음을 결합 검증해야 한다.

- fresh session automatic Recall로 실제 작업 재개
- Decision–Context–Code map의 source/capability honesty
- four documents가 다른 agent의 handoff와 user comprehension에 충분함
- Viewer가 record inspection이 아닌 Project Understanding을 기본으로 제공하고,
  verified fact와 generated interpretation 및 source-grounded diagram을 이해할 수 있음
- 요청 언어별 generated body realization 성공 또는 explicit unavailable/degraded behavior
- provider/analyzer/source unavailable 상태의 useful degraded projection
- correction/review/regeneration/adoption 뒤 provenance와 canonical purity
- projection/cache deletion과 render/export failure가 canonical loss로 전파되지 않음
- Candidate collection부터 read-only inspection, promotion/dismissal/expiry까지의
  integrated identity와 projection-degradation isolation

V06/V09가 selection 또는 grounding quality 한계를 드러내면 evidence와 omission을
보존하고 accepted Q5/Q9 revisit 절차를 따른다. 문서가 스스로 canonical contract를
확장하지 않는다.

## 14. Non-goals

이 문서는 viewer framework, graph layout, renderer, template, ranking/embedding,
database, API, MCP method, output publication mechanism과 host wire format을 선택하지
않는다. Portable bundle content/merge, Inquiry transition과 legacy document
compatibility도 정의하지 않는다. Production failure matrix는
[Failure와 Recovery 계약](failure-and-recovery.md), versioning은
[Versioning 정책](versioning-policy.md)이 소유한다.

### Projection materialization resource boundary

Retained explanation selection and scoped Source reading consume complete lifetime
and dependency metadata before selecting bodies. Unselected retained article,
Source and provider bodies do not cross this storage read boundary. Exact selected
publications still validate canonical evidence and every dependency, including
dependencies outside the requested page. History remains independently readable;
this materialization choice changes no format, analysis identity, output bound or
availability meaning. SQLite scanning and complete dependency metadata can still
grow with history; this is not a constant-time or universal capacity guarantee.

A bounded local campaign evidence read recognizes only the first committed
publication for each subject and language. The index reads Project publication
lifecycle metadata through the same dependency view as the exact evidence read.
It uses the shared publication
admission and Source authority checks, then hashes the exact prose and diagram
projection. Body output requires the caller to provide the matching digest.
Ordinary Product readers retain their existing current-publication selection.

Repository map의 topology 선택은 borrowed entity/relation identity, kind와 endpoint를
사용한다. Canonical-linked importance, connected endpoint retention, deterministic ordering과
omission accounting을 먼저 확정하고, 선택된 항목의 Source/range/freshness/uncertainty/
diagnostic payload만 MapEntity/MapRelation으로 복제한다. 출력 bound는 직렬화 크기뿐
아니라 이러한 rich projection payload의 생성 수에도 적용한다. 선택 전 lightweight
lookup/degree/ranking index의 메모리는 입력 graph 크기에 비례할 수 있다.

Recall의 AnalysisMetadata read는 snapshot identity, Source, inventory 기반 current
observation, capability/coverage/freshness만 decode한다. Graph payload의 schema 검증이나
graph가 usable하다는 주장은 하지 않는다. 유효한 metadata를 읽을 수 있으면 Canonical
Recall과 snapshot 근거는 유지할 수 있으며, graph consumer/health의 full payload 검증은
별도로 실패를 보고한다. Full-snapshot Recall과 metadata Recall은 같은 metadata와
freshness observation에 대해 동일한 ResumeBrief를 생성해야 한다. Metadata reader도
공통 Analysis Snapshot kind/current-version 및 typed identity 계약을 검사한다.


Work Overview는 complete canonical history의 Goal/Checkpoint 참조를 분류하고 state,
result chronology와 next-step eligibility 및 전체 category count를 먼저 확정한다.
Catalog page, 각 Overview section, exact selection과 Recall에 필요한 identity의 합집합만
상세 원문·state history·coverage evidence로 materialize한다. 선택된 Work의 전체 history는
생략하지 않는다. Canonical store read와 lightweight index는 전체 기록 크기에 비례하며,
이 비용을 표시 항목 bound로 숨기지 않는다. `WorkReadCost`는 projection에서 분류한 Work,
indexed/materialized Checkpoint, materialized Work와 evidence input byte 수를 구분한다.
Work 목록과 상세는 최초 리비전의 기록 시각을 요청 범위의 공통 리비전 인덱스로 조회한다.
최초 리비전이나 그 기록 시각이 없으면 생성일을 표시하지 않는다.
Operations는 retained subject/language마다 한 번 수행하는 explanation freshness preparation
횟수를 별도로 보고한다. 이는 allocation/RSS 또는 model generation latency 측정이 아니다.

### Viewer detail selection

`ProjectionDetail` selects an optional Decision or code entity from the complete
Project canonical/analysis basis before list bounds. `ProjectProjection` carries
`selected_decision`, `selected_entity`, its bounded incoming/outgoing relations,
real neighbor entities and exact omitted relation count separately from parent
lists. Missing selected details on an available basis remain absent, letting the adapter
return not-found without falling back or revealing another Project. If the graph
basis is unavailable, requested entity identity is explicitly unverifiable; canonical
remainder remains readable without claiming entity existence or absence. Reads retain canonical identity,
revision, Source/range, evidence class, freshness and unresolved-target meaning.
Decision catalogue pages select their own identities before resolving the associated
canonical scope and code links. The separate bounded relationship list does not
determine which Decisions in a catalogue page can show their recorded scope.
Snapshot navigation allows only existing unambiguous internal fragments and native
`details`; omitted detail produces an explanation rather than a broken link.

### Requested-section materialization

`ProjectionReadRequirements { code, inspection }` separates read materialization
from identity selection. Both default to requested for full existing consumers.
`ProjectReadSections` reports `NotRequested`, `Available` or `Unavailable` for
code and inspection. Candidate dependency also has explicit `NotRequested`.
A thin read preserves canonical meanings and stored AnalysisMetadata coverage,
identity and freshness, but makes no graph-integrity or missing-code conclusion.
Selected Work code availability and Decision code-link gaps distinguish sections
not requested from requested data that could not be read. Requested missing or
failed graph input leaves canonical remainder readable with an affected-scope gap.

Viewer explanations and exact citation readers do not require a generic graph catalog.
Ordinary reading and snapshots do not generate documents, load privacy inventories
or run bulk health/diagnostics. Work-linked Candidate inspection remains explicitly
scoped to actual Work context; it does not restore a Project inspector. Full
document generation, narrative planning and realization reject any projection
whose code or inspection section is `NotRequested`. An `Unavailable` requested
section remains a legitimate degraded complete attempt and reports its gaps.
Recall's existing metadata read and ordinary full document defaults are preserved.

Local Operations owns selective reads and profiles. CLI doctor retains store/recovery
health and full integrity checking. A Viewer snapshot shares one canonical/analysis
metadata projection among bounded explanation sections, without document previews
or a bulk Code/diagnostic catalog. Per-Work presentation never reopens analysis.
These requirements add no persisted format, cache, analyzer invocation, provider
call, canonical mutation or weakened correction/forgetting invalidation.

CLI `advanced records list` and `advanced candidates` likewise request inspection
and AnalysisMetadata, not a code graph. Their existing canonical/Candidate values,
selection, admission and bounds remain unchanged. `code_graph: not_requested`
explicitly scopes the result: metadata/freshness and record issues remain, while
omissions from a code map that is not returned are not reported. Neither command
certifies graph integrity. `doctor check`, code consumers and full document reads
retain their full graph checks. A damaged graph cannot block otherwise permitted
records, and damaged metadata still reports its own unavailable scope.

Authoring preparation names the serialized diagram `meaning.kind` values exactly:
`concept`, `component`, `flowchart`, `state`, `sequence`. Node and edge identities
are distinct across one diagram. The concise preparation path preserves those
constraints without growing its previous byte budget. CLI explicit
draft/realization decoding reports a bounded, escaped cause from the caller's own
input, so an unsupported role or kind can be corrected without source-code
inspection. MCP retains its existing schema-path/allowed-value diagnostics before
decoding. This does not add aliases, accept malformed meaning, expose storage
errors or change retained publication formats/readability.

Work article composition/recording uses the same verified AnalysisMetadata
authority as repository articles for current-code Source validation: exact
Project/Analysis/Repository/Source identity, included inventory and fresh repository
comparison remain required. It does not restore a code graph merely to obtain
those fields or certify graph integrity. Corrupt metadata still rejects the write
without replacing prior content, and doctor/full graph consumers still reject graph
corruption. Explicit Work Source capture separately retains its complete recorded
worktree provenance; this read optimization does not change that capture contract.

Exact entity detail also focuses `ProjectUnderstanding.architecture` and its
relationship evidence on `selected_entity`, actual bounded neighbors and incident
relations. This read-side presentation selection precedes parent map bounds and
retains the selected entity through the downstream architecture bound. It leaves
canonical Work selection, `current_work_topology` seed semantics and default
Recall/document inputs unchanged. No unrelated repository components replace this
neighborhood. Resolved endpoints, unresolved evidence and exact omissions remain
separate, and an explicit entity selection is not a canonical Work-seed assertion.

Local Operations의 coordinated document read는 기존 inspection coordination lock을
canonical read 이전부터 네 preview의 grounding·output validation과 generation 완료까지
유지한다. 하나의 complete projection과 freshly matched retained explanation basis를 사용하며,
이 request 안에서 같은 canonical history를 재조회하거나 freshness plan을 재계산하지 않는다.
Lock, canonical/analysis read, projection과 document generation 비용은 각각 기존 profile
stage에 포함한다. 이미 만들어진 외부 projection의 document generation은 generation 후
별도 live-basis 검사를 유지한다. Publication도 계속 explicit Local Operations mutation
boundary에서 current basis를 별도로 검사한다. Request가 끝나면 lock과 근거는 재사용하지
않으며, persistent cache나 adapter-owned validity authority를 추가하지 않는다. Candidate
저장소 장애는 unrelated store의 private-path 준비 실패로 승격하지 않는다.
삭제·수정 이후 새 read/export의 stale text 차단과 네 complete preview는 유지한다.

Canonical read equality token은 full `CanonicalReadBasis`의 derived field-wise `Hash` 입력을
SHA-256으로 계산한다. 모든 Eq field, enum/sequence/field boundary, Source observation,
revision·relation·forgetting·merge history를 포함하며 Debug formatting/escaping을 수행하지
않는다. 이는 native/current-build 내부 equality binding이며 portable digest·authenticity·schema
version이 아니다. Token 값 변경은 canonical identity나 explanation plan fingerprint를 변경하지
않는다. 다른 build에서 생성된 준비 artifact는 다시 render한 뒤 current publication 검사를
통과해야 한다.


CLI `status`, `recall`, `decisions`의 ordinary text는 공통 answer prose와 독립적으로 선택된
기록 fact/state를 별도 label로 출력한다. Project Purpose와 active Question prompt는 계속
명시적인 canonical quotation/prompt consumer다. Root binding/revision, Source catalog,
snapshot envelope와 generator audit는 `--json` inspection에서 정확히 제공하며 기본 text에
함께 펼치지 않는다. Work grouping gap과 omitted counts는 기본 text에서 계속 보인다.
이 presentation 구분은 result/state selection, source meaning 또는 checksum 내용을 다시
해석하거나 삭제하는 renderer heuristic이 아니다.

Supporting Source availability와 freshness gap은 shared answer의 독립 fact로 표시한다.
Work는 Goal/Checkpoint/verification/review/acceptance의 전체 근거 Source를, Decision은
user와 recommendation의 근거 Source를 사용한다. `Current` freshness도 unavailable
Source를 usable로 만들지 않는다. Source identity/status의 상세값은 evidence inspection에
보존하며, ordinary gap은 기록된 보고를 현재 저장소 동작으로 승격하지 않는다.

### Live Viewer observation context

Live HTML supplies read-side context schema 1 in an escaped, non-executable meta
entry. It binds a fresh render ID to actual Linux executable/process start identity,
opaque Runtime, Project, parsed view/selected subject, fixed locale and requested
language, canonical read fingerprint, bounded Source-state hash, Analysis identities
and materialized explanation states. Current realizations additionally retain plan
fingerprint, recording time and realization hash; stale/unavailable content remains
withheld. No canonical record, provider request or host trust follows from this data.
Unavailable observation binding preserves normal reading with a fixed unavailable
marker and cannot establish captured evidence. The bounded subject list includes
materialized Overview inputs, not a claim that
all those subjects are visibly displayed. A missing Work response carries the unavailable Work identity and a fixed
unavailable marker. Its navigation to the Work list carries no list observation.
Snapshot export keeps its existing self-contained deterministic contract and has
no live process/render context.
Live observations and export receipts share selection of projected publication
subjects. Live observations describe the materialized scope and its states.
Export receipts use current publication provenance for the snapshot read. The
offline catalogue reuses the name and summary from the same Work detail
projection, including its Source-read fingerprint. Thin live catalogue cards
continue to use the metadata-only route. Publication still revalidates the
canonical and Source state under the existing mutation lock.

The maintained [browser display capture](../../validation/dogfood/viewer-observation.md)
combines this renderer basis with actual stable DOM, URL, geometry and screenshot
hashes. It preserves separate before/after generation or mutation artifacts. A
browser result is supporting display evidence; direct human inspection and its
limits remain separately declared under the qualitative-review owner. Constructor
executable hashing, snapshot export, server/render profiling, browser PaintTiming
and human responsiveness are distinct costs and claims.

### Contextual answer limitations

`ProjectProjection.answer_capability_gaps` is selected before display bounds from
actual Analysis Snapshot inventory, selected Work paths/Source locators/code links,
selected Decision applicability or selected code entity. Work limitation selection
uses the same code-seed relevance as Work topology: active Decisions associated
with the selected Work contribute applicability paths, component matches and
explicit Decision-to-CodeEntity references before display bounds. Declared paths
remain relevant when failed analysis produces no entity. A Decision associated
only with another Work contributes neither code seeds nor contextual limitations.
A capability language name alone proves no relevance. A failed scope outside the
selected paths does not limit
that answer even when the language is the same. Repository-scoped reading considers
actual observed files rather than capabilities for absent languages. Scoped failures
retain state, affected areas, reason, usable remainder and user-visible consequence.
Each contextual gap preserves `freshness` independently of capability `state`; an
unavailable capability with unknown comparison evidence cannot imply currentness.
`answer_issues` separates selected Source and requested graph failures from exhaustive
`issues`/`repository_map.gaps`. Ordinary reads with code `NotRequested` have no missing
code-body warning; this is materialization intent, not an analyzer failure. Canonical
limits remain distinct. Viewer consumers keep contextual reliability visible ordinarily.
Code uses a scope-aware issue/gap summary beside its explanation, with capability
state and freshness counted independently of the supported meaning. Source or analysis
blockers remain visible without opening diagnostics. The primary supported Work/code
reading precedes a closed native full-diagnostic disclosure; absence of supported
meaning remains explicit. Expanded diagnostics preserve the selected producer order,
every identity, original scope, state, freshness, reason, consequence and usable remainder.
Root `.` coverage gets a readable repository-coverage label without changing identity
or relevance; retained affected-area metadata still describes the original report.
Summary counts match retained detail, and exact-entity, Work and repository bases stay
distinct. Live and offline consumers use the same components and limitation states.
Overview, Work and Decision warnings keep their existing ordinary presentation.
Repository/runtime diagnostics remain inspectable in evidence disclosures. Blocking canonical
runtime failure remains ordinary; unrelated auxiliary health is audit evidence.

`ProjectProjection.repository_analysis` and `ProjectUnderstanding.repository_analysis`
expose the bounded shared status to Viewer consumers; `volicord status --json`
exposes the same model. Viewer consumers render `state`, independently preserved
`freshness`, `coverage` plus `omitted_coverage_count`, `latest_attempt`,
`latest_attempt_error`, `retained_prior_result`, `diagnostic` and `refresh_command`.
Snapshot identities/generation time belong to evidence details. The command is text
guidance, not a supported Viewer analysis POST. Missing historical attempt receipts
cannot establish a latest-attempt success. No automatic analyzer execution or automatic
explanation regeneration is added by status reads or explicit analysis refresh.

### Explanation meaning and directed relationship evidence

Work preparation now carries complete same-Work `change:<Checkpoint>` report prose
and `change_scope:<Checkpoint>` paths/changed Sources in chronological evidence, in
addition to independently selected latest result/state/verification/review/acceptance.
A later verification/resume report therefore cannot erase the earlier change meaning
from interpretation input. The active host explains goal/problem, changed or investigated
behavior, supported before/after effect, actual verification and next meaningful limit;
paths, generic change prose and a completed state alone prove no runtime improvement.
Decision interpretation distinguishes actual user choice/delegation, alternative expected
consequences/trade-offs, agent recommendation basis, user reason only when present, and
scope/assumptions/revisit conditions. Recording still validates grounding structure,
not prose entailment; source-rich and absent-evidence controls remain independent.

Critical effect authoring retains Source-first conditions, distinct state objects,
implementations and necessary callee/callback effects, bounded non-effects and
static/reported/observed scope before comparing prose. Exact caller citations alone
do not establish completion, deletion or cancellation. Check shared critical claims
in every applicable language/revision against that Source basis, never another
language's wording. Changed Source or scope requires reassessment. The maintained
[reader assessment procedure](../../validation/end-to-end/multi-repository/repository-reader-assessment.md)
seals inputs and preserves attributed comparisons separately from mechanical admission
and human acceptance. This adds no durable Product schema or semantic classifier.
Repository introductions explain purpose and core record relationships before storage
and authority detail; Work introductions explain actual investigation/actions, reported
results, current state and limits before evaluation/field-authoring notes. Neither
ordering rule imposes section quotas or fabricates missing records.

Shared Repository Snapshot Source provenance binds observation identity but does not
seed every code entity into a Work. Work architecture seeds use bounded File/Symbol
locators, changed paths, explicit canonical links or declared component identity;
only actual incident relationships supply neighbors. Unrelated repository entities
remain inspectable in repository scope. `CodeRelationshipRole` separates containment,
dependency, syntactic call, symbol reference, type relationship and other evidence.
Dependencies, declaration/containment, symbol resolution and implementation are not
execution/data/control flow. Only exact `CallsSyntactically` relations supply the
current static call-flow diagram; unresolved targets retain their own evidence and
never become invented endpoints. `UnderstandingArchitecture.flow_evidence` reports
NotRequested, AnalysisUnavailable, NoResolvedCalls or SyntacticCalls, exact retained
relation identities and missing evidence. Static calls still cannot prove runtime
execution, dynamic dispatch, data/control flow or cross-process behavior. Missing
resolved calls produce an explicit scoped gap, not a disconnected flow node list.
Separately, grounded repository components without resolved relationships may
appear as disconnected architecture nodes, with exact identity/list grounding and
an explicit no-relationship gap. This depicts available structure and never
supplies call, execution or data-flow evidence.
An unrequested code section has no material missing-flow warning.

Agent-assisted availability belongs to analysis status/audit rather than contextual
analyzer limits: retained Work/Decision explanations use the canonical active-host
plan and do not consume a repository agent-assisted adapter. Underlying capability
reports remain inspectable and retain their actual state.

Ordinary `ExplanationProvenance.evidence` carries the exact identity, revision,
field and Sources of paragraph-cited preparation evidence. `uncited_evidence_count`
accounts for offered preparation references not used by that realization; the
retained explanation still preserves every offered reference and its fingerprint.
Original prose remains canonical evidence rather than duplicated provenance content.
The bounded MCP read prioritizes subject, fingerprint, self-reported generator status
and record grounding. Selected Work answers receive a larger section allowance within
the unchanged total response byte budget; excessive grounding still uses exact counted
transport omissions. These changes do not attest generated prose entailment.

### Complete publication reading

`explanation_read` exposes a read-time compact publication without changing
retained explanation v6. Exact Project/subject/language select a publication;
its managed identity, preparation and realization participate in the page
fingerprint. Ordered units retain text, question, evidence keys and exact claim
coordinates/hashes. Equal Source/range bindings share a table entry. Provenance
citations are the ordered concatenation of unit citations, not a duplicated list.
No authored section or evidence reference is dropped to fit a response.

Pages contain up to 8,192 UTF-8 bytes of compact JSON; units may span pages.
When the normal Repository MCP article exceeds the envelope, the host returns
`read_status: publication_page` with the first page of the selected managed
publication. `continuation` carries the next `explanation_read` arguments.
The focused Repository explanation read also starts paging if the complete
MCP result encoded as a JSON string would exceed 40 KiB. This accounts for
hosts that preserve that result as escaped text in the session record.
The response carries the same language, handoff state and current analysis
identity. The continuation identifies the exact publication subject and
fingerprint.
Consumers join chunks in `next_offset` order, check the same fingerprint and
decode only after explicit `complete`. Overall supported compact content is
1,048,576 bytes; excess is an explicit unsupported-size failure, never truncated
success. Existing retained/admission and 256 KiB MCP envelope limits are unchanged.
Every request revalidates all publication dependencies under the inspection lock.
Replacement (even equal wording), independent publication expiry, explicit deletion,
withholding, damaged publication integrity or a foreign selector reject continuation.
Ordinary Source expiry and repository comparison changes preserve that publication's
continuation; their dynamic states are outside its stable content fingerprint. Exact citation requests retain the
existing independently bounded Source reader and authority. This is nonmutating
transport completion, not semantic approval or an enduring currentness promise.

Within one Source validation call, Operations may share its current canonical
basis, privacy inspection and verified repository Analysis metadata across exact
Source reads. Each Source still passes its own association, availability, revision,
retention/forgetting, format, content and citation checks. These borrowed inputs
and decoded bodies are request-owned and dropped on return or failure; there is
no cross-request entry, eviction policy, durable cache or additional content owner.
Every page and citation request starts fresh authority/lifetime checks and the
existing full current repository observation, including uncited dependencies.
Previously returned bytes, canonical revision equality, timestamps or a TTL never
replace that observation. Sharing does not change compact bytes, continuation
identity, check-time meaning, Source retention or any transport/excerpt limit.

### Complete embedded code windows

The 32,768-byte shared excerpt budget selects whole cited windows. Each authored
unit offers its complete set of unique ranges as a bundle, visited in original
authored reading order. A fitting complete mechanism is not displaced just because
later supporting windows are smaller. Shared exact ranges consume one allocation;
an oversized bundle is skipped without reserving or clipping its windows.
Additional whole supporting windows may use remaining capacity in size/Source
identity order. No prose role (including Narrative versus ReadingPoint) grants
priority and no range is divided
into an equal prefix to claim coverage. Live exact citation pages keep their
separate 4,096-byte limit and can reach any remaining permitted range.

This is a read-time aggregate, with the existing 16,384-byte maximum per embedded
window. It does not increase Source observation, preparation, realization, retained
metadata, HTTP or MCP transport limits. Two actual multi-operation publications
require 32,435 and 23,051 distinct cited-window bytes; even perfect overlap sharing
would require 31,593 and 20,943 bytes. At 16,384 bytes their complete authored scope
lost 9 and 5 windows, including browser command delivery and publication validation.
Exact shared ranges were already deduplicated; clipping windows or removing essential
claims would not meet that reading obligation. The scoped aggregate now fits both
without reauthoring or changing their admitted identities. Above-bound content still
has explicit omissions; no automatic full-source embedding is promised. Measurements
and alternatives are recorded in the validation report linked by Validation.

`embedded_source_scope` names original unit indices and included/omitted citation
indices. A complete code-reading claim requires all its ranges in full. Reader
and static export expose this declared scope; offline omissions cannot promise
live retrieval or current comparison. Source identity and exact UTF-8/line/hash
coordinates come from the Source owner. Inclusion establishes available code,
not importance, entailment or complete repository understanding. Export creation
continues to revalidate every used publication and Source dependency.

### Typed explanation applicability

Shared reading data carries the explained Repository/Analysis/Source snapshots,
known generation time, actual read comparison time, repository comparison state
and a typed limitation supplied by Operations/Source lifecycle owners. Verified
comparison is scoped to that read; record-only publications establish no current
repository comparison. Missing, changed, expired, deleted, withheld, unavailable
comparison, corrupt and unsupported content remain distinct. Unknown detail is
left unknown, never inferred from a diagnostic substring. Publication authority failures withhold the affected article. Ordinary body expiry
and repository changes keep the admitted article with separate comparison and range
availability, as specified by the retained-reading contract below.

A confirmed repository identity mismatch rejects new preparation/admission. For
retained reading it is comparison `changed` with unknown semantic impact. A missing
repository is comparison `unavailable`, never a missing publication. Unknown checks
remain `not_checked`.
The reason is carried by the dependency owner, not parsed from diagnostics.

Dynamic comparison times live outside compact publication fingerprints, so a
continuation preserves stable publication identity while every request rechecks
authority. Live citation failures return typed reasons without Source bytes.
Static rendering describes the comparison used at export creation and exposes
the known export basis; it promises neither live retrieval nor continuing checks.
Generation, comparison and export times are distinct. Raw diagnostics remain
secondary inspection. Source actions display path/range and keep original
claim/citation coordinates; closing inspection restores the exact activating
control where it remains present, with the claim as the deep-link fallback.

### Revision-bound retained evidence detail

Bounded MCP omissions do not grant raw-history or filesystem read authority.
The existing `canonical_inspect` accepts exact `record_kind`, `record_id`,
`revision` and an allowlisted `field`; optional `work_item_id` must match the
record's explicit Work association. `candidate_inspect` accepts `candidate_id`,
`revision` and a retained Candidate section. Operations performs both reads under
its inspection coordination lock. No analysis refresh or provider call occurs.

Canonical manifest paging starts with `canonical_inspect { project_id, offset: 0 }`.
It enumerates all retained canonical identities/revisions and `detail_fields`,
including records omitted from projection lists. Subsequent manifest pages require
its returned `fingerprint` as `expected_fingerprint`. Changed manifests reject
continuation rather than shifting an offset to another record.

Detail output contains at most 2,048 UTF-8 bytes of compact JSON in `chunk`.
Consumers concatenate chunks and then decode JSON. Each continuation sends the
same Project/record/revision/field, returned `next_offset` and
`expected_fingerprint`. The fingerprint binds that identity, exact field value
and source/privacy metadata; changes reject continuation. `total_utf8_bytes` and
`remaining_utf8_bytes` describe this retained serialized field only. Neither
transport completion nor a successful detail read changes the original Recall
omission count or establishes complete/current Source evidence.

The current reader accepts the retained read model's exact revision and reports
`revision_unavailable` for older or changed references, without substituting a
current body. Forgotten/foreign/missing records return `record_unavailable`;
unrecorded optional fields return `field_not_recorded`. Candidate sections retain
their typed retained representation, independently of the compact inspection
summary's presentation. Source `observation` exposes bounded retained execution
and availability metadata; `body` cannot dereference a locator or recover an
unretained historical output. Structured 80 KiB and overall 256 KiB MCP budgets
remain unchanged and apply to both inspection tools.

Detail `metadata.retained_state` and per-Source availability/freshness remain
independent of chunk `state`. Forgotten Checkpoint Source witnesses mark surviving
facts as partially retained; they do not erase an authored outcome or reconstruct
a Source body. `source_status` is itself an allowlisted detail field when metadata
is bounded. Candidate content omission names match the existing inspection's
lowercase states, with read-time retention expiry and cleanup preserved. Original
excerpt `representation`, omitted characters/bytes, semantic omitted record counts
and transport suffix counts keep their own meanings across bounded serialization
and repeated reads; completing a detail field never resets any earlier omission.

### Work course evidence in explanations

Verification count labels use **Checkpoint verification reports across the selected
Work's history** as their unit. Each exact Checkpoint/revision/vector position is
one report, even when several reports cite the same Command Source or repeat the
same free-text test count. Shared answers and Viewer use the same report summary.
The public verification read DTO exposes `report_count_unit`, `report_count_scope`,
computed `report_counts` and `reported_test_count_basis: original_report_text_only`;
these are read-time labels/counts over `checks`, never new stored facts.
Executions remain separately identified Source observations. Explicitly reported
test counts stay attributed to the original report and its scope; the current
canonical facts contain no structured test-count field. Do not parse outcome or
assertion text into a canonical total, sum repetitions into unique tests, or infer
new observed runs, coverage, completion or acceptance. Unknown test counts remain
unknown. This display clarification adds no schema/version or verification event.

Work explanation preparation reads the complete exact-Goal Checkpoint history
before presentation bounds. `course:*` carries each recorded goal, boundary kind,
next action and open Question references; `limits:*` retains limits and non-goals; `change:*` preserves
full reported investigation/change prose independently of the latest result. A
later verification-only or resume report cannot erase earlier same-Work changes.
Reported-change/effect paragraphs may cite an earlier exact `change:*` rather than
a latest verification-only result. Preparation fingerprints include this selected
course and explicit missing Source state. Source locators do not recover historical
bodies. Missing investigation, rationale and unrecorded effects stay explicit.
Ordinary summaries show generated problem and outcome in the requested language;
recorded verification outcomes, including earlier passed/failed observations, stay
separate from current work state and user acceptance. These are recorded reports
and structural grounding checks, not deterministic prose entailment validation.

### Work-linked Learning inspection and Decision context

Decision readings retain the originating Question identity/revision separately
from user choice, user rationale, displayed recommendation, alternative consequences
and applicability. Explanation preparation includes the retained exact Question's
problem, established facts, trade-offs and uncertainty. A missing or different
Question revision is explicitly unavailable; a newer prompt cannot supply missing
historical context or user rationale. Relevant Work explanation evidence includes
only its explicitly scoped or Checkpoint-applied Decisions and their actual contexts.
Shared Work/Decision answers preserve these identities in Overview, detail, Recall
and document consumers without introducing a second retained explanation decoder.

Overview and Work detail request the existing Candidate Inspection dependency.
The ordinary Work link carries only an identity reference to that Work's permitted
Learning Deliberation; its explicit **Candidate Inspection** subsection shows the
retained problem, facts, alternatives/consequences, response, feedback, recommendation
and uncertainty with Session Candidate authority. Exact Work association is the
permitted Deliberation's `goal_context_id`, selected before general Candidate bounds;
equal title, path and chronology supply no association. CLI status and MCP Project
Understanding expose the same identity-only references inside `candidate_inspection`,
including revision and the existing `candidate_inspect` detail reference. Candidate
prose is not Work explanation evidence, a document claim or a canonical Decision.

Policy-withheld, expired, cleaned and forgetting-withheld bodies supply no Work
association. Their existing inspection omissions/dependency state remain explicit;
absence of a permitted association is not proof that no learning interaction occurred.
Read-time expiry also applies to the existing bounded Learning continuation section.
Pending/terminal ordering, opt-out semantics and retention are unchanged; no read
generates explanations, collects Candidates or changes canonical authority.

Learning association ranking borrows permitted Goal identity through the same content-admission rule as Candidate Inspection; full rounds/choices materialize only after selection bounds. Identity reference byte omissions retain their exact transport count independently of Candidate list omissions.

Shared Work answers also carry the latest Checkpoint's recorded limits and non-goals with exact Checkpoint/revision keys, independently of optional generated limits prose. Earlier limit observations remain history evidence; omission of a new statement does not assert resolution.

### Source-bound code behavior reading

`MapEntity.behavior` carries bounded body-expression claims and their exact Source
ranges, explanation state, omissions and limitations. Component explanations use
these observations to describe declared inputs, conditions, processing expressions,
assignments and returns, preserving source-authored responsibility text when
available. Work applicability comes from the existing changed-path, canonical-link
and grounded-neighbor selection basis, never from a function name or a shared
Repository Snapshot Source. No unobserved business purpose or callee effect is inferred.

`Current`, `Partial`, `Stale`, `Unsupported` and `Unavailable` describe explanation
reliability separately from underlying structural/semantic capability. Missing body
observations do not make a structural declaration a behavior explanation. Partial
coverage preserves usable expressions and exact omissions; historical evidence cannot
establish current behavior. Viewer consumers expose state ordinarily and exact
expression ranges, Source/Repository/Analysis identity, static supporting relations
and limitations in evidence disclosure. There is no read-side source access, analyzer
execution, provider invocation or new navigation/styling contract.

Retained RI `AgentInterpretation` consumption resolves its `analysis_basis` to exact
entities/relations and carries source ranges, producer, generated time, freshness and
uncertainty. Only interpretations grounded in the displayed entity scope are consumed;
a repository-wide Source alone is insufficient. Generated prose remains a separate
interpretation role and cannot add graph edges or execution observations.

Explanation validity is checked before presenting bounded entity payloads as current.
The consumer checks canonical Source availability/basis, unique exact entity identity,
entity/provenance/range/Analysis/Repository binding, included inventory content and
file analyzer basis. Missing/removed/foreign/ambiguous evidence is unavailable;
failed or unsupported coverage cannot be overridden by an older positive fact. File
partial coverage and bounded omissions remain partial with usable expressions.
Stale body expressions remain historical evidence and supply no current narrative.

Generated interpretations require all named analysis bases and supporting Sources.
Structural and semantic relation bases remain distinct; semantic file/capability
failures constrain semantic interpretation without erasing independent structural
body reading. Invalid generated prose is withheld while applicable state and reasons
remain inspectable. Current state means source-bound generated interpretation,
never independent prose verification. A component with source-grounded return/body
observations remains readable without resolved calls and acquires no flow edge.

Fixed English/Korean behavior prose explains the retained value operation and its
result: a source call result, calculation, binding/update or return. Supported
conditional returns and their continuation are described only through RI's explicit
control references. Unspecified relationships remain limitations; no expression
ordering, name, business-purpose guess or callee effect supplies missing meaning.
Source-authored documentation remains attributed wording. Control/value references
are validated inside the exact callable before explanation, alongside existing
Source/range/snapshot/capability checks. Viewer body reading renders this same fixed
explanation before raw disclosure, including exact-entity reads and components whose
topology explanation was omitted by the separate explanation bound. Each retained
claim still carries its exact Source range and owning entity/snapshots; generated
interpretations and arbitrary requested-language realizations remain separate.

Ordinary bounded code selection gives one eligible retained behavior entity priority
inside the existing topology selector before Repository Map and Understanding bounds.
Eligibility checks the same Source, snapshot, inventory, parser and capability basis
as explanation validity before body syntax can rank. Repository selection can use an
independent repository entity; Work selection only considers already grounded Work
seeds, and Understanding preserves their existing selection provenance. Tiny topology
bounds below three entities retain the established connected-topology selection.
Relations still require retained real endpoints, exact-entity details still resolve
from the complete basis, and entity/relation/explanation omissions keep exact counts.
The separate explanation bound ranks supported body meaning ahead of generic structural
component descriptions. No bound, resource ceiling, Work authority, graph store or
read-side provider/source operation is added or widened. With no eligible body, the
existing entity detail links expose structural evidence and the unavailable/unsupported
body limitation instead of synthesizing behavior.

### Explicit Work Source copy inspection

The Goal `context_item` exact-field allowlist also exposes `source_observations`,
a complete metadata manifest of explicitly recorded Source copies for that exact
Work. Existing 2,048-byte UTF-8 chunks and continuation fingerprints bound this
field independently of projection/Recall list limits. The manifest is not a
semantic relevance selection and does not collect evidence.

CLI/MCP preparation returns no inline Work observation inventory. Name preparation
is Goal-only and never enumerates managed Source observations. Summary/article
preparation advertises `source_inventory.discovery`, an exact Project/Work/Goal
revision `canonical_inspect` selector for this existing field. Optional investigation
reads only permitted metadata; selected body reads retain their independent generation
request/Source authority. CLI `work source list --work WORK` delegates to that same
reader, returning at most 2,048 UTF-8 chunk bytes. Continue with `--offset NEXT` and
`--expected-fingerprint HASH`, concatenate in order and decode after the final chunk.
The complete serialized manifest preserves every explicit association, including
expired/deleted metadata and exact body selectors, without body contents. Fingerprints
bind Project, Work, Goal revision, list content and lifecycle metadata; missing tokens,
foreign continuations, additions, deletion/expiry or Goal correction reject continuation.
Restart explicitly at offset zero after change; no silent offset shifting or partial
list is presented as complete. Unrelated Work insertion does not change this list.
The supported inspector recomputes full metadata for consistency on each page; this
contract bounds delivery and preparation, not constant-time inventory traversal.

A Source `body` read with exact Project, Source revision and `work_item_id` may
return its permitted `volicord_source_observation` envelope. It carries Work and
Source revisions, selected Repository/Analysis Snapshot and repository Source,
actual observation time and explicitly bounded file/command representation.
Without the Work selector a retained copy is unavailable as
`source_body_requires_work_selector`; foreign associations are denied. Existing
policy-withheld user turns and genuinely non-retained bodies keep their meanings.
No locator is opened and no current-file or generated-answer fallback exists.
Historical copy access asserts no current repository state. Wrong revisions,
changed fingerprints and corrupt/unsupported/hash-incompatible copies cannot
provide content. Work correction, canonical forgetting, invalidation, expiry,
explicit copy deletion withholds affected derivatives. Ordinary before-body expiry
withholds that earlier body while a permitted after-body remains independently
readable as its recorded historical observation; new pair authoring still needs both.
A prior continuation can only return an unavailable state or reject changed
content; it never returns a deleted suffix. Metadata/lifecycle state remains
separate from transport completion and original representation/omitted counts.

The Work/Decision plan remains canonical-only. Explicit `work_explanation`
preparation also offers the exact Work Source metadata manifest, separately from
canonical facts and missing historical bodies. `generate` requests the current
already authorized interactive host's interpretation; its initial status is
`awaiting_host_interpretation`, never completed generated prose. The host reads
relevant permitted Sources (including separately observed callers/helpers/tests)
and authors `ExplanationRealization` without asking the user to assemble JSON.
There is no server-side model dispatch, automatic retry or mandatory provider.

`read_source` returns a permitted existing whole-file, bounded file excerpt or command envelope,
its SHA-256 retrieval fingerprint and normalized `citation_basis`. It does not
capture, renew retention or substitute current files for missing evidence.
`record` checks a live same-server request, exact Project/Work/plan and that each
cited Source fingerprint was retrieved within that request. Requests are ephemeral,
expire after 1,800 seconds and are single-use on successful recording; failure
preserves the prior record and permits a corrected submission. Restart drops them.
At most 32 requests and 128 distinct Source retrievals per request are retained.
Preparation and retrieval do not create canonical or Managed Derived records.
MCP returns complete structured grounding with a compact text pointer, within the
existing 256 KiB total-result bound; excess rejects, never truncates the plan.

Each citation binds Source identity/revision, retrieval envelope fingerprint,
Analysis/Repository identities and repository Source, locator, exact half-open
UTF-8 byte range, one-based line range and range SHA-256 to an exact half-open
paragraph claim range and its SHA-256. Uses are `current_code`, `before_code` or
`observed_execution`. New wording (including editorial changes) needs renewed
claim hashes/ranges. No separate editorial transformation is promoted without
independent reading-quality evidence; explicit regeneration retains a new output
alongside prior permitted identities through the same managed lifecycle.

Operations rechecks scoped body authority/expiry/hash, Work revision, snapshots,
locator/range and selected current repository inventory before recording and
again at reading/publication. An explicit before citation needs its observed
same-Work/path later file pair; changed/equal comparison is recomputed from both
bodies and chronology. Missing before-state cannot be reconstructed from HEAD.
Observed execution copies preserve actual exit/termination and bounded stream
omissions and establish no execution-time repository equality. Prose uses readable
locator/line references; Viewer links those references to local provenance details,
and documents retain them alongside exact citation metadata (metadata version 10).

Recording adds all citation Sources/repository Sources and explicit before Sources
to existing managed canonical dependencies. Explanation preservation is independent
of body TTL; explicit deletion/forgetting and canonical authority changes remain
blocking. Ordinary body loss and repository change carry their own typed states;
read-only canonical facts retain their own authority. Publication rechecks Source dependencies in addition to canonical and
retained-output identity. The retained recorder-owned `semantic_approval_status`
is always `not_established`: valid ranges, readable prose or generation do not
certify causal meaning, translation, execution success or independent user approval.
Self-reported author/model strings remain self-reported; server session correlation
is operational correlation only. Conditional user instructions, recommendations
and generated explanation never create Decisions or Learning participation.

### Public grounded Work reading

Current retained Work answers carry a read-time, citation-only `source_excerpts`
basis from Operations. Each excerpt retains its exact Source/Work revision,
observation time, citation/range/claim hash and observed comparison. The shared
bound is 32,768 UTF-8 text bytes, with complete windows at most 16,384 bytes each.
The [complete-window contract](#complete-embedded-code-windows) supersedes the earlier
prefix allocation and ReadingPoint priority: complete unit bundles precede whole
supporting ranges, independent of prose role. Exact repeated ranges consume one
share; unavailable or over-bound windows retain counted navigation placeholders.
Live citation chunks remain independently bounded to 4,096 bytes. Selection changes
neither claim spans nor semantic importance or entailment. No uncited Source, current
file fallback or new Source observation is materialized. Only Current permitted
interpretations supply excerpts. Source bytes remain disposable managed content;
they are never copied into the retained explanation envelope.

CLI/MCP, live Viewer and offline snapshot read the same answers and source basis.
Existing MCP transport omissions remain separate from shared excerpt bounds.
The public Work `reading_title` uses only the independently admitted name Heading.
`QuestionAnswers.work_name` and `.work_summary` expose their own availability,
prose, citations/excerpts and provenance; the enclosing prose/state/provenance
continues to represent the article. `card_name`/`card_summary` select these scopes;
`reading_title`/`synopsis` on an individual answer set select that publication's
Heading/Synopsis. No card falls back to article text. Synopsis selection uses its
own role, never Purpose or a first paragraph as result. Each card scope carries its own exact realization fingerprint.
No unit can survive failure of its own dependency or current-language mismatch. Canonical
Goal, Source and Work identities remain independent of reader wording.

Citation navigation leads with the bound unit's explanatory role, evidence use and
exact locator. Each link selects its own keyboard-focusable reading point, quoting
that exact claim immediately beside the shared Source range. Each point links back
to its own original heading, synopsis or paragraph. Shared ranges never substitute
the first claim for another. Native fragments and browser history retain exact
Project/subject/realization/unit/citation identity. The script-free document uses
only embedded ranges; live selected inspection follows the exact read boundary below.
Neither navigation generates nor grants new Source access. Concise material limits and an explicit limits shortcut appear before narrative;
full authored/canonical limits retain their own section. The original unit indices
remain stable for grounding and return navigation. A code panel's closed disclosure
preserves all exact claims, ranges, hashes and revisions. Matching bytes establish
binding, not entailment, semantic approval or authenticated authorship.

Viewer prose links to unique keyboard-focusable Source ranges. Actual code/output
is ordinary reading after recorded verification/direction facts; full revision and
generator grounding stays in closed native disclosures. Dependency diagnostics,
including expired/denied/changed Sources, have readable ordinary notices in Overview, Work
and Work-scoped Code; exact raw diagnostics remain in a separate disclosure. Current unavailability cannot look like a missing initial
generation merely because its canonical Goal remains readable. Code scroll regions
are keyboard reachable, preserve indentation and do not widen ordinary prose.
Explicit paired observations offer exact-fragment navigation to the retained before
range when cited; an uncited or absent before body remains unavailable. An explicit changed/equal pair describes observed file bytes and is
not a reconstructed diff. Missing before-state stays absent; an uncited earlier
dependency is identified without presenting invented before code. Snapshots retain
the same admitted bytes and identities without Runtime, listener, scripts or assets.
No read generates, transmits, adopts Learning, renews retention or changes records.

For file Sources, citation byte and line coordinates are always absolute in the
observed repository file, including when only a bounded excerpt was retained.
Operations translates absolute byte intervals into retained-body offsets and checks
measured absolute line bases; model-supplied relative offsets/lines cannot redefine
the locator. Command field coordinates remain field-relative. Citation ranges must
be nonempty UTF-8 ranges wholly inside the observed region; range hashes and claims
keep their existing checks. Current-code recording, reading and publication verify
the full current file hash through the same bounded no-follow streaming reader,
plus the selected repository snapshot. A change outside the excerpt also makes
current interpretation stale; historical Source reading still returns only exact
previously retained bytes.

Public `source_excerpts` carries `source_representation` and `observation_region`
from the verified observation, separately from the smaller cited/displayed range.
CLI and Viewer visibly label bounded file observations and missing surrounding
context. Displayed ends retain absolute repository coordinates even when the shared
4,096-byte per-range display bound clips a citation. Neither completed transport
nor an unclipped citation labels the observation a complete source file.

### Grounded reader documents

The current retained explanation is one managed reader document, not a checklist of
mandatory answers. The same `ExplanationParagraph` envelope represents authored
`heading`/`synopsis`, grounded narrative (`purpose`, `reported_change`,
`expected_effect`), `observation`, `comparison`, `limits`, `reading_point`, and
qualified `next_step`. Unsupported sections are omitted rather than filled with
absence prose. Canonical state, result, verification, review, acceptance, original
Goal and recorded direction remain separate facts with their actual scope/chronology.
A no-change investigation may explain conditions and observations without pretending
there was a patch or a before-state.

`generated_units()` and `citations()` are the common exhaustive traversal for admission,
MCP retrieval checks, Operations Source revalidation, dependencies, expiry, public
provenance and read-time excerpts. Every unit requires exact prepared canonical keys;
technical claims also require scoped Source bindings. Observation/comparison/reading
point units require citations. Heading (240 characters) and synopsis (2,000) are
optional singleton authored interpretation, never clipped Goal text, a first body
paragraph or canonical title authority. Each publication binds exact language, plan and realization
identity and cannot survive deletion or invalidation of its own dependencies. Original
quotations retain their own language. All unit JSON participates in the existing byte
budgets; no limit is widened and no read generates or writes.

The format disposition is Unsupported for non-current content, with canonical facts
readable; explicit current preparation/recording is recovery. Historical assets and
feedback are preserved controls, never refreshed retention, new generation or acceptance.

Scoped execution and Checkpoint verification remain independent. Permitted cited
command observations supply `SourceExecutionObservation` facts with exact Source
revision, label, exit/termination and the explicit limit that exit status establishes
no test assertions, Checkpoint verification or acceptance. Multiple stream citations
of one execution produce one observation fact. No Checkpoint verification is labeled
as such; it cannot imply no execution occurred. Deleting/withholding the supporting
copy removes its observation-derived reading while preserving canonical remainder.
Existing independent result/state/check/review/acceptance/next-action chronology and
complete category selection remain the common rule; no new completion inference is
introduced.

File citation labels describe an observed file in the selected snapshot, including
preserved archival reports; they do not claim the file is current Product code or
that a report is a new execution. Original historical identity/time remains in the
control provenance. An absent authored synopsis may show a separately labeled
problem paragraph or original Goal, never relabel that paragraph as a synopsis.
Recorded next actions and recorded limits stay ordinary in Work rows; absent
next-action metadata remains separate from original instructions and suggestions.

### Viewer reading and tool navigation

The single shell/Overview contract above and D-04–D-13 replace the former
two-item masthead plus separate Project row, duplicate Overview repository summary,
Project Decision list, neutral-title-as-normal-output and observation-time-only rules.
Work-scoped and applied Decisions remain within their related Work; unassociated
Decisions remain inspectable through CLI/MCP/Operations outside Viewer. Live and script-free snapshots share the same components,
exact identities and meaningful normal-versus-unavailable distinction. Snapshot
publication grants no Runtime mutation capability.

### Repository reader document

`ExplanationSubject::Repository(AnalysisSnapshotId)` is independently scoped;
Operations prepares exact snapshot/binding evidence rather than choosing recent Work.
A repository reader document explains system purpose, material responsibilities,
their cooperation and distinct significant operations proportionate to complexity,
distinguishes recorded rationale from inferred reasons and names material unverified
coverage. A complex repository needs at least two materially different complete
operations; a genuinely single-purpose tiny repository need not invent another.
Inventory alone and a fully explained single subsystem are insufficient breadth.
The existing reader-unit envelope and exhaustive traversal remain shared with Work
and Decision. Repository roles are optional heading/synopsis/purpose/observation/
reading_point/limits. Every unit needs exact prepared evidence keys, and every
non-limits unit needs current-code Source citations from that exact Analysis Snapshot.
Repository operations may use the existing `flow_step` units, with exact
`repository_basis` and current-code citations. Authored order is retained through
composition, storage, bounded CLI/MCP reading and live/script-free ordered lists.
These are static source interpretations unless execution is separately established;
step order is not an execution observation or a new diagram topology. This corrects
a Repository-only admission omission without changing the v6 envelope or the
Work/Decision/name/summary grounding rules. Repository preparation fingerprints
change and require fresh explicit authorship; short Work publications do not.
Scope-only limits can use repository basis without a technical Source assertion.
Product composition derives Source revision/locator, absolute UTF-8 ranges/lines and
range/claim hashes from explicit host-selected spans; the host authors prose, not
mechanical identities. A valid hash/range is neither entailment nor semantic approval.
Repository snapshot/coverage/scope metadata remains retained and inspectable; raw
Source bytes stay in separately managed disposable copies. Latest permitted reading
uses committed insertion order; failed writes preserve prior records, while a later
deleted/invalid record cannot revive an older document. Ordinary public projection
exposes repository explanations independently of selected Work. Original Project
Purpose stays separate canonical context, including when absent.

Repository preparation preserves inventory classification counts and a commitment
to the complete inventory, plus exact capability state, reason, usable remainder
and producer identity. Repository boundaries and each capability's six coverage
sets carry area/file counts, common file parent (a lexical scope, not topology)
and a SHA-256 commitment to the ordered typed areas; an empty count denotes an
exact empty set. Full paths are explicitly excluded from preparation and Viewer,
including closed disclosures and offline export. Inventory scope, investigated
Sources and authored topic coverage remain distinct. The plan binds exact Project,
Analysis/Repository Snapshot, Source and local binding; citations still require
separately permitted Source investigation. Full immutable metadata/diagnostics are available through
`repository explain evidence --analysis ID`. This is an inspectable projection,
not silent truncation or complete semantic coverage. The preparation/retention
bounds remain unchanged and reject an unrepresentable basis before authoring.
Diagnostic/uncertainty lists likewise retain exact counts/hashes rather than bulk
debug strings. Reads never regenerate or replace a formerly prepared document.
Repository preparation, observation and citation admission/publication validate
the verified analysis metadata/inventory and fresh repository identity, not a
decoded whole analysis graph. This permits bounded useful Source interpretation
without claiming graph integrity or complete semantic understanding. Exact graph,
diagnostic and historical worktree inspection remains an explicit evidence read.
Work analysis consumers retain their own analysis validation boundary.

MCP `repository_understanding` accepts optional `reading_focus` (`overview` or
`repository_explanation`). The latter returns the exact retained reader document
without unrelated topology/Work catalogs, using existing complete explanation
transport bounds and read-only lifecycle. This is selection, not a new retained
format, Source grant, summary store or generation operation.

Repository reading summaries distinguish the exact cited Source file area from
included inventory files. Their common directory is a presentation of the retained
paths, never a claim to explain every file below it. Root/directory entries do not
count as included files. Excluded and unavailable/unexamined boundaries, limited
and failed capability reports, and non-current freshness remain separate counts;
complete semantic understanding is not inferred. Exact included/excluded/unavailable
paths and original capability coverage remain in the inspectable retained basis.
The same deterministic scope facts reach CLI/MCP, live Viewer and offline documents.
Unavailable/stale/withheld explanations cannot supply a current scope preview.

Ordinary Work reading shows current failed verification and rejection separately
from prior adverse observations, Source gaps and verification coverage limits near
the opening. Complete independent state observations stay in full evidence. When
host interpretation is missing, a nonblank canonical result remains a labeled
original-language quotation; it is not generated explanation, a current code claim
or a new execution. Decision reading likewise preserves exact Question context and
recorded user rationale without substituting a recommendation. Unrecorded unknown
states remain inspectable without dominating every first screen.

### Exact selected citation inspection

Live Viewer may read one selected citation from the latest Current permitted
Work/repository realization. Operations takes exact Project, subject, language,
realization fingerprint, original unit/citation indices and a UTF-8 offset relative
to that citation. The retained citation supplies Source/revision, envelope hash,
Analysis/Repository Snapshot, repository Source, field, locator, range and claim
hashes; no caller path, Source-ID-only request or new observation can replace it.
The existing inspection lock, latest-record ordering, current preparation and full
Source dependency revalidation apply before bytes leave Operations. Changed
realizations reject old selections rather than reinterpreting their indices.

Each selected response contains at most 4,096 original UTF-8 text bytes and 32,768
serialized JSON bytes. It preserves the complete authored claim span and original
citation plus actual displayed byte/line starts/ends, omitted before/after bytes,
next citation-relative offset, observation scope and execution/comparison facts.
Pages replace the displayed chunk; they do not accumulate a hidden full-file copy.
A complete citation page does not imply a whole file was observed or that the claim
is entailed. Before/after pairing, absent before-state, non-retained surrounding
context and observed command exit/termination retain their existing meanings.

`GET /citation` is bound to the live listener's exact Project and Host. Present
Origin and Fetch Metadata must be same-origin; no CORS grant or redirect exists.
Its only selectors are subject/language/realization/unit/citation/offset. Responses
are no-store JSON under existing HTTP bounds and CSP; only same-origin connections
are enabled. Opening a citation checks its current permitted bytes in the existing
desktop evidence pane/narrow focused view. Failure removes displayed code from
that reading point and names current unavailability with its original return target.
Reading, retry and pagination acquire no Source, renew no retention, perform no
canonical/Derived write and invoke no host/provider. Current filesystem identity
checks verify retained dependencies using existing bounded readers; they never
observe/persist new Sources or substitute current bytes for missing retained bodies.

Offline export includes only the shared bounded initial selection, with precise
clipping/omission and identity. It includes no selected-read controls, endpoint or
script and cannot retrieve omitted evidence. Initial unique text bytes, per-range
limits and additional selected-read byte limits are visible in their own context;
HTML transfer size includes markup, repeated claim panels and escaped text separately.

### Admitted Source syntax presentation

Viewer decorates only the exact initial excerpt or selected `/citation` chunk
after Operations has validated its authority, lifetime and complete grounding.
`source_highlight.rs` is an in-tree, bounded lexical reading aid, with no new
dependency, external grammar, I/O, retained state or semantic parsing authority.
Current excerpt metadata has no explicit programming-language field: admitted
file `body` plus `whole_file`/`bounded_excerpt` representation and recorded locator
suffix select JavaScript/TypeScript, Rust, Python, Shell or JSON decoration.
Execution/stdout/stderr remain plain text regardless of their locator unless an
explicit local pinned-origin verification exists for the exact admitted range.
Unrecognized formats remain plain text. This display hint neither opens a path
nor establishes capability.

`work source verify-origin --work WORK --source SOURCE --input REQUEST` verifies
one retained stdout/stderr interval against one included repository path at a
full Git commit ID. The request supplies both half-open byte intervals; Operations
reads only a regular pinned blob, at most the existing 16 MiB file-verification
bound, and requires exact UTF-8 byte equality. Local Git transports, replacement
objects, revision expressions and filters are unavailable. Verification artifacts
are removed; only bounded `CodeOrigin` Derived metadata is retained, under the
original Source deadline and canonical Work/Source/repository forgetting links.
Source identity, fingerprint, streams, byte/line coordinates, observation time,
execution facts and comparison state are unchanged. A label grants no origin.

The exact-current `volicord_code_origin` annotation supplies independently verified
path, full revision, original file bytes/lines, full-file hash and verification
time. Read-time excerpts and selected citation pages attach it only after the
existing exact Source validation, matching range/hash/fingerprint and current
annotation permission/lifetime checks. It is separate from the retained authored
publication, which remains unchanged; no read-time authorship or conversion occurs.
Static and live code windows label origin separately from bound stdout/stderr
coordinates and original observation time. Only a recognized verified origin path
enables the existing inert lexer for command bytes. Absent, corrupt, unsupported or
expired metadata falls back to plain text; denied Source bytes remain denied.
Mixed logs cannot verify as a code-only file interval unless the explicitly selected
bytes actually equal that interval. Byte equality asserts neither current repository
correspondence, execution, claim entailment nor an experiment rerun.

The same lexer produces escaped static markup (including script-free offline
HTML) and bounded UTF-16 token ranges for live DOM text nodes/spans. Identical
admitted chunks receive equivalent decoration. Each chunk starts without outside
lexical context: incomplete strings/comments, regex/JSX/template interpolation,
Shell heredocs and identifiers classified as types/functions remain approximate.
No surrounding Source may be obtained to improve colors. Input is at most 4,096
UTF-8 bytes; more than 256 colored runs falls back to the full plain chunk.
Live decoration must fit the existing 32,768-byte response limit or is omitted.
Invalid client token hints also fall back to the complete text. No token metadata
enters canonical/portable/retained explanation formats or changes their versions.

Original newlines, indentation, Unicode and half-open byte coordinates remain
Source-owned. Static CR uses an HTML character reference to avoid parser CRLF
normalization. Line numbers stay outside `code`; spans add no copied text. The
HTML parser cannot represent U+0000 in script-free DOM text: such an excerpt
explicitly discloses the replacement-character limitation, while the permitted
live JSON/text-node path retains NUL. Rendering never changes the retained bytes
or silently declares that exceptional offline text a byte-faithful DOM copy.
The range label and left rule identify the observed cited extent without inferring
more precise claim-to-line entailment or a patch. Colors are decorative, with
keyword weight/comment style, light/dark palettes and forced-color fallback;
horizontal scrolling preserves original line geometry at narrow widths.

### Explicit Work content composition

#### Independently admitted Work publications

Exact-current format 6 uses three publication subjects for the same Goal-backed
Work: `work_name`, `work_summary`, and `work` (article). These are Derived purposes,
not canonical entities or alternate Work identities. They use the same producer,
retained envelope, CachedSummary store, decoder, read barriers and Source validator.
CLI `work explain prepare/compose/record/delete --scope name|summary|article`
(default article) and MCP `work_explanation scope=name|summary|article` explicitly
select one scope. MCP request identity binds that exact subject; a request/retrieval
from another scope cannot authorize recording. No read or canonical write generates.

Name preparation contains only the current Goal identity/revision/field, original
Source metadata and relevant conflict relations. It admits exactly one Heading
grounded in `goal`, describing the requested action/problem, with no technical
citations or result assertion. Summary preparation follows the field selection in
[Independent Work progress publications](#independent-work-progress-publications):
Goal, latest nonblank report when present, current state, applicable recorded checks
and coverage, independent review/acceptance resets, material limits and direction.
It admits one Synopsis grounded in every selected field, preserving missing reports
and partial/failed/paused/no-change meaning. A report is no current-code verification;
technical assertions beyond it need their own permitted Source citations. Article
preparation retains the full course and technical dependencies. Every scope fingerprints
its exact Project/subject/language, current preparation instructions/budget, evidence
revisions, Source metadata and conflicts. Cited copies additionally bind Work revision,
Repository/Analysis identities, retrieval fingerprint, range/claim hashes and original
expiry. Uncited technical bodies are not dependencies of record-only publications.

Each successful explicit record creates one complete independently admitted envelope
under its subject/language purpose. Latest local insertion selects replacement only
within that purpose. Publication preservation is independent of cited body expiry;
every Source retains its own deadline and record-only scopes need no code copy. Deleting a publication removes its
languages/history without deleting sibling publications. Canonical correction or
forgetting invalidates/deletes all genuinely linked publications through existing
managed links/barriers. An independently expired, denied or invalid article is never partitioned, stripped
of dependencies or reused as a current card: recovery requires fresh preparation,
host authorship and admission. Failed admission leaves prior permitted output intact.

Counterexamples determine this boundary:

| Input/change | Name | Summary | Article |
| --- | --- | --- | --- |
| Goal only, no code | Meaningful requested-action name | Request and unreported outcome | Missing/partial detail remains explicit |
| New selected progress, even with blank report | Unchanged Goal name remains current | Stale; explicitly author supported current progress and qualifications | Full preparation becomes stale |
| Uncited technical copy expires | Record-only name remains current | Record-only report summary remains current | Admitted article remains readable; expired cited ranges have no body |
| Summary actually cites deleted Source | Goal name remains current | Withheld/stale; never drop citation after admission | Only affected publications become non-current |
| Goal correction/forgetting | Non-current/deleted | Non-current/deleted | Non-current/deleted |
| Different requested language | No language fallback | No language fallback | No language fallback |
| Replacement name/summary/article | Only that scope selects the new realization | No implicit prose merging or historical fallback | Exact publication provenance remains separate |

A single whole-document lifecycle unnecessarily couples a Goal name to unrelated
technical expiry. Splitting a stale document on read would change its admitted basis.
Per-paragraph article storage would create unnecessary editorial/replacement complexity.
The three scopes are the smallest meaningful publication boundary for these cases.
Readers expose separate name/summary/article availability and provenance, preserve
exact canonical state, Goal, Decisions and both event bases, and never label a safe
missing screen as successful normal content. Export/publication rechecks every used
scope independently. Offline copies retain the admitted identities and explicit
limits of their export instant; they never renew retention or access a Source.

CLI status/Recall, MCP read projections, Overview and Work catalog use those same
card scopes. Work detail labels the independent summary separately from article
prose; an unavailable article may use the current name as its heading with the
name's own realization identity. Source inspection links for a cited summary use
the exact `work_summary:WORK` subject and its own original unit/citation indices.
Documents label each scope rather than attributing combined wording to the article.
Document metadata, Viewer publication barriers and live observation context carry
every used publication independently, including record-only card content when the
article is unavailable. GET/render/export preserve Canonical and managed records.

`LocalOperations::compose_work_explanation` and Work CLI/MCP compose consume a
new host-authored heading, synopsis and reader-ordered narrative. Product derives
Source revisions, coordinates and Source/claim hashes from exact permitted reads;
MCP additionally requires retrieval in the same ephemeral generation request.
Compose persists nothing and invokes no model. Work record/read retain the single
v6 publication-scoped lifecycle; a fresh record-only document is allowed, while
technical claims keep Source dependencies. Canonical-only failures or missing
bodies are not reasons to extract stale title text. See the current reader ledger
for direct tests and outstanding semantic/human conditions.

### Technical article, verification and inspection contract

[Reader experience D-19–D-27](reader-experience-design.md) supersedes any earlier
fixed question-enum-to-screen-section, raw-dump-first or duplicated navigation
requirement. Evidence questions/roles remain grounding coordinates, not mandatory
headings. Work prose explains supported background, mechanism/cause (when observed
or explicitly inferred), actual attempts/change/comparison and result in suitable
reader order. No-change, error-free, no-Decision and no-retry tasks omit fictional
events. Direct technical prose can name mechanisms without repetitive report
attribution; material uncertainty remains beside the claim and in a short basis.

Article, structured verification, material warnings/limits, original instructions,
evidence index and administrative inspection have distinct reading responsibilities.
Verification lists available named checks, exact Command Source/run, selected target
snapshot (including whether execution state was rechecked), times, outcome/termination,
coverage, skipped/unstructured records and historical/current applicability. Similar
labels or invocation fingerprints alone do not establish a retest or assertion
coverage. Unrelated later passes cannot heal an earlier failure. Canonical reports,
local process observations and host interpretation retain their different provenance.

One persistent accessible document navigation replaces duplicate shortcut controls;
fragment/offline/keyboard/pane behavior and original protected actions survive.
Warnings state type, severity, relevance and safe action; current conclusion-changing
failures are prominent while historical adversity is qualified. The evidence index
connects claims by meaning/purpose to exact permitted records; full raw structs are
available through explicit inspection. Scoped search/filter/paging/relations/counts
must use Operations projections and Privacy barriers. No SQL or database-file bypass
is granted. These are target outcomes; previous v4 roles/rendering were only a partial
implementation, not proof that flexible articles, typed verification UI or a secure
inspector have been delivered.

The Work opening keeps compact failure and partial-coverage states. The native
failed-report disclosure holds the original report links and any linked passing
retry's exact reason for rejected comparability. When the opening carries this
comparison, verification narrative does not repeat the same structured reason.
Comparisons without an opening failure remain discoverable in verification.

The reader-question ledger in repository-intelligence.md maps existing producers
and known missing inputs. Explicit Source manifest/read and preparation/composition
are separate steps: a canonical plan does not automatically incorporate every body,
and a missing Checkpoint cannot manufacture attempts, verification or Decision.

### Flexible article production

Current preparation begins with Source-derived reader questions and material
qualifiers. Repository explanations connect purpose to actual use/resume flows,
cooperating responsibilities and supported reasons; a generic record-relationship
ordering must not override the subject's questions. Work explains its actual
activity and supported finding before supporting mechanism. Investigation,
failed/paused/no-change and sparse records do not require an invented patch or
result. Cases, reports, executions and acceptance remain separate units.

Paragraphs follow reasoning units, with terms explained at first relevant use.
Languages preserve facts, conditions and useful grouping without literal parity.
Existing grounded caption/narrative and display roles express a figure's purpose,
scope and relevant phase meaning; prose explains consequences instead of repeating
its relation inventory. No new role/model or renderer-generated phase name is
needed for these obligations. All authored words retain ordinary claim identity,
Source admission, traversal, fingerprint and budgets. New editorial guidance
changes current article preparation hashes only; supported retained publications
keep the accepted retained-read separation. Independent Goal names/progress
summaries retain their own instructions, evidence and preparation identities.

Preparation now gives the authorized host a source-first editorial pass: identify
missing explanatory steps, organize actual topics, author useful section headings
and read each causal bridge against original evidence. Short single-topic answers
can stay unheaded; neither section counts nor enum order establish adequacy.
The shared `article_sections` contract groups exact original unit indices into
article, verification and limits layers. A heading introduces the next content
unit; layer changes end a group. Empty/consecutive headings and headings followed
by a title/synopsis are rejected before retention. All labels remain ordinary
grounded units, with their existing complete dependency traversal. The ephemeral
public `sections` read metadata contains only indices/layers, never new prose.
It neither synthesizes missing headings nor makes unstructured prose semantically
approved. General admission still allows truthful short/partial content.

The exact-current v6 reader stream adds `section_heading` and `narrative`, paired
`comparison_condition` / `comparison_result`, and cited `flow_step` fragments.
Each fragment uses the existing question/text/evidence_keys/citations envelope,
common exhaustive traversal and validity within its admitted publication scope. No nested generated
strings, extra retention store or format-dependent decoder exists. Conditions
precede their adjacent result; all other sections follow the author's order.
Comparison units render as ordinary paragraphs, with the same typography and
claim-specific evidence actions as surrounding prose. A separate comparison topic
uses an authored `section_heading`, rather than an implicit bordered card or a
heading inferred during reads. Work detail also exposes its exact list identity
as labelled supporting text above the title, independent of article availability.
Section headings are bounded to 240 characters; existing aggregate budgets remain.
Work and Decision compose require a fresh authored heading and synopsis. General
record admission still permits partial documents; unsupported detail is omitted.

Work CLI prepare includes its explicit Source inventory; the host selects and reads
permitted caller, callee, configuration, test and before/current material. Missing
Source, unobserved execution or absent before-state cannot be supplied by prose.
Work prose summarizes command outcomes with precise citations and only necessary
short diagnostic quotes. Complete JSON reports and execution logs remain in Source
inspection instead of being repeated in the article. This is authoring guidance,
not structural proof of readability or semantic approval.
Repository CLI prepare identifies its exact Analysis Snapshot and separate repository
observation, Source read and analysis-evidence entry points. Preparation grants no
body authority, observes no files and never substitutes the Decision-only boundary.
Repository preparation has its own source-first investigation guidance, independent
of Work correction/attempt authoring. Before prose, the host discovers responsibilities
and questions from real entry points/configuration and follows permitted implementation,
caller/callee, persistence, transport and failure paths across the system. Inventory,
analyzed topology, investigated Sources, explained topics and unknown/omitted areas
are separate scopes. Counts/hashes do not supply material questions or finished meaning.
The overview integrates boundaries before selective detail; sections and their count
follow the actual repository. Missing causal bridges remain explicit. This guidance
changes preparation fingerprints, not v6 representation or numeric budgets. Generic
headings retain grounding because a self-declared role cannot prove nonassertiveness;
the Viewer keeps their actions quiet without removing any dependency. Source-first
semantic review remains necessary even for correctly cited headings and body claims.
Decision CLI compose and MCP `decision_explanation` use the exact recorded Question,
alternatives, recommendation/rationale, user choice/optional reason and scope. They
grant no Work Source authority. Preparation, compose and record never dispatch a
model; the authorized active host supplies semantics. All public readers carry the
same admitted units. Viewer uses actual section names and typed comparisons/flows
in live/offline output, without fixed enum-titled sections or additional generation.

### Independent verification and evidence reads

`WorkReading.verification_report` is a read model over original Checkpoint facts,
Command Sources and permitted same-Work SourceObservation metadata. It is independent
of article presence, language, generation and excerpt selection. Each report row
retains Checkpoint/revision/original vector position (not a test ID), observation
time, reported state, exact original quotation, exact Command Source link, later
recorded changes and typed Unknown/Historical applicability. Free text is not
parsed into authoritative intended checks, assertion details or repair causality.
NotRun remains distinct from absence. Historical quotation-only producers retain no typed comparable relation, so their
comparison stays Unresolved. The explicit scoped-check producer records exact run,
artifact and prior Checkpoint basis; readers compare only that recorded relation. A subsequent
unrelated pass never repairs a failure or grants current coverage.

Canonical execution metadata survives unavailable disposable bodies as separately
qualified historical evidence. Permitted command copies add exact operation/window,
Work revision, selected Repository/Analysis Snapshot, target-not-rechecked limit,
expiry, stream representation/count/completeness, timeout/cancellation/signal.
Historical environment and assertion detail remain NotObserved; exit zero alone supplies none.
New scoped facts expose declared coverage/environment and stream-bound operator
assertion reports separately from measured process metadata.
Unavailable, deleted, expired and changed copies remove observation-derived fields.
Every enriched execution uses the existing exact Work/source read barrier.

CLI `work verification --work ID`, MCP `work_explanation action=verification`, and
ordinary public Work reads expose this same typed report without a generation
request. Viewer live/offline and CLI display at most 64 reports and 32 executions,
show totals/displayed counts and retain full original inspection. Review/acceptance
remain independent original dimensions. `QuestionAnswers.evidence_index` maps exact
unit indices to admitted keys/citations; typed `cautions` expose verification risks
without a packed status string. The index quotes admitted wording behind disclosure,
never authors new claims. Canonical originals and full audit remain inspectable.

Viewer publication carries exact Work/source observation fingerprints, including
retention metadata, separately from article provenance. Mutation-locked publication
rechecks those dependencies even when no article exists. Expiry/deletion/change
rejects the old render; it never silently drops fields to publish that generation.


### Reader presentation of independent reports

Viewer joins original verification rows only by exact Command Source identity.
Recorded labels are presentation, not parsed check names. Numeric exit/termination,
window, selected target/not-rechecked limitation, body state, environment/assertion
availability, timeout/signal/cancellation and stream capture each retain separate
attribution. Record-only outcomes remain honest quotations. All report originals,
including rows beyond display bounds, remain in an explicitly disclosed JSON read
model and independent canonical audit. No assertion or comparable retest is inferred from labels, quotations or exits.

The shared live/offline article renderer uses one compact native TOC disclosure.
Both the closed control and expanded outline remain sticky after deep scrolling,
with a bounded independently scrollable list and target offsets that keep the
selected text visible. Basic links work without JavaScript. Material warning labels distinguish latest reported failure, prior adverse
observations, coverage uncertainty, Source unavailability and rejected acceptance;
missing prose alone is not critical. Claim-purpose evidence disclosures point to
exact admitted Source selections and original records, with code before optional
observation metadata in the focused pane. These presentation changes alter no
retained format, authority, public route, protected action or generation policy.
Technical browser results remain separate from semantic and human acceptance.

Authored primary section headings now populate that same navigator in their
original order, only when their section has substantive content. Short unheaded
documents need no synthesized heading or primary introduction link. Supplemental
verification, limits and original-record destinations form one secondary group. Verification and limits
consume their separately grouped units, preserving original indices and citations.
Their authored subheadings are nested within their reading layer. The independent
card summary is disclosed in inspection when an article has its own lead, and
remains visible when the article is unavailable. Evidence index entries use the
shared section/layer metadata; they cannot borrow the preceding article heading
for a limitation that has moved into its own layer. Generic navigation shortcuts
and repeated equivalent per-entry cautions are consolidated, without removing
material warnings, lifecycle diagnostics or exact supporting record references.

### Purpose-led local inspection

D-24 / AC-22 uses a bounded Operations query over already authorized Project read
models, with class, role, lifecycle, literal visible-summary search and stable
identity pagination. Exact revision/field reads reuse existing evidence readers;
relations use explicit canonical IDs and independently admitted endpoints. Full
raw envelopes belong behind intentional inspection. Analysis health/recovery and
Documents preview/export, memory and general evidence inspection remain
CLI/MCP/Operations capabilities. D-30 removes their Viewer routes; contextual
Work/Repository evidence indices retain exact citation and return paths. See the [inspection threat model](privacy-and-provider-boundary.md#bounded-project-data-inspection-threat-model).
No durable schema or format changes are needed for this request-local projection.

Scoped verification rows retain the original canonical `ScopedCheckRun` separately
from disposable execution observation. Expired/deleted stdout cannot erase that
reported assertion, sampled artifacts or recorded comparison basis, and cannot
make output available. `CapturedArtifactsAtExecution` is limited to original sampled
paths; current whole-tree applicability remains unestablished. An explicit retest
selects an exact prior same-Work Checkpoint revision/vector position/Source. The
reader returns Comparable only for equal check key/purpose/assertion, known equal
operator environment and declared coverage, same invocation/path scope, observed
assertions, stable samples and measured same/changed-artifacts relation. Otherwise
the linked run is NotComparable with a typed reason. Unlinked passes stay Unresolved.
Original failures never change state, even when a later scoped rerun passes.
Operators link an actual retry to its exact prior run even when conditions differ.
Record sandbox or authorization changes in the declared environment and the
reason for linking the runs. The relationship retains chronology and scope while
the comparison verdict remains independent.

CLI text/JSON, MCP verification, selected Work detail, live Viewer and script-free
offline publication use the same independent typed report. Viewer discloses original
run window, artifact hashes, declared scope/environment, assertion provenance and
prior identity/rationale. No article, generation or citation selection is required.
Existing bounded display and publication revalidation remain authoritative.

#### Inspection query resource contract

Exact permitted counts and continuation fingerprints require scanning the requested
class and hashing every matching admitted row, including its complete admitted
relationships. They are not constant-cost operations or limited to the displayed
1–20 rows. Operations builds a request-local borrowed-record/identity/relationship
index, resolves endpoints by class and identity, and streams rows in the existing
stable identity order into the existing fingerprint encoding. Only one transient
rich row and at most the requested page are retained; other record classes do not
materialize quotation/field/metadata payloads. Relationship continuation uses that
same read/index pass rather than rebuilding all rows a second time.

For N admitted records, E explicit admitted relationships and B owner-read input
bytes, index memory is O(N + E), separate from the existing O(B) owned store read
bases. Index construction uses ordered lookups, O((N + E) log N), plus per-node
relationship ordering; query work includes requested-class rows and serialized
permitted matching relationship bytes. One high-degree row can still require O(E)
transient relationship storage. No persisted cache, hidden body hash, arbitrary
record cap, approximate/zero unavailable count or new source reader is introduced.
Candidate bulk admission shares the existing omission precedence and indexes
pending-forgetting identities without cloning complete Candidate content graphs.
`InspectionReadCost` distinguishes canonical/auxiliary reads, index construction,
visited/matched/retained rows, admitted edges and fingerprint byte work. Its counters
are not allocator or RSS measurements. Existing store decoding and invalidation
costs remain distinct; no constant-time side-channel guarantee or absolute Project
size/latency SLA is established by this projection contract.

Related Decisions render as sections within their actual Work reading hierarchy.
The Work owns one page-level outline, including each selected Decision title;
Decision canonical statements, generated prose and evidence retain independent
publication identity and availability. Source panes remain siblings of the Work
article, with Work-scoped DOM origins even when a Decision applies to several
Works. Canonical question, alternatives/consequences, recommendation/reason,
user choice/optional reason and applicability survive missing Decision prose.

Generated documents distinguish bounded display catalogues from exact Source
membership already retained in their materialized Work/Decision reading. A
canonical Source-status witness with actual record availability may supply the
same ID/freshness when its catalogue row was omitted; an ID or generated prose
alone cannot. Missing witnesses still reject unknown Source references, and
conflicting freshness is Unknown. This changes neither catalogue/output limits
nor Source-body read permission, retention, graph/history or independent article
lifetimes. Document metadata and grounding validation use the same witness set.
Selected Work code topology retains its exact canonical Source-status witnesses
when it is attached to Work reading, including Sources outside the Work-only
canonical scope or display catalogue. Topology identity alone does not establish
membership or currentness; unavailable and unknown states remain explicit.

### Publication-scoped reader fragments

Viewer anchor namespaces derive from a structured Project, subject, publication
scope, requested language, current/unavailable state and realization identity.
Missing Work name/summary/article publications never borrow identity from equal
prose or empty facts. Stable unit/citation indices retain the original Source
selection authority; DOM identity grants no additional read permission. Whole
script-free snapshots must have one target for every internal link, including
multiple Works and related Decisions. This presentation metadata changes no
retained explanation format or decoder.

### Progressive supporting reads

Verification uses a short typed report digest in normal flow and one closed native
disclosure for exact command labels, run/environment details and check histories.
Unresolved failures remain visible with links to their exact report, including
when a different later check passes. Historical applicability comes from recorded
changes or an explicitly comparable passing rerun, never from being older than
another report. All original facts and declared coverage limits remain inspectable.
The evidence index is one closed disclosure. Default adjacent Source actions
prioritize technical mechanism/cause/result claims. Authored names, article/section
headings and lead provenance are deliberately available in that index rather than
repeated prominent inline actions (Reader D-34 / AC-32). All original units,
evidence keys and citations remain admitted, retained and revalidated unchanged;
role-based presentation cannot prove semantic sufficiency or relax source authority. Missing summary and article availability have distinct
messages without repeating the complete unavailable-publication fallback.

Failure and unavailability notices own their state, current reading impact and exact
inspection actions in a single wrapping boundary. Historical failure labels and
routes remain visible; original diagnostics remain deliberate disclosures. A later
unrelated pass changes neither that notice's attribution nor its report targets.

### Persistent outline and repository reading hierarchy

[Reader D-35–37 / AC-33–35](reader-experience-design.md) require a compact persistent
outline whose expanded trigger/list remain in the viewport after deep scrolling.
The list has bounded independent scrolling; selection reveals the exact target
without overlay and restores focus. Native no-script disclosure/fragment navigation
remains functional. Page-unique publication namespaces and original unit/citation
indices remain unchanged, including unavailable publications and independent cards.

Repository reading keeps a short truthful scope and result-changing unresolved
failures near the opening. Routine Source counts, inventory/capability/coverage
counts and unsupported/investigated/excluded detail live in existing optional
inspection. Exact facts still reach CLI/MCP and offline supporting disclosures.
This reorders presentation only: repository-wide semantic purpose is system roles,
cooperation and representative flows, never one Work topic relabeled as the system.
Existing per-unit current-code admission (including Repository headings/synopsis)
remains in force. A later evidenced authoring/admission change owns any repair to
that rule or budget/publication constraints; hiding a link removes no dependency.

### Grounded concept and sequence publications

The sole writer and decoder use exact-current `volicord_explanation` version 10.
The current grounded-display contract below supersedes the historical prose-span
label representation described in this section. The earlier v8 added `diagrams` to the exact admitted
publication, supporting concept relationships, components, guarded flowcharts, owned states and UML implementation sequences.
The earlier flat `flow_step` admission and v6 no-diagram disposition are historical;
ordered prose alone does not satisfy the required visual understanding outcome.

A concept has shared typed nodes and directed typed relations; a sequence has typed
participants and vector-ordered groups of messages with sequential or parallel
meaning and optional conditions. Labels, title and conditions are exact UTF-8
selections of ordinary Source-grounded units. The full caption unit identifies scope,
static interpretation, uncertainty and non-effects. `record`, `context_role`,
`reading_group`, `component` and `participant` are explanation classes; they do not
create canonical entities. In particular Goal/Purpose are ContextItem roles, and
Work groups the Goal identity and explicitly linked Checkpoints/Decisions.

Compose seals each figure's complete meaning plus preparation, requested language
and all referenced units/citations. Endpoints, relationship/message type, conditions,
ordering/parallelism and captions affect that semantic fingerprint; valid hashes
still establish identity rather than entailment. Exact Source assessment remains
independent. Every authored string lives in `generated_units()`; `labels()` exhausts
all semantic selections. Ordinary citation/dependency traversal therefore covers
nested labels, guards and captions, without a second Source authority. Figure and
element IDs are bounded tokens, never display strings or Source locators.

MCP tool discovery describes every nested diagram field, including label spans,
the meaning union, node/participant identity, directed relations and ordered
message groups. These descriptions expose the same admitted semantics to the
authoring host; they add no format, authority or independent text channel.

Whole-publication limits remain unchanged: 32 units, four figures, 12 nodes and
20 relations/messages per figure, 12 sequence groups and 96 printable characters per
label. Empty/missing/duplicate elements, unknown shapes/fields, unbound selections,
foreign preparation/language, edited seals and non-current envelopes fail admission.
Name/summary and Decision publications cannot carry diagrams. There is no conversion
or partial salvage. Retention/currentness/publication atomicity use the same managed
record and all original dependencies; ordinary reads generate nothing.

Public CLI/MCP ordinary answers and complete publication pages include the exact
semantics and seal. Human text includes endpoints, relation types, conditions and
explicit parallel groups. Live and self-contained offline Viewer render the same
meaning through in-tree `volicord-static-svg/11` plus a faithful linear alternative.
Layout coordinates and SVG are presentation only. Relations show their exact admitted
wording first; numbered keys and localized relationship kinds remain secondary.
The visible label, accessible name, text representation and selected claim retain the
same endpoints, conditions and wording. Fixed node/relation/message vocabulary,
state-owner and conditional/ordering explanations follow UI locale; authored labels,
code/protocol/state identifiers and wire enum values remain exact. The default CLI
text representation retains its English fixed vocabulary; the Viewer requests the
localized representation without changing retained content or semantic fingerprints.
Sequence lifelines, self messages, guard frames and return dashes do not assert observation.
Parallel messages occupy separate dashed UML `par` operands; their row labels are
identifiers, not an ordering claim. Sequential groups have no operand separators.
The local renderer has no dependency, markup interpreter, remote asset or process;
all authored text is escaped. SVG is bounded to 256 KiB per figure. Failure is explicit,
leaves the admitted text where available and never counts as visual completion.
Native scroll/anchors and existing exact-citation/Source return remain usable without
script; no browser zoom interception or whole-page scaling is introduced.

The existing architecture SVG primitive describes analyzed topology, not authored
publication claims, so it cannot provide this semantic path by itself. A general
Mermaid/PlantUML interpreter would add grammar, packaging and execution dependencies
for these bounded shapes. The in-tree renderer avoids that cost and introduces no
third-party renderer license or bundled assets. It is purpose-built, not a general
UML editor. This checkout declares no separate renderer package license; this is
not a claim about wider project licensing. Rendering/first display and complete
public reading costs must be measured separately; no budget is raised for diagrams.

### Diagram selection and exact return

Each node, relation, condition and message has a publication/language-scoped SVG
origin and its own concise claim panel; a faithful text list reaches the same panel.
Claims keep original unit/citation indices and show purposeful implementation
buttons with inspectable file/range labels. Several elements may share a unit and
Source payload without sharing their return positions or inventing a new binding.
The default caption appears once; quiet caption provenance stays in Evidence.

Live Source fragments may carry `!<diagram-claim-id>` after the exact Source-point
ID. The client accepts this only when the current DOM claim contains that exact
Source action. Reload/history therefore restore a bound origin without granting
another read selector or changing the HTTP citation protocol. Source return focuses
the selected claim; element return restores original SVG/text trigger, page and
figure scrolling. Foreign/stale origins produce an unavailable fragment notice.
The native no-script href remains the exact Source anchor; browser Back and the
Source's named diagram-return disclosure reach each original claim/element.

Local controls expose 75–200% figure zoom, reset and bounded reading-area expansion.
Native keyboard panning, page scrolling and browser zoom remain available. These
controls change presentation only and are absent without script. SVG/text identity,
claim selection, code bytes and native return anchors survive in offline HTML.
A known changed/expired/deleted/withheld/comparison-unavailable/unavailable/missing/
corrupt/unsupported live citation failure
removes that realization's cached SVG, text alternative and claim panels, retaining
only opaque focus/return IDs and a safe unavailable notice. A distributed static
export cannot promise revocation or a new live comparison.

### Complete flow and state vocabulary

Version 8 shares nodes/relations for concept, component, flowchart and state figures.
Components distinguish dependency, production, data flow and control flow; arrow direction
is the authored relationship, never a dependency inferred from event direction. Flowcharts
use process, guarded branch, initial and final nodes and control-flow edges. Each branch
requires at least two guarded outcomes. State figures require a separately grounded owner,
state/initial/final nodes and event-labelled transitions with optional guards. Initial nodes
have no incoming and final nodes no outgoing edges. Every node participates in a relation.
Self transitions are supported; concept/component self relations are refused. Unsupported
node/edge classes fail the complete figure rather than degrade to generic boxes. State
ownership participates in labels, seal, Source lifecycle, public text and selectable origins.
Stored enum values preserve meaning; visible words, conditions and labels remain grounded
reader content. This bounded vocabulary asserts no UML composition, inheritance or
multiplicity. Conditions and unordered parallel operands remain explicit in SVG and text.

### Claim-led evidence and local applicability

Visible prose actions derive a bounded printable name from the exact admitted citation
claim (72 characters, with an explicit ellipsis when longer); they retain full use/path/range
in accessible detail and a separate wrapping range label. No new authored string bypasses
grounding and no truncation changes the bound claim or Source. Diagram action names use
validated printable grounded label selections. Purpose names are navigation, not new
claims or inferred file authority. Authors split broad effects into qualified claim units.
Concept/component/flow/state figures expose a visible numbered relationship key with
endpoints, wording, type and guard; it reaches the same publication-scoped claim as SVG.
A selection shows the selected wording and its complete material qualification; Source
continues to carry the exact bound claim with full article context available by return.
Workless Overview offers repository reading independently of canonical Purpose and Work.
Applicability explicitly says local comparison and no remote freshness check; snapshots
state that neither live nor remote checks occur in the distributed file.

### Responsive figure and history restoration

The persistent outline includes exact publication-scoped figure destinations, with
focusable native anchors. Controls retain native keyboard panning and browser/page
scrolling. Expansion exposes its pressed state and controlled viewport; Escape closes
it and restores the activation control, page position and local pan without a focus
trap. Caption, claim, path and controls wrap independently; only the figure scrolls
in two dimensions. Native fragment navigation updates CSS targets as well as history.

Each SVG/text activation and evidence activation owns a bounded ephemeral return
record. History entries retain their original activation rather than a latest value
keyed by label or element alone. These records carry presentation focus/offset only;
publication, language, realization and exact citation remain authority. Reload without
an ephemeral trigger falls back to the exact bound claim/element, never a similar name.
Repeated apply/resize callbacks do not steal focus from current figure controls.
Sources retain desktop article context and narrow focused code with explicit return.
No-JS uses the same figures, relationship key, text and exact embedded bytes through
native fragments; distributed exports promise neither live checks nor revocation.

Several figures may deliberately select one qualified caption unit. Display its full
basis once and link later figures to that exact caption, while each figure retains
its own title, semantic seal, elements, claims and return identity. Each faithful text
alternative remains self-contained. Sharing a scope claim never merges independent
relationship claims or discards Source bindings. This uses existing v8 references;
it changes no retained shape, authority, byte budget or version boundary.

Concept/component relationships use stable layers of the directed condensation graph;
cyclic nodes share a layer without reversing edges. Independent columns share label
bands, while multiple incoming labels and self transitions reserve their full text
height. Flowcharts retain guarded branches and initial/final shapes; states retain
selectable ownership and event/guard transitions. A bounded rectilinear visibility
grid routes around all padded node and label rectangles, choosing short paths and
penalizing bends. Each edge retains its own boundary port and exact target.
Conservative wide-character wrapping increases space instead of shrinking text.
Sequence participant order is unchanged; each message reserves its own label height,
and both self-call legs stay outside the complete text block. Optional groups use an
`opt` frame and inner `strict`/`par` frame with localized explanations. Parallel operands
remain separate. Renderer identity 4 changes presentation only; retained semantics,
versions, Source bindings and budgets are unchanged. Existing expansion, scale, native
pan, exact figure/claim/Source returns and script-free alternatives remain the detail
navigation; no renderer-only semantic scenes or inferred groups are introduced.

Exact Source-button return is restored after native fragment focus as well as during
the initiating event, guarded by the unchanged fragment and selected point. A later
user-selected control keeps its focus; reload without an activating button returns
to the exact claim.

Every unmodified Source-button activation records its own return, including a desktop
switch while another nonmodal Source is selected. An unavailable activation token
falls back to the exact originating claim; a latest-button-per-claim map cannot
substitute for the missing activation or restore another citation's scroll position.
Reactivating the same live Source fragment rechecks the permitted bytes instead of
treating the unchanged URL as a new authority check.

On first scripted display, horizontally center a first-row node in its local
viewport. Outer routing lanes must not be the only initial narrow-screen content.
Initialize once per figure without changing type size, semantic identity, page scroll
or later pan/return positions. Native no-script scrolling and the complete relationship
list remain available; initial framing is presentation only.
Self-contained offline exports remain script-free. Figure expansion, scale controls
and automatic initial framing are live enhancements; static figures retain native
scrolling and complete relationship, claim, citation and return links.
Static exports omit the live figure-control markup itself, including controls
for figures in verification/limits layers. Hidden live buttons are not offline
capabilities. The two inert native shell close controls retain their separate role.

### Complete critical visual evidence consumption

Critical reading includes permission and lifecycle implementing windows, not only
successful compose/record paths. Reinspection of the original five omitted Volicord
windows requires included-path/root/full-file-hash capture checks, separate canonical
identity/body retention failure, current-file validation, and complete repository
Source identity/lifetime validation. The initial combined concept/component/flow
publication needed 44,536 distinct UTF-8 Source bytes in 16 windows. Completing the
repository-comparison helper adds the missing fifth historical permission/lifecycle
window: 46,260 bytes across 17 windows (largest 7,162), versus the prior 32,768-byte
aggregate. These are distinct payloads, not duplicate claim references. Shared claim references cannot remove those
distinct bytes. The read-only embedded aggregate is therefore 49,152 bytes; each
Source capture/window remains 16,384, citation pages 4,096, response 49,152 and retained
content 147,456. No preparation, source authority, gate or transport ceiling changes.
This policy supersedes earlier 32 KiB aggregate descriptions. Complete-window
allocation first preserves the established 32 KiB authored bundle selection, then
uses the added capacity for whole supporting windows. A newly fitting early
inventory bundle cannot evict an already complete later mechanism. Exact
affected-claim/element omissions remain mandatory beyond the aggregate bound.

Diagram text identifies its figure, nodes and edge/message endpoints with admitted
IDs as well as labels. Equal display names cannot collapse separate participants,
relations, ordering or return identities. Complete MCP reconstruction compares all
figure semantics with the original recorded realization, not the compact helper.
Read-only presentation changes do not convert older explanation formats or alter
v8 preparation, seals, recording identity, dependency expiry or canonical authority.

The local SVG boundary independently checks node, relationship/message, group,
label and identifier budgets before layout/allocation, including the renderer-owned
namespace used in marker references. Oversized labels/IDs fail before formatting
or scanning unbounded strings. The existing 256 KiB final figure ceiling still
applies; all work is bounded by 12 nodes, 20 edges/messages and 12 groups. No
recursive grammar, child process, plugin, remote asset or rendering service exists.
The upstream semantic admission/seal remains separate: passing a renderer check
provides no Source authority. Failed rendering returns no partial SVG, while the
admitted alternative and explicit visual-failure notice remain available only
when current publication dependencies permit them. Renderer ID 3's normal output
is unchanged; no render cache, new dependency, asset or license is introduced.

### Exact publication citation identity

Content/realization equality is not managed publication identity. Ordinary published
provenance carries the store-assigned `publication_id`; record receipts and complete
pages expose the same identity. Exact citation reads require it in MCP selectors
and live HTTP URLs, and return it with the exact claim/Source binding. Republishing
identical wording keeps its semantic/realization seal but replaces the managed ID:
an older citation is Changed, with no body and no implicit rebinding. Each page still
revalidates all dependencies, not only the selected element or citation.

Publication ID is assigned only by the managed writer/reader. It is skipped in the
retained explanation envelope and cannot be supplied through authoring. Current v8
realizations/preparations and their response/retained bounds are unchanged. Source
navigation namespaces include managed ID, so old equal-worded links cannot select
new figure/claim origins. Publication authority loss still withholds cached prose, code and diagram meaning.
Ordinary Source expiry removes affected cached code without erasing the explanation.
Generated-document metadata advances independently to 11 because embedded publication
provenance now preserves this managed output identity; canonical, Source-copy, bundle,
Analysis Snapshot and explanation versions do not change.

### Request-owned comparison and shared code payloads

Repository explanation preparation returns an internal request-owned verified
metadata/snapshot basis. Source validation can consume that exact Project/Analysis
basis in the same operation rather than reload metadata and repeat its complete
repository comparison. Every Source still passes current association, canonical
availability, format, immutable body, binding, expiry, claim/range and current-file
checks. The next page/citation/render/export revalidation constructs a new basis,
including uncited files. There is no persisted comparison, TTL, render cache or
cross-request freshness receipt. Work reads retain their own snapshot checks.

Live and offline HTML embed a complete payload once per exact Source/range binding.
Every claim/citation keeps its own point and provenance. Repeated points link to a
native alias beside the shared code with an exact return to that original point;
the shared view hides the first claim's unrelated quote and points to the selected
claim's provenance. SVG/text element origins remain separate. Native keyboard
anchors work without script; live citation reads still fetch fresh permitted bytes.
Known Source loss removes the physical shared payload as well as fetched panels and
figure alternatives. Exported static bytes record their export basis and cannot
promise future revocation. This changes no retained format or Source authority.

A typed live citation failure applies to its entire managed publication. Remove
all its cached Source windows, shared aliases, generated prose, headings, captions,
figure alternatives and evidence-index previews, including closed disclosures.
Keep opaque native return positions and a safe unavailable notice. Scope this by
managed publication ID, not Source ID or equal realization text: independently
admitted Work name/summary content retains its own authority. An untyped network
failure establishes no publication-wide authority change. These are local DOM
invalidation rules, not revocation of previously distributed static exports.

#### Shared native evidence presentation — 2026-11-07

Each publication/view/diagram-element origin has one native heading, exact element
return and covering-range menu, shared by its citation fragments. Each fragment
still selects its own full claim/Source binding and original point. The retained
shared-code fragment also resolves to that exact point; it grants no additional
bytes. Live selection continues to validate the original association and uses its
single contextual dropdown. Native selected path, complete code and observation
records remain in that order, with the contextual header available during scrolling.

Pane-local point/code ordinals compact derived CSS selection only. They are neither
Source keys nor transport selectors. CSS resolves targets within their own pane;
each generated rule is qualified by that pane's rendering namespace so another
publication's equal local ordinals cannot reveal an unrelated code window.
Permission still belongs to the original publication and Source readers. Physical
code keys include every `same_source_range` field, excluding only claim coordinates
and hash. Equal text, overlapping windows or a different Source/revision/observation
never establish authority or permit a union. Expiry removes all payloads for that
Source, including overlapping windows, while independently permitted Sources keep
their own bodies. Publication denial also clears shared native contexts. Fetch-created
code and expiry placeholders preserve only the derived pane selection key.

This replaces repeated origin headers/menus and per-alias style elements, without
changing retained representation, response budgets, transport, admitted prose,
range hashes, semantic origins or historical publication validation. Distributed
script-free exports retain their own original bytes and return interfaces.

#### Complete embedded code capacity — accepted 2026-11-07

The user-approved aggregate is now **65,536 UTF-8 bytes**, superseding the earlier
49,152-byte aggregate only. A valid 55,000-byte independent-window publication
fits response/retained admission but previously omitted two 5,000-byte windows.
Its lack of overlap is a direct counterexample to deduplication as a capacity fix.
The increase is bounded to one existing maximum window, with unchanged 32 KiB
bundle allocation, 16,384-byte individual windows and 4,096-byte citation pages.
Whole windows still share allocation only under their admitted Source/range binding.

Required complete sets at 65,535/65,536 bytes embed without omission; at 65,537,
whole-window omissions remain explicit. All exact citations stay inspectable, with
complete live/MCP paging even for windows omitted from the static embedding. A
partial offline scope is never labelled complete. There is no unvalidated sidecar,
automatic partition or larger response, retained envelope or public wire bound.

The additional read-time text can increase highlighting, line-number DOM, rendered
HTML, memory and export size; its raw byte increment is not an HTML/RSS estimate.
It creates no new retained record and reads only existing permitted Source copies.
Old admitted publications retain their own meaning/hashes and independently checked
bodies; new writes still validate the current basis. Exact-current formats and
every Source's permission, lifetime, deletion and forgetting scope remain unchanged.

### Actual human CLI explanation consumption

Human Recall renders the compact profile as reading rather than recursively
printing its internal object fields. It distinguishes the separately readable
host interpretation, canonical facts/states, user choice/reason and agent
recommendation/reason. Exact Project/Work IDs and full inspection arguments stay
behind the explicit JSON route; a missing generated title retains a labeled
canonical Goal quotation. A separately current article or independent summary
does not require dumping original audit paragraphs into ordinary reading.
The bounded JSON still retains canonical result evidence and exact full-article
references. Viewer lifecycle controls recover the complete Work and Decision
publications through those actual references, while deletion and forgetting
still block stale document/snapshot publication. Unknown transport state is
distinct from an explicitly unavailable interpretation.

Repository and Work human output share the same explanation renderer. In addition
to admitted prose, it emits figure IDs, distinct node/message/edge endpoints,
conditions, sequential/parallel semantics, captions, managed publication/realization
identity and zero-based unit/citation coordinates with exact Source ranges/hashes.
Complete embedded windows remain available in that bounded output. JSON remains the
exact machine-readable representation; human output is not a diagram schema dump.
Terminal control characters in explanation/Source text are escaped visibly, with
an exact-byte JSON alternative. They cannot become OSC/ANSI terminal commands.
Source loss removes both the diagram alternative and dependent code on the next
CLI read; the public text path cannot resurrect a previous publication.

### Selected connection reading

The selected relationship/message claim repeats its exact admitted endpoints,
direction, wording, type and condition in a wrapping vertical detail. Endpoint IDs
remain visible when names repeat. Sequence details retain their original group and
message ordinal, sequential/parallel qualification and group condition; state
details retain ownership. This is an explicitly selected connection from the full
figure, not a reduced overview, inferred subsystem or execution trace. The complete
SVG, caption, text alternative and all elements remain available. A visible message
index reaches these details without requiring horizontal panning. Native links
work in script-free exports, and live activation uses the existing per-activation
figure/Source return records. The detail and index have the same publication-wide
withholding boundary as their figure. No retained format or semantic seal changes.

Live citation responses must match every field of the independently rendered
admitted citation, including revisions, observation/snapshot identity, locator,
claim/range hashes and use. Internally consistent response coordinates alone are
insufficient. Remaining-byte and continuation fields must exactly account for the
selected page. A complete single-page response must hash to the admitted range
digest. For a paginated range, the live document supplies page digests derived
from the admitted retained bytes using the same UTF-8 boundaries as the endpoint.
The browser verifies each response's bytes and displayed line coordinates
before displaying them. The first line comes from the admitted range and each
continuation starts after the verified prefix's line feeds. The final line must
match the admitted range. A verified
prefix can appear while a continuation is pending. A failed integrity check
removes the displayed range. Server-side revalidation and publication-wide
typed failure handling retain their existing responsibility.
The browser validates the response against the selected citation before the reader
updates the publication state or displays Source bytes. The reader owns selection,
cancellation, and display state.
The publication-wide unavailable notice preserves the localized typed cause after
removing dependent content; a deleted/expired/changed cause must not disappear with
the removed citation control. Native opaque return positions remain usable.

Ordinary entry shows the complete connected figure after its purpose/scope caption
and before selected detail. The prior first-connection card with a closed full-layout
disclosure is superseded by the overview-first Reader decision. A connection appears
only after deliberate selection; previous/next links remain secondary navigation.
Graph enumeration and parallel operand enumeration assert no execution order.
The Reader's 2026-10-30 entry contract supersedes the former no-required-pan rule.
Purpose/scope, a readable start and discoverable navigation are required; deliberate
movement may reveal further endpoints. Merely exposing an unexplained clipped SVG
or shrinking its labels is not completion. Small inline figures remain appropriate;
this contract does not mandate a camera for every diagram or select a new default.
Complete authored predicates and short standalone names remain cited prose spans;
rendering may reflow them, but cannot invent, truncate or infer meaning/grouping.
Each graph annotation visibly repeats its exact admitted source and target names
with a directional arrow, alongside the complete predicate and guard. A type shared
by multiple nodes or by all relations may appear once in a visible, localized
figure key. Mixed types stay attached to their own elements; a key cannot hide
their differences. Complete types remain in selected detail and the faithful text.
Duplicate names include their admitted element IDs. These endpoint references are
presentation of existing sealed meaning, not new summaries. Shared nodes and their
connected routes remain visible; annotations do not replace the map with a list.
Non-sequence relationship annotations have no ordinal that could imply execution
order. Narrow geometry gives relations full reading width rather than splitting
long protocol names into tiny columns.
This preparation instruction change requires explicit fresh prepare/compose/record
for affected Repository/Work articles. Goal-only names and independent summaries
retain their separate contracts. No retained format or decoder changes.

A live diagram return restores the selected-detail state visible at activation
(which may be none), outer figure scrolling, canvas pan/zoom, page position and
actual SVG/text trigger focus. The overview remains available during selection.
Return checks compare the canvas and activating element's screen positions as
well as stored scroll values and focus identity. A text origin below selected
detail can change document offset when that detail closes; restore the actual
activating link's screen position rather than assuming its offset is constant.

Sequence presentation repeats the sealed source → target names beside every
message, with admitted IDs when names repeat. The association and complete message
wording reserve separate measured text bands before the arrow/self-call; long
guards have their own opaque group header and visible `opt` condition scope.
Lifelines remain behind these bands. These are responsive presentations of
existing v8 endpoints, order and conditions, not new timeline or containment fields.
Message-local types remain visible after group headers scroll away.

Renderer identity 9 retains those endpoint bands and adds the exact strict/par
qualification beside each message, including only that group's opt condition.
State nodes and transitions repeat their sealed state owner beside their wording;
flow outcomes already retain their local guards. These static reminders support
middle/lower reading and native deep links without a trip to the figure heading.
They are presentation aliases, with no new anchors, canonical entities, messages,
grouping, retained format or producer fields. Accessible element captions carry
the same scope. The original selectable guard and owner keep their own exact
claim/Source/return identities. No previous figure/group supplies context.

This alternative uses measured local text space instead of pinning a potentially
long participant/guard header over the reading area. It adds vertical length where
necessary; shorter height is not its acceptance criterion. It works identically
without JavaScript and introduces no scroll/focus handler or sticky overlap.
Connected overview, currentness/withholding, complete text, critical code and
existing history/expansion/return behavior keep their existing boundaries.

Graph fragment origins bound the readable annotation, not the entire routed
path. Long backward routes otherwise send native narrow-screen navigation above
the wording. A pointer route remains a presentation alias to that exact origin
and claim through the existing per-activation return mechanism; it adds no
semantic identity or keyboard stop. The labelled annotation remains the accessible
keyboard link. Both route and wording share publication invalidation. Static
anchors reach the actual local wording without scripting or hiding the map.

Renderer identity 8 additionally places outgoing graph annotations beneath their
own source columns when their complete labels fit those columns. Full-width and
narrow annotations retain full reading width. Columns express geometric proximity,
never execution, concurrency, state ownership or a new authored group. Every
route keeps its exact admitted endpoints, complete predicate, condition and own
selection/return identity, including repeated names, reverse and parallel routes.
The common type key and source proximity use existing admitted meaning only;
retained v8, producer admission, fingerprints, CLI/MCP and document metadata do not
change. Re-rendering an unchanged publication is not fresh content authorship.

Work authoring begins with its actual question, performed investigation/change,
reported result and current state. Its investigation precedes supporting
architecture; evaluation instructions and field-history explanations belong in
provenance. Canonical-only progress still uses its exact evidence keys. Technical
diagram labels/captions retain covering Source claims; no progress-only Source is
invented to fill a figure. A Work need not duplicate the repository figure set.

### Independently readable retained publications — accepted 2026-10-27

This accepted policy replaces earlier blanket stale/expiry withholding in the
reading sections above. Normal prepare/compose/record still admits the whole
realization, every claim/diagram and dependency against permitted current evidence.
Historical reading never admits a new claim, fetches current replacement bytes,
changes canonical facts, regenerates content or renews a body lifetime.

Three typed read decisions are shared by Operations, Projection, CLI/MCP, Viewer
and new exports. `applicability.publication` describes readability of the selected
intact publication; `repository_comparison`, `comparison_scope` (included inventory),
explained snapshots and actual check time describe current comparison; each
`source_ranges` entry addresses the original `unit_index`/`citation_index` and
reports availability and a typed cause. The exact binding remains in that unit
(or its compact publication binding table), avoiding another full wire copy.
Changed inventory establishes changed bytes with unknown semantic impact; absent
repositories/metadata or failed comparison establish unknown correspondence.
Neither outcome hides permitted prose/diagrams or substitutes a live file.
`ExplanationState::Current` denotes the selected permitted publication, not proof
of current repository behavior. Canonical correction, forgetting or changed
admission basis still cannot present obsolete text as current canonical authority.

The retained repository evidence envelope reconstructs its admission metadata
without requiring the original repository or Source bodies. Exact-current format,
Project/subject/language, preparation/realization grounding, hashes, diagram seals,
managed identity and latest-record selection remain checked. Unsupported, erased,
foreign or malformed records receive no invented historical conversion or recovery.
Source body corruption is range-local; publication corruption blocks all meaning.
Explicit copy deletion/withdrawal propagates to the publication and all alternatives.

Only available exact ranges enter `source_excerpts`. A missing body is an
`unavailable` Source-window scope, distinct from an initial/offline budget omission.
Live errors report whether publication readability survived the range failure;
the browser removes cached affected Source bytes while preserving permitted meaning.
Authority failure clears every dependent region, including hidden alternatives.
Every pagination/citation request rechecks current permission and exact identity;
equal-text replacement never rebinds the original selection.

Render-to-file publication rechecks a request-local Source-availability fingerprint
alongside canonical and publication equality under the existing mutation lock.
A projection rendered before expiry/deletion cannot export cached bodies after the
transition; render afresh for a permitted article with unavailable-range notices.
This fingerprint is excluded from durable/generated metadata and publication page
identity. Static output states its recorded comparison/export basis and cannot
revoke distributed bytes or certify continuing/remote correspondence.

| Requirement | Owner / implementation | Direct public-consumer controls |
| --- | --- | --- |
| Retain the same admitted meaning through body cleanup/restart | Privacy lifetime / Operations retained selection | Viewer `citation_reading::admitted_diagram_and_public_ranges_survive_expiry_cleanup_and_restart`; `retained_originals` on frozen permitted publications |
| Changed cited/uncited repository or absent comparison | Repository Intelligence comparison / typed applicability | Operations `repository_explanation::confirmed_repository_changes_are_distinct_from_unavailable_comparison` |
| Exact independent ranges and denied new authoring | Source scoped readers / shared resolver | `citation_reading`, `work_publication`, ordinary CLI/MCP readers |
| Deletion/forgetting, wrong identity, corruption, replacement and cached export | Privacy / Operations / Host / Viewer | `repository_explanation`, `work_publication`, `work_explanation`, exact citation tests |

These are technical acceptance controls, independent of R3 layout fidelity,
semantic entailment and user/assistive acceptance. No visual redesign is included.

Unavailable-state copy preserves the scope of expiry: an independent publication
deadline refuses the article; an expired Source range preserves the separately
permitted article and refuses only that body. CLI/MCP and live/native/export
notices must not promise retained reading for an expired publication. Live
comparison updates replace their date as well as their status: missing or unsafe
times clear the previous value, and an initially absent comparison time keeps an
explicit unavailable slot for later reads. UTC formatting never guesses seconds
from a microsecond field or substitutes the browser clock.

### Shared project navigation and heading projection

The sidebar footer offers explicit English/Korean selection for live reading.
Selection retains Project, destination, exact Work and list query, discarding the
old language-bound catalogue basis before the new read. UI and requested article
language switch together; neither read creates prose or extends retention.
Single-language native exports display their actual retained language instead of
offering links to unavailable translations. Overview actions share a subtle hover
and focus response that respects reduced-motion preference. Catalogue status rows
use the same gap between Work, explanation and repository indicators.

The Reader's adopted sidebar replaces the former top destination links. Local
Operations supplies a bounded identity-only Project choice list from the canonical
store. Explicit live Project selection carries its exact identity through every
page and citation URL; foreign subjects/publications still fail exact binding.
Guarded confirmation remains restricted to the listener's configured Project.
Work state totals are computed from the complete canonical Work index, before
materialization/paging; a state shortcut filters that index before page selection.
An exact Work document retains those Project-wide totals while restricting its
history and prose to that Work. Scope exclusions are not payload omissions; read-cost
metadata separately counts the complete reference index and selected materialization.
Card-only catalogue requests do not report unrequested history as omitted content.
This is a scoped list entry, not catalogue search/scale redesign. Existing list
page size/order remain unchanged. No publication or Source is prepared on selection.

Native top contents project actual visible document headings, including supported
long/nested titles, into publication-scoped heading targets. Figures retain their
own selection/Source identity and do not become global navigation. Overview,
catalogue and missing-identity pages have no invented document contents. This
presentation and ephemeral list metadata change requires no retained-format,
canonical schema, admission, fingerprint or generated-metadata revision.

Work and Repository articles expose explanation, related Decisions when present,
verification/limits and originals as peer level-two groups. Authored explanation
sections are level three; verification and limit category headings are level three
and their authored subheadings level four. The related Decision disclosure remains
level three with its own subordinate article headings. Typography follows those
levels, including the same larger peer heading size and spacing. This presentation
never rewrites admitted heading wording or reclassifies a prose unit by keywords.

Single-file native exports resolve current destination from the actual fragment
target's page ancestry, including every nested Source origin/shared payload and
return. The header and accessible current-page text project that same owner;
neither is frozen to the export request. Empty/unknown targets keep the actual
Overview and its unavailable-link notice. Export-basis targets identify supporting
metadata without claiming Repository or Work. This uses the existing native
`:target`/`:has()` rendering boundary, unique scoped IDs and closed links; bytes,
packaging, admission and publication identity are unchanged. Browsers without
`:has()` keep the existing all-document fallback, labelled as exported pages.

### Grounded reader presentation and original body deadlines

Diagram evidence links carry a native, publication-scoped origin fragment. Its
metadata binds one admitted element/claim to its exact unit/citation and primary
return, including alternate covering ranges and shared-body aliases. Only metadata
is repeated; original code stays deduplicated. Scripted reads validate that binding
before resolving the existing exact citation endpoint. Native live/export reads use
the same primary return directly. Deletion removes these aliases with their owning
publication. These are ephemeral rendering identities, not new authored meaning.

Current local SVG presentation is `volicord-static-svg/12`. Homogeneous node/edge
type keys use the same quiet 12px type hierarchy as attached types, while node
names stay 16px and complete relation wording stays 13px. These keys retain their
exact admitted types and do not replace predicates, names or directions. The adopted Reader
replaces the earlier boxed endpoint-repeat annotations with connected, unboxed
complete edge wording and attached quiet types. Each routed edge is checked against
its actual admitted endpoint boxes; complete endpoint/type/guard identity remains
in accessible captions, selected detail and the unchanged faithful text alternative.
Repeated names carry admitted IDs. The bounded in-tree routing primitive now computes
wide/intermediate/narrow geometry from actual available figure width, including a
reduced article beside evidence. No external renderer, font service, subprocess,
markup interpreter, new semantic field or retained-format conversion is introduced.
Actual long/mixed labels and cyclic/bidirectional shapes still require glyph/path and
public-consumer controls; the reference's hand-placed SVGs are never production data.

Operations supplies `source_ranges[].expires_at_unix_micros` only from an available
original scoped body read. It is ephemeral Source metadata, not an authored field or
publication deadline. Availability fingerprints include it; retained v8 envelopes,
semantic/preparation seals and generated metadata 11 remain unchanged. Viewer uses
it to remove every cached original body at expiry without erasing retained prose/maps.
Every live 4,096-byte page is still bound and revalidated before accumulating at most
the existing 16,384-byte exact range. Unavailable/denied responses remove affected
buffers/DOM; authority failure removes all publication meaning, including alternatives.
New exports still recheck availability under the mutation lock and omit expired bytes.

| Requirement | Maintained responsibility | Direct controls |
| --- | --- | --- |
| Normal document/figure/claim/complete code/visible return | shared Reader, SVG 12, exact citation endpoint | `grounded_diagrams_browser.cjs` document-reader mode and `citation_reading` |
| Complete concept/component/flow/sequence/state semantics and hostile/varied inputs | admitted v8 diagrams / local renderer | Viewer diagram unit tests, `citation_reading`, glyph/path geometry controls |
| Same publication after idle expiry/change, valid other ranges and no hidden old body | typed availability / original deadline / exact Source authority | `retained_reading_browser.cjs`, `citation_reading`, ordinary CLI/MCP and native exports |
| Existing and new normal publications through cleanup/restart | Privacy lifetime and retained selection | `retained_originals` frozen original/source-coupled and independent-lifetime manifests |

These technical observations do not substitute for independent semantic reading,
reference fidelity comparison, native assistive testing or actual human acceptance.

#### Authored label hierarchy

An existing printable U+2028 line separator in a grounded node/participant label
is an explicit authored break: its first portion is the primary name (16px), and
subsequent portions are supporting wording (12px). Authors can use that supporting
row for an exact identifier when independently grounded. The renderer never splits
camel case, translates identifiers, interprets parentheses, or invents a second
name. Ordinary wrapping retains the primary size. Both portions remain the same
exact UTF-8 span, covering claim, semantic seal and Source lifetime; the complete
label survives accessible captions, selected detail and CLI/text alternatives.
Labels without this authored break retain their complete existing wording.

Specific relationship predicates belong to normal authorship. Mixed relation
types remain attached and quiet, including when wrapping; shared uniform keys,
guards, endpoints and state/sequence scope retain their existing meaning. Article
section ordinals derive only from actual authored section headings. An explanatory
paragraph immediately after a heading uses the same body typography as other
article paragraphs and keeps its precise Source action. Position does not declare
a summary role. No helper prose is generated by the renderer.

### Project Work catalogue queries

`LocalOperations::query_work_catalogue` and the Viewer catalogue projection share
one request-local canonical/Privacy basis under the existing inspection lock.
Goal identity admits a Work; the latest same-Work `(recorded_at, identity)`
Checkpoint supplies its exact state. No Checkpoint means Open. Project/sidebar
totals count all such authorized Goals, independently of the active query.

Search is a trimmed, Unicode-lowercased literal substring of the independently
permitted name or summary in the exact requested content language, after current
admission/retention/forgetting/integrity checks. It does not search Goal prose,
article text, Source bodies, prototype tags or a hidden index. A missing name
remains a neutral label plus its exact identity. No rendering fallback supplies
searchable generated wording. A denied card publication cannot contribute text
to search, ordering or the visible-basis token; its independently valid sibling
and canonical Work identity remain usable.

Ordering is recent update descending (default), oldest update ascending or
Unicode-lowercased admitted name ascending, with canonical Work identity ascending
as the final tie. Absent dates/names sort last. Update is the latest Checkpoint
instant, or the original Goal creation event when there is no Checkpoint; absent
original history stays unknown. Creation and latest Work record remain distinct
in detail. Eight-item zero-based pages expose matched count and displayed range.
The 128-byte term, bounded page integer and fixed state/order choices reject
malformed input. Links carry a visible-basis fingerprint bound to Project, content
language and query. Changed basis or out-of-range pages explicitly restart at
page zero. This is refresh detection, not a retained snapshot or stable archive.
Direct links without a basis select the current dataset.

Privacy's catalogue read returns dependency metadata and name/summary envelopes;
article and Source payloads are removed in SQLite before application decoding.
All card scopes are validated before filtering, then only the page and one
actual InProgress item are retained. Work classification and card admission share
the request's Work history index. Source, conflict, and withdrawal lookups reuse
indexes over the same Canonical and Privacy read. Each card reconstructs its own
publication basis with its original cutoff for scoped check reports. SQLite still
scans stored JSON rows.
After filtering and paging, the visible page and independent current-Work card
(at most nine distinct Works) validate only their selected recorded article through
the existing permitted-publication path. This may fetch those bounded article
payloads; it produces no articles and reads no retained Source bodies. Current-code
analysis-basis sets share a request-local inventory comparison, using the same
comparison authority and state icons as detail. Missing, denied or invalid articles
supply no successful comparison. Status costs separately count selected article
reads, encoded publication bytes and distinct repository-basis comparisons. They
are independent of search, counts, order and the query continuation fingerprint.
Article metadata says “explanation recorded”; it does not imply review, completion
or acceptance. Exact Source-body availability remains a separate detail read.

Overview uses the same recent ordering, at most five recent rows, the latest
actual InProgress Work when available, and an explicitly recent fallback otherwise.
It preserves missing Purpose and empty Work, and offers repository reading without
inventing repository prose or current activity. Static exports remain the bounded
script-free publication path, with their existing inclusion/omission notices; they
do not claim a live searchable complete dataset.

The final local export check under the publication lock shares one Canonical
and Privacy read across explanation and command verification proofs.
Repeated provenance is checked once when all
fields agree, including the ephemeral fingerprint of cited Source availability.
Distinct evidence bindings still undergo the exact publication and Source checks
before any bytes are published.

| Contract | Owner / consumer | Direct control |
| --- | --- | --- |
| Authorized dataset search, exact language, states, stable eight-item paging | Projection catalogue / Operations / live HTTP | Viewer `catalogue` actual recording/query/HTTP tests |
| No article or Source payload in catalogue storage view | Privacy selective read / Operations query | `single_summaryless_work_missing_dates_and_article_storage_stay_separate`; catalogue cost counters |
| Query refresh, deletion and foreign Project isolation | Operations authority / native GET controls | `replacement_deletion_foreign_scope_and_equal_names_reset_continuation_safely` |

### Work detail origin and recorded timeline

Work state, explanation availability and recorded verification outcomes remain
independent. A currently permitted explanation may explain an unsuccessful or
incompletely verified Work. The Work metadata therefore carries a separate amber
warning icon, report count and verification-section link when failed reports lack
the maintained comparable-passing-retest or historical-after-change qualification.
A comparable retest clears the warning only when its recorded verification report
is Passed. A Partial report can retain an observed passing assertion and the
original warning stays visible.
It does not turn the explanation's validity icon into a test verdict. Counts remain
Checkpoint reports, never tests; unrelated later passes do not clear the warning.
The read projection indexes report identities and groups reports by Command Source
within the request. Retest comparison keeps the original Checkpoint revision and
report position, and execution links follow the original report order.
The request also reuses Source and record-revision lookups across the Work
readings it materializes, including quotations, timeline and evidence status.
Work observations and verification reports reference suffixes of one ordered
change sequence per Work. Reading and serialization still expose the full ordered
later Checkpoint IDs on each detail that includes that evidence.

Work links from the live catalogue carry `from=list` and the same typed query,
state, order, page and visible basis, alongside exact Project/Work/UI/content
language identities. The origin never supplies a URL, authority or a different
Project. Direct entry without that origin returns to the Project list. Missing/
foreign/deleted detail has no substitute document or contents and offers the
same typed list return; a changed dataset is revalidated with explicit refresh.

Full-document GET navigation isolates competing detail responses. Existing
publication/range identity and cancellation continue to govern evidence reads.
Native return links work without script. Scripted list return uses only bounded
UI coordinates (route, row identity, viewport top and scroll offset) in history
and tab session storage. It restores the actual row and focus after font/layout
settling, through explicit return, reload and native back/forward. Coordinates
are checked against the exact effective query basis; changed/deleted results
never restore a foreign row. Modified links retain native behavior. A restored
browser page revalidates instead of displaying cached summary content.

Actual Work detail exposes a newest-first recorded Checkpoint timeline, even
when its separately admitted article is absent. Every event binds the original
Checkpoint identity/revision/instant, exact state, recorded report when present,
verification, review and acceptance separately. Blank reports remain blank and
no events are generated from counts. Historical checks are reports, not newly
executed tests; passing reports never imply completion or acceptance. The existing
creation/latest-work-record distinction remains in the header. Its real heading
participates in the same document contents as ordinary article headings. Static
exports use the same canonical timeline and their existing bounded public reads.

The timeline's ordinary rows use only recorded state/time, report-state counts,
review and acceptance. Counts describe reports, never tests or coverage. A directly
recorded paused-to-in-progress transition may be labelled resumed; no prose is
truncated or inferred as a semantic summary. Complete progress and verification
quotations have individual native disclosures and exact event/record return links.
Failure labels and their exact inspection routes remain outside those disclosures.
Blank progress, absent verification and explicit NotRun remain distinct. Original
state observations and full verification models stay deliberately inspectable.

### Grounded display wording independent of narrative — current contract

This section supersedes prose-substring and U+2028 role conventions above, under
the accepted complete explanation-format replacement of 2026-10-29. DiagramLabel
contains authored `text` plus the exact supporting explanatory claim's
`unit/start_byte/end_byte`. The supporting claim must be a nonempty UTF-8 span
covered by a permitted Source citation. It can explain the mechanism without
repeating its concise display wording. Source-first semantic assessment must check
that the role is actually supported: a covering citation or matching hash is not
an entailment test. No renderer invents a translation, short name or identifier.

Node `label` is the primary reader name and `identifier` is an optional, separately
bound exact identifier. Equal primary names require distinct grounded identifiers.
Relation/message `label.text` is the concise action; existing conditions, kinds,
endpoints, state owner and ordered/parallel groups retain their explicit meanings.
Fuller claims remain ordinary explanatory units. There is no semantic sidecar or
repository-specific label dictionary, and U+2028/U+2029 is refused in display fields.

`labels()` exhausts every display role including identifiers. `generated_texts()`
exhausts narrative and role wording; `generated_units()`/`citations()` retain the
ordinary claim/evidence traversal. Each role binding is checked in admission and
retained decode, sealed with the complete claim and citations, and included in
whole-publication byte limits. Every dependency remains subject to the existing
new-admission, deletion, forgetting and retained-reading boundaries. Source expiry
keeps a permitted v9 diagram readable while denying its unavailable original body.

Public JSON and complete MCP pages carry all role fields. Text alternatives and
accessible/selected details carry full names and identifiers. Each identifier has
its own claim/evidence/return origin. Scene endpoints use primary names, adding
exact identifiers when names repeat. Live and script-free output use the same
admitted roles; layout, ports, wrapping and selection remain Derived state.
Limits remain 32 explanatory units, four figures, 12 nodes, 20 relations/messages,
12 sequence groups, 96 printable characters per display field and the existing
56,320/164,864 response/retained bytes. Independent role text does not add evidence
authority, an extra retention store or a second decoder.

The read-side `DiagramElement` inventory binds every selectable role to its
original `DiagramLabel`. Exhaustive `labels()` traversal and Viewer origins use
this same typed inventory. Qualified captions carry full endpoint identities and
relation conditions/state ownership or message-local ordinal/order/guard. They
derive only fixed UI vocabulary and existing admitted meaning. Diagram text,
complete JSON, geometry and source authorization retain their existing owners.
There is no new serialized field, publication identity or authored wording.

### Bounded preparation guidance without publication rebinding

The complete ordinary preparation, including every evidence field and final
fingerprint, still uses the 131,072-byte JSON bound. A format-9 integration run
exposed a previously representable metadata-heavy Work shape refused after display
role guidance grew: 131,405 bytes with the unchanged full evidence/workload.
When the complete ordinary plan exceeds that bound, the current producer uses
concise equivalent diagram/effect guidance before checking the same final wire
bound and hashing the actual plan. Conditions, state/effects/non-effects, per-role
Source/claim review, independent labels, identifiers, guards, geometry distinction,
source-first/presentation-first separation and admission limits remain required.
Evidence, claims, response capacity and retained limits are never pruned or raised.

Already-admissible ordinary preparations retain their exact instruction bytes and
fingerprints. Concise guidance is selected deterministically only for a basis that
could not previously produce a publication. Existing permitted format-9 publications
therefore keep their IDs, preparation seals and retained-reading validation. This
is one current producer/decoder with a bounded guidance policy, not a compatibility
decoder, rewritten original or new format. Both guidance policies are checked at
actual final JSON sizes of 131,071/131,072 and refusal at 131,073 bytes.

### Connected sequence reading and scoped timeline origins

Renderer 18 uses two message columns at wide article width, in explicit admitted
group order (left to right, then the next row), and one column at narrower widths.
Parallel groups retain their explicit no-relative-order meaning. Local actor names,
larger self-effect routes and message ordinals identify each action without a
participant key lookup. Fixed ordering vocabulary does not supply a phase title:
v9 has no authored group-title role and the renderer invents none. Graph predicates
stay on their own routes with stronger label/direction contrast. Native origins,
the complete timeline and every admitted role are unchanged. Evidence actions say
what to read; shared code storage remains an internal implementation detail.

Selected evidence uses the exact admitted display-role wording as its heading.
The complete qualified actor/direction/order/guard caption stays immediately below
as supporting context in both live and native output. The full original claim,
all ranges and exact code remain reachable. This is selection of existing authored
wording, never truncation or a new read-time paraphrase. Publication denial clears
both layers; enhancement teardown clears its transient context before native return.

Renderer 17 presents the existing admitted sequence groups as a vertical connected
scene with local named message endpoints. Its rail denotes admitted group order,
not a new actor or causal message. Parallel operands retain their no-relative-order
scope; self-calls, returns, active conditions and message kinds remain visible.
Full participant/identifier roles stay selectable. A native disclosure provides
the complete participant/lifeline timeline, where deliberate horizontal reading
is permitted. Neither representation drops, merges or summarizes semantic elements.

The authored caption precedes temporal reading. It must state the core mechanism
and material limits when needed; layout cannot author those claims. Its evidence
disclosure exposes all caption citations and links to the underlying original
claims rather than choosing a first citation as aggregate proof. A caption edit
uses normal prepare/compose/record and a new publication. Unchanged maps and
articles render directly without republication.

The scene retains its original element origins; the timeline uses a renderer-owned
`:timeline` namespace. Each view has distinct element/claim/native Source-return
targets bound to the same admitted roles and original unit/citation indices.
Original code payloads remain shared. Live deep evidence links reveal the exact
mapped native disclosure before focus return. Resizing, expansion, zoom and cleanup
are owned by the existing Reader lifetime/figure controllers. Publication denial
removes both views and their aliases together under the existing authority boundary.

Graph predicates sit beside a reserved segment of their actual directed route,
with the full typed relationship still selectable. There is no separate dotted
annotation to follow. Primary action emphasis is distinct from supporting type
and identifier text; mixed types, guards, state ownership and directions remain.
All geometry is computed from admitted topology/wording. There is no repository
label table, stored summary, external layout engine or additional format field.

State-transition authorship must inspect the actual callers as well as the
transition helper. A delivered-only acknowledgement does not rule out a separate
native-launch success path; conversely a permissive helper branch alone does not
establish that every caller can take it. Preserve each reachable edge and its
material caller condition in the admitted visual role. In the pinned Music Deck
case, queued success is possible after an unpaired `open` native launch resolves
with the same session generation. Its condition must remain visible on that edge,
with the original launch/finish ranges accessible; success does not establish
confirmed playback. Correcting this authored mapping requires normal composition
and a new publication, not renderer inference, deletion of the edge or rebinding
the previous publication's fingerprints.

### Local spatial comparison and pending selection

The user's 2026-11-13 selection refines initial spatial entry to readable fit:
available-width fit clamped to 75–100%, with horizontal movement when needed.
Explicit Fit width remains unrestricted by that reading floor. The camera keeps
the chosen mode through resize and exact scale/location through evidence return.
Percentage input uses the existing 3–200% camera range; empty/non-finite input
restores the displayed actual value and bounded values update the local scene.
Native script-free exports offer the same initial readable fit and explicit width,
75% and 100% choices. This changes no geometry or retained publication bytes.

The current shared E1/CE1 presentation is confirmed as reference by the user's
2026-11-04 statement, “현재 상태를 우선 확정하겠습니다.” The
[decision owner](open-decisions.md#spatial-reading-comparison-and-selection-boundary--2026-10-30)
identifies package 43, exact hashes, source commit and scope. The remaining selection
boundary concerns geometry/navigation alternatives and subsequent Product integration;
it does not leave the reviewed common presentation unconfirmed. Preserve the
delivered artifacts and use this reference for later scoped refinements.

The three geometry/navigation alternatives consume identical frozen publication
meaning. The spacious scroll and camera cases must share exact SVG geometry bytes;
camera state is ephemeral UI state. Element/claim/range selection retains Project,
subject, language, publication, view and origin, with complete conditions and code.
Return restores scale, location and focus; resizing preserves the semantic anchor
within valid bounds. Keyboard and non-drag pointer controls complement dragging,
ordinary scrolling, text selection and native links. Fit orientation never counts
as readable-scale evidence. Script-free consumption retains readable local geometry
and complete authorized alternatives, without claiming live lifecycle enforcement.

Independent Work summaries are grounded in original canonical facts, not the
article. Editorial comparison keeps diagram geometry fixed and orders question/
result, mechanism, material limits, verification and supporting provenance as the
case needs. Capture details may move; Goal, history, report units, state, source
roles and material limits cannot be changed or hidden. Draft text is identified
as unadmitted and cannot inherit an original claim/publication binding. Original
support remains separately inspectable. New Product wording still requires normal
preparation/composition/admission after selection; this local comparison grants
no schema, retention, authority, republication or rollout exception.

The 2026-11-03 scoped comparison refinement groups Work reading into (1) title/lead,
basic facts, technical explanation and recorded next step; (2) verification report
and explanation limits; (3) original instructions, full evidence and verification
originals. The third group nests editorial/summary support, the evidence index,
record history and included-code scope. Report facts remain readable separately
from command/capture/identifier originals. Actual call connections may explain the
mechanism; Goal/capture provenance is inspection, not another explanatory chapter.
Original units, report identities and bytes remain intact, with conclusion-changing
conditions beside their technical claims. This is a local draft arrangement, not
a requirement to generate empty sections or a Product-default rollout.

Its single paragraph evidence action exposes the complete original citation set
in the same pane; choosing a range retains its exact claim and return. Initial
whole-scene orientation and an explicit 75% reading control are compared separately
from the unchanged SVG geometry. Fit text is not counted as readable evidence.
Native radio/disclosure/fragment controls retain script-free reading. These viewport
and entry-control refinements make the latest E0/E1 review broader than order alone;
they do not represent a complete rewrite of the detailed article.

The subsequent presentation refinement removes the intermediate citation-list
destination: the paragraph action selects an original range directly and the pane's
dropdown enumerates its whole original family. Switching retains the exact native
claim/Source/return origin; it cannot promote the selected first range into aggregate
proof. Script-free readers keep complete native links. Full code and raw original
record data require deliberate expansion, with one physical code payload per range.
The Work's three reading groups retain their distinct responsibilities.

The isolated reader uses one compact TOC trigger/list, diagram controls inside the
drawing frame, common 56px panel headers and independent category/detail disclosures.
At the established breakpoints evidence remains nonmodal at >=1200px, a sheet at
761–1199px and full screen at <=760px; expanded figures share its chrome and mobile
full-screen treatment. One local modal owner coordinates inert state, Tab, Escape,
close and exact expanded-figure return. This frozen-export behavior is not live
Privacy/lifetime enforcement or evidence of assistive/human acceptance.

The next scoped detail refinement reuses the sidebar's typed state marker/colors
in catalogue and detail, retaining labels and original event times. All three
authored explanation sections share one parent/spacing rule. Verification report
and explanation limits are peer sections with identical h2 presentation; named
report items are separate initially closed native boxes. Their original facts,
execution identities, exact range actions and raw-report destinations survive.

The latest 2026-11-04 refinement separates report reading from original inspection:
authored verification paragraphs and their material limits remain under one report
heading, followed by a quiet native link to the detailed originals. The sole grouped
command/check disclosures live in verification originals beside the complete original
JSON. Repeated generic report prose and the obsolete subsection-heading archive are
removed from the edited composition, rather than preserved as another reading layer.
Two superseded presentation headings retain fragment aliases, not visible duplicate
titles; substantive units, every record payload and all exact bindings remain intact.
Status and event times keep their small gap.

Record history is a peer of original instructions, full evidence and verification
originals. It owns chronological events and independently folded state-observation
data. Full evidence has explicit editorial support, summary support, evidence index,
included-code scope, recorded repository comparison, publication provenance and
record-state/support-limit categories. It no longer mixes state observations with
publication data or repeats body paragraphs in an editorial list. Repeated report
quotes in the record-facts overview defer to the sole detailed originals; chronological
events retain their own historical reports. Category disclosures share one design,
index/command entries share a subordinate card design, and raw data remains folded
until explicitly opened. These are isolated comparison refinements, not Product
adoption, new authorship authority or a change to canonical facts.
Retained-intro fragment aliases live inside their disclosure, so an original index
link reveals the actual passage in both native and scripted reading.

The subsequent local diagram refinement starts E1/CE1 at available-width fit rather
than fitting both axes. Long content remains vertically scrollable; native diagrams
use their existing width-dependent geometry, while the camera case retains its fixed
world. This entry scale does not establish readable text in every viewport; explicit
75%/100% or camera zoom/expanded reading remains available. Primary SVG bytes and
all authored role/claim/range bindings remain unchanged.

Verification-original, body, diagram-caption and selected-diagram evidence actions
share the same quiet visual treatment. Caption evidence opens its exact complete
range family directly. Selected claims show the original assertion/conditions,
a single complete-family action and a restrained return link. Only the selected
Source context exposes a range chooser; an enclosing shared body Source cannot add
another visible chooser. Complete code stays in the same pane, with initial expansion
following the latest scoped feedback below.

Visible operation-help, duplicate participant timeline, relationship-link list and
textual diagram dump are removed from these local candidates at user request. The
primary labeled SVG and original selected-claim content remain available natively;
Source aliases that used to return to the duplicate timeline now return to the same
primary semantic role. Hover and keyboard focus emphasize labels, nodes, messages,
identifiers and conditions without painting strokes over text glyphs. These changes
remain scoped to the comparison and grant no Product-default or authority change.

The latest evidence-window refinement moves recorded Checkpoint-limit originals and
Source-observation notes from explanation limits into verification originals. The
authored limitation remains readable; its quiet link targets the actual quoted body
inside the closed record, so native and scripted navigation reveal it directly.

E1/CE1 initially expand the existing complete cited range. Switching a scripted
selection opens the newly bound range; explicit folding remains possible and survives
window resizing. Script-free exports start with the same authorized code expanded.
No additional bytes, fetches or Source authority are introduced. Work-style disclosure
cards group observation metadata after the cited code, in both DOM and rendered reading
order. Exact Source-context bindings select the original supporting record without
duplicating or moving the shared code payload. Code keeps the dark code palette.
Repeated original
sentences are suppressed when the selected explanation already shows the same text.
For a different diagram label, the explicitly bound Source-point relationship retains
the original body as a separately named connected passage; matching a file is never
used to infer that relationship. Missing-code observation notes stay visible.

At widths above 760px, a bounded draggable separator and keyboard controls resize
the evidence window; a reset action restores its default width. Desktop article space
adjusts with the panel. Tablet sheets retain modal ownership, and small screens retain
full-screen evidence. Width is transient UI state in the current page, with no storage,
canonical write or effect on exact claim/Source identity, code bytes or return.

### Selected CE1 Product boundary — 2026-11-05

The current user clarification selects package-43 CE1 as recorded in
[the decision owner](open-decisions.md#ce1-selection-clarification--2026-11-05).
Work preparation now concisely directs independent authorship of technical explanation,
next step, Verification and Limits, with identities/capture/chronology in supporting
records. The existing v9 units and separately admitted summary suffice; no new group,
stage, citation-role field, format sidecar or historical conversion is introduced.
Preparation byte checks still measure the complete final JSON and never truncate
facts to fit instructions. Previously admitted intact publications retain their
original preparation provenance under the accepted retained-reading policy.

Viewer computes sequence world geometry independently of available viewport width.
Its camera consumes that geometry, not Source or canonical authority. Selected claims
keep their complete qualification; all covering Source ranges retain exact identities.
Native exports use the same full-size local drawing and ordinary evidence/return links.
Duplicate primary/timeline scenes and their duplicate text/menu views are replaced by
one fully labelled temporal scene; structured CLI/MCP diagram meaning stays complete.
Pure camera/layout changes require no new semantic publication. Actual editorial
changes still use ordinary prepare/compose/record and separate summary authority.


Renderer 20 extends the same local world/viewport boundary to complex graphs. The
bounded directed-layer layout derives node sizes, route corridors and cycle channels
from admitted roles; small inline geometry remains responsive. Actual endpoint support
and one state-owner/type key are Derived presentation of the existing exact roles.
State-owner/condition/identifier origins and qualified captions remain selectable.
A failed layout retains inert complete textual meaning rather than a missing alternative.
No new stage, group, caption role or semantic-format extension is required. Pure layout
and native/live enhancement preserve publication identity; normal new articles use
explicit allowed evidence and current prepare/compose/record as before.

The 2026-11-06 fidelity correction implements the selected Work component hierarchy
in the shared production renderer. Renderer 21 gives complex sequences compact,
content-sized participant cards, spacious lanes, left-aligned actions beside their
directed arrows, pale bounded order groups and subordinate endpoint/type support.
Every group order, guard, participant identifier, exact role/claim and Source family
survives. Coordinates derive from topology and complete labels; no case identity
selects a hand-positioned scene. Small inline scenes retain their responsive policy.

Evidence contexts, exact shared code payloads and per-context observation disclosures
are siblings in one pane, in code-before-metadata DOM order. Selection validates
publication, exact Source/range and original claim association before exposing a
shared payload or transport control. Live reassembly updates that single payload;
expiry/failure removes all cached bodies for the Source. Publication denial also
removes serialized citation bindings and accessible location names, scoped scene
state and dependent meaning. No transient selector/resize/camera state acquires
publication or Source authority. Native fragment/disclosure/radio controls consume
the same retained scene and code without scripts or another-window code navigation.

Repository explanation now shares the grouped document/contents/supporting-card
presentation with Work detail, while Work-only status, instructions and chronology
remain absent. Supporting editorial quotations retain the article's publication
scope, including denial propagation. Diagram location menus and selection labels
are ephemeral projections of the same admitted SVG roles; they neither add meaning
nor read authority. Live interactive delivery and script-free native output are
distinct consumers and must be identified as such in review materials.

### Local topology-aware graph adapter — 2026-11-07

General graph renderer 22 uses unchanged upstream `elkjs` 0.11.1 bytes embedded in
the native Viewer through `rquickjs` 0.11.0 (declared Rust 1.85 support). The fixed
Layered/polyline configuration, seed 1, conservative role-size text metrics and
stable graph sorting own Derived geometry. Input includes only bounded identities
and measured rectangles, with a nonempty inert placeholder for each label: ELK
ignores empty-string labels. Authored labels, guards and claims are rendered only
from their admitted roles by Rust, never evaluated or interpreted as engine options.

A request has at most the existing 12 nodes/20 relations and bounded labels. The
local engine has a 64 MiB heap, 1 MiB stack, three-second initialization/execution
budgets, 1,024 pending-job bound, 64 KiB input and 256 KiB geometry output bounds.
Output must have exactly the admitted nodes/edges/ports/labels, original direction,
finite bounded coordinates, matching sizes and complete port-bound routes. Invalid,
missing, interrupted or oversized results fail explicitly through the existing
complete inert textual alternative; that alternative is not accepted visual design.
The 256 KiB SVG bound and semantic format 9 are unchanged.

The engine exposes no network, filesystem, process, module loader or browser Worker
host. Its local asynchronous shim only queues trusted callbacks as microtasks.
A thread-local supervisor reuses a local native child owned by the same installed
Viewer executable. Only bounded graph identities and measured rectangles enter its
versioned transient pipe; authored prose, Source bodies, Runtime Home paths and
inherited credentials do not. The child runs the same trusted engine with the same
heap/stack/time/job bounds. Parent pipe I/O and initialization/execution each have
the existing three-second bound; EOF, signal, partial/malformed/oversized response
and timeout reject geometry. The parent kills/reaps a failed child and reports the
primary operation stage separately from observed exit/signal and cleanup outcome.
There is no automatic same-request retry. A subsequent supported layout starts a
fresh child. Process exit reclaims failed VM state without executing native cleanup
inside the reader. No geometry or Source authority is reused. This contains native
faults, without claiming a repair of an unidentified engine memory defect or an OS
security sandbox. Normal engine reuse still consumes and garbage-collects results.
Pending-job failure handling inside the child must respect the pinned binding's
Context and Runtime ownership rules during error propagation and disposal. Job errors, including
null/undefined throws and VM interruption, must reject partial geometry and discard
the failed runtime without corrupting another local read. A proposed ownership
repair requires evidence for those properties; a passing scoped control alone
does not establish complete runtime recovery. The existing engine, geometry policy,
host capability and resource bounds remain the requirements for that repair.
No geometry cache can supply denied meaning. Live, newly published native snapshots
and CLI-invoked exports all call this same server-side renderer. Browser enhancement
continues to own only the camera and existing reading interactions.

Renderer 23 advances only temporal presentation and its Derived identity to
`volicord-temporal/2;metrics/1`. Existing admitted group order/guard roles appear
locally with each message, and parallel operands stay visibly distinct. Node/edge
identity, Source/claim traversal and format 9 do not change. There is no new phase
field, label inferred from narrative, automatic reauthoring or sequence-to-graph
conversion. Both live and native consumers use the same temporal drawing.

### Work findings and their original basis

Ordinary Work preparation asks the author to connect original records to the
reader's issue, symptom, confirmed cause or hypothesis, actual choice/action,
change or no-change, claim-to-check support, outcome and remaining work. This is a
compact investigation aid, not new canonical fields or a required article template.
A missing relationship remains unknown. The issue and supported outcome lead;
mechanism, original identifiers and capture provenance serve that explanation.
Readable verification questions precede exact test names and output. A case, report,
execution, repeat, completion and acceptance retain their own units and authority.
Recorded intent is distinct from code effect or the author's interpretation.

The existing units, exact citations and independent Goal/progress publications
carry this meaning. A new wording uses ordinary prepare/compose/record and a new
publication; no old article, Source, Decision rationale or historical result is
rewritten. A summary uses its permitted original fields even when the article is
unavailable. Guidance/admission alone establishes no transferable content quality;
compare normal production with original records and public consumers separately.

### Authored order across explanation, figures and verification

The section index preserves ordered units and exact citation indices. In the
live and offline Work Viewer all typed Verification and Limits sections are
read directly under the peer checks group, preserving their relative order
and exact anchors. Narrative and next actions remain in the Work explanation.
Other consumers retain their authored grouping. The presentation leaves units,
claims, citations, figures and independent name/summary authority intact. Human CLI
prints each complete text diagram at its admitted caption before subsequent prose
and supporting facts, using the same labels, guards and terminal-safe text.

Ordinary Work preparation asks the active host to explain the reader problem,
actual approach, supported mechanism and consequences in connected prose, with
substantive authored topic headings where useful. A record ledger is not the main
narrative. Investigation and implementation remain distinct. Named checks retain
their execution/report-only basis, coverage, failures and unknown retests in the
Verification/Limits roles. NextStep accompanies the narrative. A caveat that
changes the meaning of a claim belongs in that claim's own prose as well as
any detailed limits section it needs. Author final observed results and their
coverage before separately explaining historical circumstances and grounds.
There is no fixed heading quota, generated empty section, or promotion of
reported facts to verified behavior.
Historical publications keep their original text, plans and lifetimes.

Ordinary diagram preparation selects the explanatory question before its kind:
sequence for lifetime/order, state for transitions, and grounded evidence for both
states before a before/after comparison. Structure or dependency is not temporal
order. Captions state scope/conditions; prose explains consequences, exact evidence
supports them. Complete and bounded guidance preserve these obligations within the
existing preparation ceiling. This changes new preparation hashes only; admitted
format-9 publications retain their original preparation provenance and lifecycle.

### Detailed explanation and concise synopsis

The current retained explanation representation is version 10, superseding the
earlier version-9 encoding statements without changing their display-role meaning.
It shares repeated citation provenance in first-use context/Source tables and
stores exact evidence/claim coordinates and hashes in typed citation tuples.
Every original citation field is restored before validation and reader use; there
is no prose, figure, evidence-range or fingerprint truncation. Complete encoded
JSON still shares the 56,320-byte realization limit; retained/file limits remain
independent and unchanged. Compose creates this representation mechanically;
host-authored ephemeral drafts still use explicit Source selections, not table or
hash arithmetic. Current-only rejection and explicit regeneration belong to the
[versioning owner](versioning-policy.md#complete-citation-provenance-sharing--current-format-10).

Ordinary switch/pause/completion follow-up exposes separate actionable authoring
routes for each subject. Work `produce` covers only its independent Work scopes.
Repository reading is inspected through `repository_understanding` with
`reading_focus=repository_explanation`; needed, authorized repository-wide prose
uses the pinned local CLI `repository explain prepare/compose/record` route and
its exact analysis/Source investigation. Related Decision prose uses
`decision_explanation produce` with actual Work-related canonical identities.
The analysis receipt also routes to that repository-only read, including when
no Work exists. The scoped read returns the selected analysis identity and
state. When the repository comparison is current and the requested explanation
is missing or stale, it supplies exact CLI production arguments for that
Project, analysis and language. The explicit CLI operation revalidates the
snapshot and requires existing local authoring authority.
These routes neither execute automatically nor grant Source/model authority,
create a Work/Question/Decision, impose an authoring quota or block ordinary work.
Missing evidence/authority and failed production remain explicit; current bases
skip without renewal. Existing publications and independent lifetimes are unchanged.

Explicit scoped-check recording creates the domain owner's pause Checkpoint even
when the recorded assertion passes. Its Host receipt exposes that paused state and
the same Work, repository and related-Decision authoring follow-up as an ordinary
pause boundary. Inspect affected publication bases after the last canonical record;
refreshing a summary alone does not refresh its independent article. The follow-up
supplies a read-only analysis inspection route when the receipt has no current
analysis identity. It neither changes check admission or Work lifecycle nor starts
generation, renews Sources, infers completion or creates a new authority requirement.

At a Work reading handoff, the host uses `work_explanation` action `editions`
to discover previously published language identifiers for each exact Work scope.
The local CLI exposes the same read through `work explain editions --work ID --scope SCOPE`.
This paged read uses lifecycle metadata and excludes removed or withheld editions.
An identifier is not a currentness result. After the final canonical update,
inspect each requested and relevant previously published language with exact
scope `status`. Explicitly refresh affected authorized editions and read them
back, or identify the language and scope that remains unavailable. Reassess
whether previously used figures still answer a reader question, grounding
each retained role in the current preparation when applicable. Existing Source
authority, independent freshness, and explicit authoring boundaries apply.

Current Work and Repository authoring guidance distinguishes a concise synopsis
from detailed explanation. Detail follows a concrete reader question or use case
through relevant inputs/state, mechanism, supported reason, consequence and failure
boundary. Grounded examples and contrasts may clarify those connections, explicitly
illustrative rather than reported executions. One sentence per responsibility is
not a completeness rule; neither length quotas nor padding establish useful content.
Missing evidence remains missing. Ordinary authoring and explicit refinement use
the same guidance and retention/admission boundaries; reading never fills gaps.
Authoring guidance shares the bounded preparation envelope with complete facts
and provenance. Its wording must stay concise enough for supported large evidence
shapes; clearer detail guidance cannot raise that envelope or displace evidence.

### Explicit diagram applicability outcome

Normal article production must retain an explicit active-host diagram assessment
with `assess` (CLI `production-assess --production-id ID --input FILE`) before
guarded recording. `authored` requires actual admitted figures; `not_needed` needs
a reader-question rationale for why prose suffices; `insufficient_evidence` names
the missing relational/temporal basis and remains incomplete content. No assessment
is distinct from all three. Composition and all readers remain non-writing.

The bounded assessment is local managed Derived metadata tied to exact production,
Project/subject/language/preparation and canonical dependencies. It adds no prose
claims to the publication or Source authority. Status exposes it separately from
publication readability and `content_complete`. A permitted prose-only publication
may survive insufficient diagram evidence, but cannot count as content completion.
Unchanged-basis production skips without repeatedly reauthoring that prose; recovery
is explicit refinement after investigation/evidence is sufficient. Legacy deliberate
prepare/compose/record remains usable and never acquires an invented assessment.

Assess the actual reader question before choosing concept/component/flowchart/state/
sequence. Inspect relationships, direction, ownership, conditions and static versus
temporal meaning against permitted originals. Every displayed role and caption uses
its existing exact Source-cited claim; accessible linear meaning comes from the
same admitted graph. The renderer invents neither domain meaning nor applicability.

Completed production IDs are consumed across CLI/Operations restart as well as
the live MCP request. They cannot record another edition or retroactively report
failure. Read the admitted publication or explicitly produce refinement; rejected
replay preserves complete managed state and all original attempts.

### Generated architecture-guide Repository content

The Project & Architecture Guide consumes the same language-matched current
Repository explanation as the ordinary reader, independently of selected Work.
Its complete admitted prose, diagram linear meaning and scope/coverage facts
precede Work material; canonical Project Purpose remains separate, including
its explicit absence. Structural records remain inspectable supporting evidence.
Generated Markdown and HTML preserve paragraph boundaries within complete claims.
Markdown rendering preserves literal bytes inside complete, explicitly fenced
examples, including when several authored units are gathered into one document
claim. Ordinary text remains escaped; malformed or unclosed fences remain literal
escaped text and cannot consume following generated sections. List-continuation
indentation is presentation only, with no added Markdown escapes or hard-break
spaces inside the example. Examples remain illustrative authored content, not
Source quotations or observed command execution. This changes neither the original
claim, citations, retained publication nor generated-document metadata format.
No read authors, transmits, captures Sources or renews a publication.

Operations supplies exact canonical Source-status witnesses for the materialized
Repository publications, separately from the bounded display catalogue. Document
claims and metadata use those witnesses with the existing Work/Decision witnesses;
unknown IDs remain rejected and conflicting freshness remains unknown. This
read-only metadata grants no Source-body access. The guide retains the exact
Repository publication provenance in its existing metadata and final read barrier;
other document kinds do not claim to use a Repository publication they omit.
An admitted Repository publication may retain an earlier exact Analysis Snapshot
basis after a newer analysis replaces the displayed topology. Its retained
`repository_basis` analysis evidence witnesses that historical membership for
document grounding and metadata; a subject ID or claim alone does not. The
generator does not reload or select historical topology and does not label the
earlier basis as the current repository analysis. Missing or mismatched witnesses
still reject unknown analysis references.
Stale, withheld, expired or unavailable publications supply only their actual
availability message, with no older-publication fallback. Existing field, claim,
publication and output-byte bounds and durable formats are unchanged.

Related Decisions and permitted exact-Work Learning Deliberations use the
reader's shared native record disclosure controls, one initially closed card per
record. Summaries show title, kind and state. Each card keeps its independent
open state. The single Work outline targets the selected hidden body so live
and script-free native fragment navigation opens that exact Decision or
Learning record. A Learning card exposes only the permitted Candidate
Inspection projection. Its recorded responses retain their Session Candidate
status and its original fragment identity.
Claim/Source navigation and focus retain their exact publication-scoped origins.
Notice inspection actions share the evidence controls' visual rules while keeping
their existing report-navigation behavior.

Failure notices expose one native report-selection disclosure at the lower right.
Opening it reveals the exact unresolved reports by their observed check/name and
reporting time, without global report-list ordinal labels. Unnamed reports remain
explicitly unnamed. Reports outside the existing individual-record display bound
route to complete original verification; the selector does not change failure truth,
coverage, report identity or the retained bound. Non-scripted reading retains the
same deliberate selection and exact fragment targets.

Within each bordered related-Decision disclosure, the recorded question,
choice and response rationale precede the status disclosure and authored
explanation. Its synopsis retains the exact admitted unit and claim anchor in
its own disclosure. Complete original Question, alternatives, selected choice,
separate user/agent reasons, scope and report facts remain in a closed
originals/evidence disclosure. Missing prose remains explicit and canonical
records are still inspectable. Related card outline entries keep their visual
child level under Related Decisions and Learning. The related section shares article
spacing; its card border replaces a redundant adjacent group separator.

When a check name is absent, the deliberate failure-report selector additionally
shows an explicitly labelled quotation of its original reported outcome. The
existing reading-text character bound applies only to that raw quote; any omitted
character count is stated and the exact report target retains the whole original.
The quote is neither a synthesized check name nor an authored semantic summary.
This distinguishes actual same-time unnamed reports without global list ordinals.

When related records exist, Work reading has four peer scopes for Work
explanation, related Decisions and Learning, verification and limits, and
originals/evidence. The one page outline projects those same groups. Checks and
originals have visible Work-level
headings. Missing separate verification/limits prose retains an explicit, truthful
availability message and never implies checks passed or limitations are absent.
Group headings keep consistent vertical rhythm; original records remain deliberate
disclosures. A Decision interpretation explains the actual question/issue as well
as the selected outcome; its canonical Question remains separately inspectable.

Repository, Work and related Decision articles share compact publication metadata:
an icon with an explicit repository-comparison state and calendar-formatted
publication/check times. Repository and Decision publications use an initially
collapsed status box that previews explanation availability and repository
comparison, revealing the full caveats, snapshot identities and times on
opening. Work retains its comparison control within Work and publication
details. A match describes the recorded local basis. Live citation reads
update the state, collapsed preview, icon and calendar time together using the
same localized live wording as the initial render. Exact raw
timestamps remain machine attributes/provenance, not a competing visible date format.
Related Work-scoped Decisions omit redundant scope prose from their primary body;
project-wide or unresolved scope remains explicit, and every original applicability
statement remains in the folded original records. Actual alternatives may use the
existing paired comparison roles for independently grounded readable comparisons.
All outline child entries share one indentation under their peer captions.
Top-level original instructions, evidence, timeline and verification disclosures
share the bordered card treatment, with spacing rather than adjacent separator rules.

Work headers present two peer metadata groups: the canonical Work's recorded state
and event times, and the explanation's readability plus repository comparison and
publication/check times. Neither group's state supplies the other. Narrow reading
stacks these same peer groups. Missing publication metadata has explicit missing
state/date labels, never substituted Work event times. Related Decision explanations
put the original question before option comparisons and explain each alternative's
expected result and actual applicable surface, rather than directing the reader
to folded originals for the primary answer. Exact originals remain available.

Explanation readability and repository comparison use equally sized icon badges
in one metadata row; constrained widths may wrap that same row without overflow.
Their meanings remain independent. A Decision's opening paragraph explains its
question and issue naturally, without a form-like “Original question:” prefix;
the directly explained alternatives, applicability and exact original remain.

The Work record uses the same sized icon badge, with its recorded-state label
available to assistive reading and its actual state still visible. Repository
explanation uses the same bordered explanation/repository metadata group as Work;
its single group spans the available width without inventing Work metadata.

Inside a Decision's folded originals, the complete reading-basis and exact
Decision/Question record dumps each require their own initially closed disclosure.
They remain complete and escaped; opening the parent does not open these dumps.


Initial live document delivery may precede the full read with identity-only pending
chrome. The subsequent authoritative body is rendered once under the ordinary read
checks in the same response. Observation metadata travels with that completed body
in an inert template and moves to the head when script mounts it; native consumers
may read the template only after the completion marker. The pending shell supplies
no publication availability, analysis state or observation authority. Offline exports
and non-document fetches retain their complete-document representation.


A live catalogue exposes a scoped result region for same-Project, same-language
query updates. The ordinary full GET remains the sole authority for rows, counts,
query/basis and link destinations; no client-side catalogue, new read endpoint or
retained cache is introduced. Preserving existing query controls across a response
does not preserve old result authority: old rows/counts are replaced by loading or
explicit local failure, and only the latest matching read can supply new results.
Current observation metadata is replaced with the matching full-response metadata.
Native forms, snapshot documents and exact Work selection retain their existing
public boundaries and query semantics.


### Reader-oriented production review

Preparation asks the authorized host to establish prior problem, actual change
versus existing mechanism, user-visible result and concrete recorded next action.
For repository understanding, establish a representative user journey before
responsibility/code-entry details and distinguish investigated local changes from
public/baseline behavior. Independent card summaries prioritize the problem,
supported result and material next action in a brief synopsis. Preserve exact
grounding while leaving hashes, test counts and methods in Work detail. Use the
scoped verification read to check the actual retest verdict and comparison reason
before writing about a pass or matching artifact samples. Review the actor,
operation and affected object against each cited implementation, and choose
idiomatic terms with concrete meaning in each language. Review each diagram element's actual
conditional/ownership claim; avoid broad repeated claim spans. Command/output
examples, field/alternative tables and all relevant measured modes belong to
grounded units, with illustrative and observed values distinguished. This is an
authoring obligation, not a keyword/length oracle or an admission quality claim.

Viewer may present fenced examples and consistent pipe tables starting on
blank-line boundaries or at the start of generated prose, and matched backticks
as inline code. A standalone closing fence ends an example before any following
prose. Raw
strings and all sealed offsets/citations remain
unchanged; other readers retain the same authored text. Neither a code example nor
a table cell becomes a Source quotation or observed run. Malformed block syntax
stays escaped literal text. This presentation never interprets
HTML or arbitrary links. The Overview introduction reuses the permitted
same-language repository Synopsis or the explicit repository Purpose unit when a
Synopsis is absent. The whole selected unit keeps its publication identity and
lifetime. Canonical Project Purpose stays a separate record. Work situation
sentences use actual typed history and retained retest facts, not semantic
parsing of original reports. No new domain
record, generated format, authority, provider call or read-side authoring exists.

Evidence panels retain that presentation over the original complete generated
unit and exact subclaim. A row-scoped table claim can retain its table context
without widening the cited claim or Source range. Byte checks use the original
raw string, not rendered table text. Cached DOM templates are request-local safe
presentation only and retain the publication's removal boundary.

Explicit `work:ID` and `decision:ID` references in generated prose are local
navigation hints with an authored displayed label. A Decision reference resolves
only to a unique Related Decision body rendered in the same Work. A missing
Decision target keeps the label with an unavailable indicator. The Viewer fixes
Project/language scope from the current request and delegates Work target
admission to the ordinary exact Work read. Offline targets must exist in that
export; other/malformed link syntax remains escaped. No borrowed Work
Source authority, inferred relation, separate lifetime or background lookup exists.

An exported document resolves a Work reference to an exact Work summary included
once in that document. It identifies an omitted destination in the output locale.
Quotations, examples and arbitrary URLs retain their normal literal rendering.
Authorship checks every diagram relation kind and direction independently, and
keeps next actions in a purposeful section instead of appending them to an
unrelated mechanism. This is not a renderer keyword classifier or semantic pass.

Caption presentation uses the first figure as the sole primary origin for every
substantive caption role, preserving list semantics for flow steps and exact
source-return links. Row actions name an explicitly selected cell claim when
available; otherwise they identify the factual file/range without inventing a
purpose. Both changes operate on existing admitted text and claim coordinates.
Production review includes complete-unit rereading after edits in each language
and recorded-time/scope wording for historical checks. The Repository article
explains its inspected basis, while adjacent metadata identifies the latest
available local comparison. Reading and export preserve the recorded prose.
Embedding omissions are described within exact evidence inspection rather than
under each reading action. Actual Source unavailability remains distinct. Live
previous/next diagram-description navigation preserves the document/figure scroll
and transfers keyboard focus to an equivalent local control without scrolling.
Direct deep links and native script-free navigation retain their explicit targets.

### Exact-production host reader review

Publication currentness and a diagram assessment do not establish that the host
has checked the reader obligations. Normal guarded article production additionally
requires an explicit active-host reader review before recording. The review binds
Project, subject, language, production identity, current plan and the hash of the
complete realization, including wording, claim ranges, citations and diagram roles.
Editing that realization or changing its language, scope or basis needs a new review.

The host's production status and intent include editorial guidance alongside the
existing review obligations. These questions do not change the preparation
fingerprint. Reread complete clauses in each language against the recorded actor,
affected field, receiver, branch, and time. Check restrictive wording against the
whole relevant branch, including earlier effects. A missing response field does
not erase supporting evidence. Anchor past completion to its time when the
current record has a different state. Show what a reader can use and the limits
first; detailed capture problems belong with the inspectable records unless they
change that judgment. Explain when an effect has to be captured and why.

For a material user action or recovery, the host review identifies the grounded
invocation, including required selectors, flags and units, and the expected
observable result. A short output example may illustrate the field or state the
reader should inspect, including distinctions such as absent, explicitly empty
and computed values when applicable. Give separate labeled steps for long
invocations and explain why a material check or effect occurs at its chosen point.
Introduce internal terms by what they mean for the reader's decision.
Document the actual rule clarified by a docs-only change.
A test-only Work can explain its added proof with a representative case.
Trace each applicable fallback before claiming that a condition leads to an error;
explain guards and outcomes that change what the reader experiences. Review the
corresponding supporting ranges in every language. Keep named checks and multi-mode
measurement comparisons in authored Verification units, with separate Limits and
earlier caveats where they qualify a nearby claim. Explain recorded Decision
questions before alternatives and outcomes. For a figure, assess whether
handoffs, branches or lifetime would be hard to follow in prose and use the
actual Source basis to author the relationship or record missing evidence.

For new sequence publications, a return must reverse the endpoints of an earlier
open call on its stated path. A sibling in the same parallel group supplies no
ordering. Separate guarded branches can return from the same unconditional call.
Authors trace a callback return and the containing operation return separately,
including any adapter that changes the result and the participant that receives it.
This checks the topology the author supplied. The underlying Source still needs
semantic assessment. Reading earlier publications preserves their admitted diagrams.

Projection owns the common obligation inventory. Work review covers the actual
problem/change/result, useful examples, state/next action, related decisions,
grounding/limits, readable organization and the actual language. Repository review
covers purpose/journey, responsibilities/code entry points, local/baseline scope,
known related Work navigation, grounding/limits, organization and actual language.
Decision review covers question/alternatives, choice versus recommendation,
reason/effect/scope, grounding/limits and actual language. These are questions for
the host, not prescribed headings, tables, lengths or repository-specific answers.

An example's exact bytes, field meanings, and operational result are independent
checks. Explain a diagnostic field using its owning object and its producer or
maintained format definition. Cite the relevant branch or representative test
when an operation and its produced artifact can have different outcomes.

The fixed handoff document opens with unfinished directions, open Questions and
Work results. In the handoff, Decision report and implementation plan, keep
exact Goal statements in a supporting disclosure so repeated operator
instructions remain available without preceding the primary reading path.
The document preserves Project Purpose and recorded risks, assumptions and
limits. Behavioral context and learning continuity are available through Recall.
A scoped check that began after the displayed publication belongs beside the
publication's summary as a later observation. Present its own assertion state,
declared scope and environment. Leave earlier outcomes and their comparison
verdicts inspectable. A changed scope or environment does not resolve an older
failed check. Work status, approval and the original publication remain distinct.
Revalidate the publication against its original Checkpoint grounding, omitting
only later evidence-only scoped check reports. A new explanation uses the full
current history. Corrections, ordinary Work changes, and Source availability and
forgetting rules continue to govern readability.

For each applicable obligation the host records addressed, justified not-applicable,
insufficient-evidence or needs-revision, a bounded rationale and exact unit indices.
Addressed needs actual units. A positive repository purpose review must refer to
the exact Synopsis or Purpose selected for the Overview introduction. If there
is no support for an introduction, that obligation remains incomplete. The
validator checks complete unique obligations, unit bounds and exact bindings;
it does not infer semantic adequacy from keywords,
formatting, citation counts or the host's positive declaration. Missing evidence
must remain insufficient rather than being converted into non-applicability.
Grounding/limits, readable structure and actual-language review always apply.
A positive language review references every prose unit, including unchanged units,
and covers the diagram wording in the same whole-realization review. This is an
inspection-scope requirement, not a minimum section, example or length quota.

At the authorized handoff, repository reading closes independently of Work in
each requested language. The scoped repository read reports whether the same
exact readable publication supplies its Overview introduction and substantive
article. An authorized host can follow the existing explicit production route
for missing or stale content, or request refinement for a current partial
publication against available current analysis. Read it back after recording.
An initial inspection is evidence of the gap until the relevant publication is
available. None of this starts generation, retention, or an ordinary-work blocker.

Operations retains the review as separate managed Derived metadata under the
existing dependency, forgetting and deletion boundary. An absent review cannot
complete normal production. An acknowledged incomplete review may accompany a
readable partial publication, but cannot make content complete. Deliberate legacy
prepare/compose/record remains readable and has no invented retrospective review.
Status separates readability/currentness, diagram assessment and reader review;
unchanged-basis skipping never manufactures a review, authors prose, renews Source
retention or blocks ordinary development. Explicit refinement obtains a new production.
Host reader review is neither independent semantic acceptance nor Human judgment.
