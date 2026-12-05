# Failure와 Recovery 계약

- 상태: active specialized architecture owner
- 소유 범위: cross-subsystem failure/degradation state, read/write consequence,
  propagation, retry, repair/rebuild, canonical transaction과 projection failure 구분,
  Guarded confirmation/execution failure, process/long-operation observation과 recovery
- 상위 architecture 기준: [논리 아키텍처](architecture.md)
- core domain 기준: [핵심 도메인 모델](domain-model.md)
- analysis 기준: [Repository Intelligence 계약](repository-intelligence.md)
- portable 기준: [Portable Context 계약](portable-context.md)
- version 기준: [Versioning 정책](versioning-policy.md)
- validation 기준: [기술 검증 계획 V08·V10·V11](validation-plan.md)
- 비소유 범위: normal entity/capability meaning, concrete storage/process/filesystem
  technology, retry algorithm, timeout value, supervisor topology와 merge algorithm

이 문서는 failure를 empty success나 다른 subsystem의 실패로 바꾸지 않고, 사용자가
무엇을 계속 읽고 신뢰하며 누가 어떤 recovery를 수행해야 하는지 정의한다. 상태는
identity, affected scope, Source/operation basis와 함께 표현하며 system-wide boolean으로
일반화하지 않는다.

## 1. Failure invariant

1. Canonical mutation은 전부 commit되거나 canonical success가 남지 않는다.
2. Projection, analyzer, provider, index, renderer와 process failure는 Canonical Context를
   조용히 수정·삭제·복구하지 않는다.
3. Partial/degraded result는 usable remainder와 omitted/failed scope를 함께 제공한다.
4. Retry는 실패한 operation의 owner가 판정하며 caller가 duplicate canonical mutation을
   만들지 않는다.
5. Rebuildable Derived State의 corruption/loss를 canonical loss로 확산하지 않는다.
6. Repair와 rebuild는 구분하며 어느 것도 user Decision이나 correction을 되돌리지
   않는다.
7. Failure result는 user-visible consequence, retry owner와 next safe action을 가진다.
8. Process observation은 complete stdout, stderr, exit/termination과 duration을 잃지
   않는다.
9. Guarded effect는 valid exact-match confirmation의 pre-dispatch validation보다 먼저
   dispatch되지 않는다.
10. Checkpoint verification execution은 presentation label이 아니라 trusted operation이
    transient exact invocation에서 derive한 fingerprint와 observed exit/termination으로
    correlate하며 raw invocation을 durable process evidence로 보존하지 않는다.
11. Immutable long-operation publication은 caller output 전달과 별개로 inspectable하다.
    Publication 뒤 caller가 중단되면 read-only state inspection으로 completed publication과
    remaining records를 확인하고 이미 published된 preparation을 blind retry하지 않는다.
12. 여러 verification execution은 마지막 validation-looking command 하나로 collapse하지
    않는다. Required/focused/broader/diagnostic scope, setup-environment·exploration·intermediate·
    final validation role, baseline·environment·candidate attribution, supersession/recovery와
    ambiguity를 preserved execution별로 유지한다. Recovery는 same-validator의 inspectable
    covering numeric success를 요구하며 scratch/unknown 성공은 validator 실패를 지우지 않는다.
    Canonical Checkpoint와 raw command의 same-execution reconciliation은 exact fingerprint,
    numeric outcome과 Source identity를 요구한다. Product가 typed behavior-preserving basis에서
    결정적으로 붙인 canonical outcome note만 재구성해 비교하며 그 밖의 conflict는 favorable
    result로 선택하지 않는다.

## 2. State matrix

아래 state는 cross-subsystem operation과 information health의 공통 vocabulary다.
Repository capability나 domain lifecycle owner가 더 좁은 meaning을 정의하면 이 문서는
그 state가 subsystem boundary를 지날 때의 consequence만 소유한다.

| State | Owning subsystem | Information class | Read allowance | Write allowance | User visibility | Retry owner | Rebuildability | Operation-failure effect |
|---|---|---|---|---|---|---|---|---|
| `unavailable` | 현재 Source/capability/resource를 여는 subsystem | availability metadata 또는 operation result; underlying canonical/derived identity는 유지 | historical canonical과 unaffected result read 허용, unavailable content read 금지 | unavailable basis에 의존하지 않는 scoped write만 허용; freshness를 확인한 것처럼 쓰기 금지 | missing resource, affected scope, usable remainder와 bind/configure action 표시 | resource를 획득·bind·invoke하는 Local Operations 또는 producing subsystem | Source는 rebuild 대상 아님; Derived는 basis가 돌아오면 rebuild 가능 | affected operation만 미수행/실패; aggregate는 degraded/partial로 계속 가능 |
| `unsupported` | format/capability meaning owner | capability/format diagnostic; canonical content가 아님 | opaque identity/metadata와 unaffected content read 허용 | unsupported meaning을 drop/coerce한 write 금지 | detected kind/version/scope와 supported alternative 표시 | 자동 retry 없음; owner upgrade 또는 capability implementation 필요 | Derived는 supported producer가 있으면 rebuild, canonical은 supported upgrade 필요 | requested scope 실패; unsupported를 empty success로 보고 금지 |
| `partial` | bounded result를 생산한 subsystem | Derived result, projection 또는 aggregate operation result | provenance가 완전한 usable subset만 read 허용 | subset을 complete basis로 canonical write 금지; independent successful writes는 명시적으로 유지 가능 | completed/failed/omitted scope와 coverage 표시 | failed child scope의 owning subsystem | 입력이 있으면 affected Derived subset rebuild 가능 | aggregate는 partial이며 complete success가 아님; successful independent outcomes는 보존 |
| `failed` | operation을 실행한 subsystem | operation result와 diagnostic; partial artifact는 별도 분류 | 이전 committed/current state와 verified partial result만 read 허용 | failed operation의 uncommitted write 금지 | exact operation, scope, error, outputs, exit/termination과 retry consequence 표시 | operation owner가 idempotency와 precondition 확인 후 결정 | Derived operation은 가능하면 rebuild; canonical failure는 retry/repair 전 새 success 없음 | 해당 operation 실패, aggregate는 나머지를 계속하되 failure count 보존 |
| `stale` | Source/analysis/projection owner | Source availability, Derived result 또는 projection freshness metadata | historical basis임을 표시한 read 허용, current fact로 read 금지 | stale basis로 validity/coverage를 current로 갱신하는 write 금지 | old/current snapshot basis와 refresh/review action 표시 | source observer 또는 derived producer | Derived는 refresh/rebuild 가능; canonical history는 rebuild하지 않음 | current-grounded request는 degraded/partial; historical inspection은 성공 가능 |
| `contradicted` | Canonical Context Kernel이 relation/state meaning을 소유 | Canonical lifecycle state와 provenance-bearing review Candidate | 양쪽 claim/Decision과 Source read 허용 | automatic overwrite/resolve 금지; explicit correction, evidence, supersession 또는 user review만 허용 | conflict identities, basis, applicability consequence와 unresolved state 표시 | Inquiry/user review owner; analyzer/provider 자동 retry 대상 아님 | rebuild 불가; 새 evidence/semantic resolution 필요 | current applicability를 단정하는 operation은 blocked/degraded, unrelated operation은 계속 |
| `degraded` | aggregate/health를 제공하는 Local Operations 또는 projection owner | operational health 또는 aggregate projection | declared usable capability와 canonical read 허용 | degraded dependency와 무관한 owner-validated write 허용 | lost capability, cause, safe remainder와 recovery owner 표시 | 원인 subsystem owner; aggregate layer는 retry를 대신 결정하지 않음 | 원인이 Derived/resource면 가능, canonical semantic conflict면 불가 | 전체 실패가 아니며 requested guarantee를 축소한 success도 아님; degraded outcome으로 종료 |
| `corrupt` | 해당 durable/derived format owner | integrity diagnostic과 quarantined state | 검증된 unaffected partition만 read; corrupt bytes를 domain record로 read 금지 | corrupt state에 in-place normal write 금지 | affected format/scope, integrity evidence와 data-at-risk 표시 | format owner가 repair/rebuild 판단 | Derived는 canonical/source basis에서 rebuild; canonical은 검증된 repair/restore만 가능 | affected operation 실패, quarantine하며 empty/fresh state로 가장 금지 |
| `repair_required` | invariant를 복구해야 하는 authoritative owner | operation/health state; repair evidence는 provenance를 가짐 | owner가 정의한 safe read-only subset만 허용 | 일반 write 중단; validated repair operation만 허용 | invariant, affected scope, repair owner, risk와 post-check 표시 | authoritative subsystem/Local Operations가 조정 | Derived는 대개 rebuild; canonical은 deterministic repair만 가능 | dependent mutation 실패/차단, unrelated subsystem read/operation은 격리해 계속 가능 |

State를 전환할 때 prior state와 evidence를 지우지 않는다. `degraded`는 aggregate
consequence이고 원인 state를 대체하지 않는다. `repair_required`는 repair 명령이
존재한다는 제품 API 약속이 아니라 normal write가 안전하지 않은 invariant 상태다.

## 3. Canonical mutation failure와 projection failure

Expiry maintenance preserves cleanup and subsequent remaining-count inspection
as independent per-owner outcomes. Operations, CLI and MCP expose both
`cleanup_diagnostic` and `inspection_diagnostic`; neither replaces the other.
Unknown removed identities or remaining counts stay null, and either failure
keeps the partition incomplete. Explicit retry inspects the actual persisted
prefix without restoring removed content. Batch completion, total backlog and
logical-only removal retain the privacy owner's existing meanings.

Runtime health는 각 store의 availability와 failure cause를 독립적으로 검사한다.
Candidate, Privacy 또는 다른 보조 store의 비호환/손상을 Canonical Context의
unavailability로 일반화하지 않으며, 실제로 읽을 수 있는 canonical memory는 계속
사용 가능하다고 보고한다. Runtime root/lock 자체의 접근 실패는 shared failure다.

Canonical mutation과 projection은 서로 다른 authority와 success boundary를 가진다.

### Canonical mutation failure

- Kernel invariant validation, transaction, durable publication 또는 atomic response
  boundary가 완료되지 않으면 mutation은 `failed`다.
- Question response처럼 여러 canonical meaning을 묶는 operation은 Source linkage,
  interpretation, Decision과 Question transition이 모두 성공하거나 아무 canonical
  success도 남지 않아야 한다.
- Caller에게 response를 render하지 못했더라도 commit이 성공했다면 canonical mutation
  success와 response projection failure를 각각 보고한다. 같은 mutation을 blind retry해
  duplicate record를 만들지 않는다.
- Commit 여부를 확인할 수 없으면 success로 추측하지 않고 `repair_required` 또는
  operation-specific indeterminate diagnostic로 authoritative owner의 확인을 요구한다.

Checkpoint의 Work-scoped Decision mismatch는 canonical `InvalidInput` cause와 exact
Checkpoint Work/Decision/Decision Work identity를 전달한다. Local Operations는 같은 Kernel
precondition으로 preflight하고 Store는 transaction 안에서 다시 검증한다. Host는 safe typed
cause와 현재 workflow/required next action을 보존하며 internal storage source/backtrace를 노출하지
않는다. Canonical inspection으로 exact Work applicability를 확인한 뒤 수정한다.

### Scoped verification failure attribution

An operator-reported passing assertion can coexist with partial Checkpoint verification
when the observed command's overall completion is unconfirmed. The command receipt
preserves exit, cleanup, and execution state. Terminal verification claiming Passed
requires a Passed scoped Checkpoint attached to the same captured Source.

Scoped Checkpoint admission records the
failed fixed predicate names in a bounded typed error. The diagnostic includes
Work identity/revision, verification/assertion states, execution window, artifact
and target counts, repository Source identity and digests of supplied operation,
invocation and snapshot identifiers. Draft admission includes the supplied Command
Source identity even if a run predicate fails before loading it; this is a claimed
binding, not proof of a valid Source. Command-binding failures additionally include
its observed recorded time. Declarations, target paths, assertion
text, environment descriptions, output and raw invocations are excluded. CLI and
MCP expose this safe cause without exposing generic storage error chains. Rejection
commits no Checkpoint; a later valid capture does not explain a historical rejection.

The local rehearsal preserves the first failed RPC or rejected tool result separately
before teardown:
request number, closed operation/stage/outcome, monotonic request/process durations,
response limit, process identity/executable digest, observed numeric process outcome,
received-byte count and host load. It never retains arguments or arbitrary exception
text in this diagnostic. Failure to persist it cannot replace the primary exception.
The private complete allowed process streams and final numeric teardown outcome
remain separate. A response-wait timeout identifies no internal analyzer stage;
that stage remains explicitly unobserved without corresponding evidence.

### Projection failure

- Local diagram pending-job errors must preserve the original failure, reject
  geometry and release the failed runtime without damaging another local read.
  Error/null/undefined/numeric throws and VM interruption remain failures. A successful
  native job return alone is insufficient: Promise callbacks convert throws into
  rejections. Geometry admission checks unhandled rejections after the bounded job
  queue drains, including callbacks from the installed asynchronous shim. The
  shim supports cancellation while a callback is pending and keeps the other
  callbacks in queue order under the existing job and time limits. A rejection
  handled before drain completion is not an unhandled failure. The tracker retains
  only a count, never JS values, exception content or context ownership. Recovery
  must respect the existing time, memory, stack, job and output bounds. A scoped
  cleanup check does not establish safe disposal across the complete Viewer.
  Native execution is therefore owned by a local child process: signal, EOF,
  protocol/size rejection or timeout discards that process and rejects its geometry.
  The reader retains its own state; the next request may create a fresh child.
  Primary stage/error, observed process outcome and forced cleanup outcome remain
  distinct. Returned native failures also carry the submitted bounded geometry's
  SHA-256/byte count, monotonic request duration and engine/configuration identity.
  A submitted-input fingerprint does not prove transmission or callback entry;
  initialization failures keep their original stage. Executable/build attribution
  still requires the caller's actual selected-artifact receipt. The parent retains one bounded first native-worker
  diagnostic on stderr (engine identity, operation stage, worker PID and numeric
  outcomes). A rejected startup preamble can retain at most 1,024 native diagnostic
  bytes before any graph has been transmitted; no request/Source body or inherited
  credential is available to that child. A broken diagnostic sink cannot replace
  the primary failure. Worker
  death-on-parent-exit and ordinary kill/reap cleanup prevent orphan native work.
  This is native-fault containment, not a claim that an unidentified engine/binding
  memory defect was causally repaired.

  Native initialization follows the same disposal boundary. Until Context and
  installed code initialization succeed, the worker retains native handles without
  running VM destructors on an error return. A partial Context allocation can leave
  a freed node in the pinned engine's GC list; automatic Runtime destruction would
  traverse that node. The worker reports the initialization error, exits, and is
  reaped by the supervisor. Fully initialized engines retain ordinary ownership;
  successful handle-release controls remain separate. This does not turn an
  unexplained historical native fault into a diagnosed allocation failure.

- Retained repository Source identity/binding rejection identifies the failed fixed
  predicate names without disclosing body bytes, identities or stored values. All
  Project, Analysis Snapshot, Source, binding, retention and chronology predicates
  still reject independently. A chronology predicate failure alone does not prove
  a clock defect; recovery must inspect preserved evidence rather than relax the check.
- Recall selection, map, document generation, preview, render 또는 export presentation이
  실패해도 input canonical record와 Repository work result는 그대로다.
- Projection이 일부 section만 만들면 `partial`과 omission/failure scope를 보고하며
  complete document로 adoption하지 않는다.
- Projection retry/regeneration은 source snapshot, canonical read revision과 generator
  basis를 다시 확인한다.
- Requested-language generated body를 실현할 수 없거나 실현 여부를 확인할
  수 없으면 affected projection/document는 `unavailable` 또는 `degraded`다.
  Requested-language metadata만 보존하거나 영어 body를 반환한 것을 성공으로
  바꾸지 않는다. Fixed UI locale fallback은 이 generated-content failure와 별개다.
- Projection 실패를 canonical transaction failure, repository work failure 또는 user
  Decision rollback으로 보고하지 않는다.

따라서 canonical commit 뒤 response projection이 실패한 경우 “작업 전체 실패”로
재시도하거나 “projection만 실패했으므로 canonical commit도 없었다”고 가정하지
않는다. 두 result identity와 retry ownership을 분리한다.

### Shared explanation failure

Operations supplies typed changed/expired/deleted/withheld/comparison-unavailable
causes at the actual failed branch. Reader renderers do not classify diagnostic
strings. Explained snapshots and known generation basis remain distinct from a
current comparison; inability to perform that comparison is not confirmed change.

This distinction also applies when Repository preparation detects the mismatch
before Source validation: confirmed changed identity rejects new authoring. In
retained reading, changed/unavailable comparison preserves the intact permitted
publication with its original basis; semantic impact remains unknown. Source
bodies have independent availability and no current-file fallback.
An unavailable or generic dependency is never presented as a more specific cause
without confirmation. Current publication/Source checks are shared by bounded
MCP and exact citation reads. Dynamic check time changes no publication token.

Work name, summary and article fail within their independently admitted publication
scope (Projection's format-6 contract). A technical article Source failure cannot
erase a separately current Goal-grounded name or report-grounded summary. A genuinely
cited summary Source expiry preserves the admitted summary with range-local
unavailability. Explicit removal/authority loss still withholds that summary;
no dependency is removed after retention. Each unavailable scope keeps its own state/diagnostic and
explicit prepare/compose/record recovery. Canonical state, both event bases and
independent verification/review/acceptance remain readable. Replacing/deleting one
scope never falls back to another historical realization of that scope.

Work and Decision reads distinguish no reported result, no generated interpretation in the
requested language, stale evidence, unavailable preparation/storage, corrupt
current-format content and unsupported format. Missing, explicitly deleted and
pending-forgetting withheld interpretations have distinct public states. Generation
failure is a separate operation outcome and never overwrites a permitted output.
Latest-output selection/publication uses committed local insertion order; equal or
rollback UTC and random IDs cannot resurrect earlier content. Only Current retained content is
shown; failure preserves canonical answers and explicit original evidence. A
contradiction/supersession relation is visible even for a freshly recorded interpretation
and is not resolved by generation. Structured state facts remain separate from prose.

Explicit record recomputes the current fingerprint under the mutation lock and
rejects wrong version/language/evidence roles before retention. A rejected response
does not replace earlier usable content. Recovery is explicit preparation, active-host
generation and recording; reads never retry generation or transmission. Evidence-budget
failure reports insufficiency without truncation. Cache loss cannot damage canonical
records. Explicit deletion reports incomplete sanitization and can be retried, while
the existing canonical forgetting barrier withholds affected content immediately.
Host execution/access/authorization failure is separate from missing canonical facts;
the product cannot invent that authority or certify submitted prose truth.

Size rejection identifies its dimension: raw input file, complete compact preparation,
compact realization, retained envelope or managed content body / short metadata field.
Diagnostics include measured and allowed bytes (bounded file reads may report an
observed lower bound), a valid recovery action and no submitted Source/prose/credential
content. Explanation CLI Product rejection exits 1 with no success receipt and no
misleading usage hint; parser/command-shape errors remain usage exit 2. Compact
response excess can be retried with reduced prose/generator metadata and intact
authored units/keys. File excess can first remove formatting whitespace. Retained
metadata insufficiency must be identified before host generation; it requires Product
support for the evidence shape rather than endless answer shortening.

Preparation reserves the whole supported response against actual retained metadata
and worst-case recording-time serialization. Record repeats admission under the
mutation lock and validates actual retained bytes before storage. Rejected recording
inserts no partial record, mutates no canonical state and leaves prior valid explanation
bytes usable on their unchanged basis. Valid subsequent recording remains supported;
size fit cannot satisfy a pending campaign observation or stale publication binding.
Malformed retained content reports a fixed repair diagnostic without echoing JSON
values. Oversized/corrupt content is withheld. Preserve original artifacts; explicit
preparation, authorship/composition and recording can admit a replacement from
permitted evidence without deleting the original first.

New document/snapshot publication rechecks the canonical equality basis and the
latest retained explanation under the existing mutation lock. Changed, deleted,
unsupported or unavailable dependencies reject publication without a partial file.
Re-render from current evidence before retry. Current document reads also reject
previously prepared projections with deleted explanation content. This local barrier
does not retract copies already exported by the user.

### Guarded confirmation and execution failure contract

Guarded confirmation outcome은 confirmation request/revision, user-response Source와
operation identity를 보존하며 다음 behavior를 구분한다.

| Confirmation/execution condition | Required result |
|---|---|
| `missing` | explicit response가 없으므로 `not_dispatched`; general consent나 silence로 대체하지 않음 |
| `denied` | explicit denial Source를 보존하고 `not_dispatched`; 같은 request를 승인으로 reinterpret하지 않음 |
| `stale` | request/current Candidate basis가 달라 `not_dispatched`; current revision으로 새 confirmation 필요 |
| `expired` | expiration을 지났으므로 `not_dispatched`; 새 expiration/revision의 confirmation 필요 |
| `mismatched` | action, target, expected effect, scope, revision 또는 fingerprint가 다르므로 `not_dispatched` |
| `reused` | 이미 consumed된 confirmation을 reject하고 `not_dispatched`; 다른 effect나 retry에 transfer하지 않음 |
| `dispatch_failed` | validation/consumption은 확인됐지만 dispatch 실패가 확정됨; `not_dispatched`와 consumed state를 함께 보고 blind reuse하지 않음 |
| `execution_failed` | dispatch는 확인됐고 execution failure도 확인됨; `dispatched_and_failed`로 보고 success로 바꾸지 않음 |
| `execution_outcome_indeterminate` | termination/communication loss 뒤 dispatch/effect completion을 확정할 수 없음; success를 주장하거나 silently retry하지 않음 |

Missing, denied, stale, expired, mismatched와 reused confirmation은 Guarded effect를
dispatch하지 않는다. Changed action/target/expected effect/scope/request revision은 새
confirmation 없이 mismatch를 repair할 수 없다. Confirmation transport/display failure도
approval로 해석하지 않고 Host and User Adapters가 같은 logical request를 viewer/CLI
fallback으로 전달하거나 `not_dispatched`로 끝낸다.

Confirmation consumption과 dispatched operation은 `architecture.md`의 한
`operation_identity`로 연결한다. `execution_outcome_indeterminate`이면 Local Operations는
known confirmation/dispatch observations, external target의 inspectable status와 recovery
scope를 제시한다. Outcome을 안전하게 판정할 수 있을 때만 scoped reconciliation을
수행하며, 그렇지 않으면 `repair_required`로 두고 새 confirmation을 받아도 같은 effect를
silent retry하지 않는다. Cooperative confirmation은 이 recovery contract를 OS sandbox나
security enforcement 보증으로 바꾸지 않는다.

## 4. Failure propagation matrix

| Failure | Immediate owner/state | Preserved behavior | Forbidden propagation | Recovery owner/action |
|---|---|---|---|---|
| one language analyzer failure | Repository Intelligence, affected language/area `failed` 또는 `partial` | inventory, other languages/areas, prior historical snapshot와 Canonical Context | repository-wide empty success나 total canonical failure | adapter/Repository Intelligence retry; scope-specific reanalysis |
| semantic-provider unavailable | Provider Boundary `unavailable`, provider-backed capability `degraded` | local inventory/structural, Inquiry, Decision, Checkpoint, Recall과 canonical read/write | opt-in 확대, local core failure 또는 old annotation을 current로 표시 | Repository Intelligence/Local Operations가 config/availability 뒤 explicit retry |
| Derived Index corruption | index owner `corrupt`, dependent search/projection `degraded` | Canonical Context, Source basis와 non-index read | canonical loss, corrupt index query 또는 silent empty index | owning subsystem이 quarantine/delete 후 rebuild; Local Operations가 progress 관찰 |
| Canonical transaction failure | Kernel `failed` 또는 commit 불명 시 `repair_required` | last verified committed state와 unrelated derived/history read | partial canonical success, projection-only degradation으로 축소 또는 blind retry | Kernel이 commit state 확인, idempotent retry/validated repair |
| Canonical forgetting cleanup interruption | Local Operations의 durable operation이 `prepared`, `canonical_committed`, `repair_required` 또는 `completed`를 보존 | tombstone이 확인된 뒤 관련 Candidate/managed Derived content는 read barrier로 withheld; unrelated record는 read 허용 | local cleanup/post-check 전 complete success, 관련 Candidate promotion 또는 provider deletion success 추론 | Local Operations가 같은 operation identity와 invalidation으로 owner cleanup과 residue post-check를 reconcile |
| bundle conflict | Portable Context의 named conflict; unresolved operation `partial`/`failed` | both histories, common-base/lineage와 unaffected additions | Decision/Question/delete-modify silent overwrite | user-owned resolution 또는 branch; Portable I/O가 result/provenance 보존 |
| document-generation failure | Projections and Documents `failed`/`partial` | canonical records, analysis, ordinary work와 prior adopted Sources | repository work/Checkpoint rollback 또는 failed draft 자동 adoption | Projection owner가 same/current basis 확인 후 retry/regenerate |
| Recall-projection failure | Projections and Documents `failed`/`partial` | direct canonical inspect, existing Question/Decision/Checkpoint와 ordinary work | hidden fallback memory를 authority로 사용하거나 canonical mutation | Projection owner retry; user에게 unavailable sections와 direct inspection path 제공 |
| Candidate Inspection failure | Projections and Documents가 affected `candidate_inspection` scope와 `unavailable`/`unsupported`/`corrupt`/`repair_required`/`failed` root cause를 보존한 `failed`/`partial` 또는 `degraded` | 검증된 Candidate identity/lifecycle data와 canonical state; direct scoped inspection | Candidate-empty success, Candidate promotion, deletion, disposition/retention rewrite 또는 interpretation change | Projection owner가 read basis를 확인해 retry; privacy/domain owner만 explicit mutation 수행 |
| required Question/Decision transition rejected or unavailable | Inquiry/Host의 affected transition `failed`; work authority는 `question_required`/blocking 유지 | current Materiality Review, Candidate/Question lifecycle, canonical records와 unrelated reads/work | ordinary prose/chat, Context-only preference, recommendation, Guarded confirmation 또는 attempted work를 Question response/Decision으로 추론 | exact failed action과 blocker를 보고하고 `Question Candidate → Question → current Frontier receipt → current-host response → Decision`의 실패 지점부터 retry; 성공 뒤 Materiality Review applicability 재평가 |
| Checkpoint work authority discovery/review missing/stale/late/unresolved | Inquiry/Local Operations `failed`; no Checkpoint publication | Engineering Choice Discovery와 Materiality Review Candidate, canonical Goal/Question/Decision, Analysis Snapshot과 ordinary repository work; deterministically observed late work-authority/readiness revision은 dimension과 affected changed path를 보존 | pause/completion success 추론, broad Goal authority, post-work discovery/review backfill, recommendation/convention을 authority로 승격, later fact/agent/delegation/Decision/research/learning-ready meaning으로 earlier affected work를 certify | missing discovery/review는 새 bounded work의 pre-work boundary에서만 기록; every-choice mapping, exploratory evidence나 existing Question/Decision lifecycle을 완료한다. Late first review나 deterministically late work-authority/readiness revision은 이미 수행한 work를 retroactively repair하지 못하며 새 bounded pre-work boundary가 필요함 |
| Work Item grouping missing/invalid | Canonical Context 또는 Projections의 affected grouping `failed`/`partial`; unrelated Project read는 유지 | Project Purpose, Goal/Decision/Checkpoint 원본 identity와 unresolved grouping diagnostic | equal goal text, latest record, changed-path overlap이나 display order로 Work Item identity를 발명 | writer는 exact Goal Context identity를 다시 제출; existing unresolved record는 명시적 correction/supersession 계약 없이는 다른 Work Item으로 재분류하지 않음 |
| executable work scope or coupled-artifact review missing/stale/late-expanded | Inquiry/Local Operations `failed`; `ready_for_work`/Checkpoint publication 차단 | descriptive Materiality Review, exact typed path/component/work-context binding, complete coupled-artifact category review와 baseline/current fingerprints; 한 Checkpoint의 uncovered values와 current binding/basis/next action을 한 diagnostic으로 보존 | descriptive affected scope를 executable scope로 추론, artifact class를 자동 허용, first mismatch 뒤 나머지를 숨김, already-changed path를 late expansion으로 authorize | existing Materiality inspection transition으로 first write 전에 bounded scope와 included artifact를 bind; newly discovered artifact는 first write 전 prospective expansion하고 late path는 새 pre-work boundary에서 처리 |
| required Learning Deliberation missing/pending/reconsidered | Inquiry/Local Operations `failed`; affected work는 `learning_deliberation_pending`, no Checkpoint publication | authority result, exact discovery/review basis, current Candidate rounds와 explicit participation Source; unsupported routine downgrade는 prior deliberation-worthy state를 유지 | inactive로 추론, user-owned blocker 대체, pre-response recommendation 삽입, restart를 terminal로 취급, agent preference/implementation selection으로 routine downgrade | exact dimension Candidate를 begin/continue; select 뒤 feedback과 completion, delegate/skip terminal 또는 bounded research/prototype 후 readiness 재평가. Routine downgrade는 current Source-backed research/prototype evidence 또는 exact current-host user withdrawal/narrowing basis로만 prior Review를 revise한다. Equivalent successor는 이 effective state와 terminal non-Decision satisfaction을 이어받으며 pending/reconsidered branch는 계속 차단한다 |
| Guarded confirmation invalid/unavailable | Host/Adapter 또는 Local Operations `failed`; operation `not_dispatched` | ordinary non-Guarded work와 exact request/response observation | fallback 없이 approval 추론, invalid confirmation consumption 또는 Guarded dispatch | Host가 viewer/CLI fallback; Local Operations가 exact new confirmation 전 dispatch 차단 |
| Guarded execution indeterminate | Local Operations `repair_required` 또는 operation-specific indeterminate | request/response/consumption/dispatch observation과 unaffected work | success claim, silent retry 또는 confirmation reuse | scoped external-state reconciliation; 안전하게 판정 못 하면 repair_required 유지 |
| repository-scoped Codex activation conflict/failure | Host/Adapter setup `failed`; repository and canonical state unchanged | unrelated project config/hooks, Runtime Home와 other repositories | tracked/project-owned config overwrite, global fallback registration, silent MCP disable 또는 automatic trust | user가 named conflict를 해소한 뒤 exact enable retry; broken required MCP는 Codex startup/resume에서 visible failure |
| dogfood SessionStart evidence interpretation failure | validation evidence `evidence_failed`; malformed/conflicting identity, binding mismatch와 indeterminate timing은 `evidence`, validator state/boolean 모순은 `validation_internal` | raw evidence, exact repository/session binding, candidate와 frozen-task identity; product behavior 판단은 activation 검증과 분리 | transport `task_started`를 actual task visibility로 간주, unfamiliar ordering을 operator setup fault로 귀속, later MCP로 missing activation을 복구, prior failed campaign을 qualification evidence로 재사용 | validation owner가 supported transport/fixture를 검증; proven absent/late만 operator environment failure이며 실제 setup correction은 user-controlled trust 경계를 유지 |
| dogfood capture lifecycle/derived intake failure | validation `evidence_failed`; behavior, activation/environment와 validator-internal attribution은 독립 유지 | staged all-cycle diagnostics, exact raw hashes, intermediate interrupted turns와 terminal completion basis | incomplete/ambiguous turn을 success로 추정, unrelated later completion으로 recovery, partial campaign publication, rejected campaign의 rollout 교체 | validation owner가 staged evaluation과 derived savepoint를 완료한 뒤 하나의 terminal summary/state/inventory를 게시. Publication 실패는 original bytes rollback; journal이 남으면 staging/backup을 보존하고 `repair_required` read/mutation barrier로 차단. Rejected campaign은 historical evidence이며 새 campaign identity가 필요함 |
| naturalistic MCP memory observer unavailable | validation `unsupported`; candidate/process scope와 technical-gate resource evidence는 독립 유지 | candidate hash, direct external-host launch topology, explicit null measurement와 existing V11 RSS evidence | harness-parent RSS를 external VS Code MCP RSS로 재명명, zero sample을 pass로 간주 또는 payload 수집으로 process identity 추정 | validation owner가 candidate-bound process/lifetime observer를 구현한 새 campaign에서만 retry; historical unsupported evidence는 rewrite하지 않음 |
| required long-lived multi-Work observation absent | validation `insufficient_evidence`; deterministic implementation regression과 naturalistic qualification을 독립 유지 | fixture/production regression 결과와 candidate-bound campaign identity | static fixture, agent review 또는 서로 다른 Project의 cycle을 one-Project live journey로 재명명 | user가 하나의 candidate-bound Project를 fresh sessions에서 사용하고 multiple stable Work identity/state/history를 직접 관찰한 뒤 human observation/review를 새 immutable run으로 기록 |
| live browser input/paint observation absent | validation `insufficient_evidence`; snapshot-export request timing은 measured proxy scope로 유지 | candidate-bound monotonic request duration/completion과 static accessibility observations | export duration을 browser input/paint latency로 재명명하거나 static HTML/agent prose로 live usability를 통과 | user가 `en`/`ko` live Viewer에서 input response와 resulting paint를 직접 관찰하고 limits와 함께 human observation/review를 새 immutable run으로 기록 |
| dogfood candidate executable binding mismatch | validation evidence `evidence_failed`; candidate binding integrity rejection | prepared campaign, exact candidate HEAD와 bound executable names/private paths/SHA-256; existing immutable historical evidence remains read-only | current path existence나 newly observed hash를 prepared identity로 간주, mismatch를 qualitative uncertainty로 downgrade, replacement bytes로 activation/export/document/Viewer/CLI evidence publish | validation owner가 each candidate executable use 전후 hash를 확인하고 publication을 차단. Prepared campaign은 고치거나 rebind하지 않고 correct clean candidate로 새 campaign identity를 준비 |
| forced process termination | Local Operations/process owner `failed`, termination recorded | committed state, complete captured streams와 unaffected subsystem state | exit success 추정, child 상태 은폐 또는 partial canonical publish | process owner가 child cleanup/commit check 뒤 scoped retry; V10 technology 선택 |
| unavailable source repository | Local Operations/Source `unavailable` | source-independent canonical read, Inquiry history, Decision와 Checkpoint | fabricated current code link/freshness나 Project loss | explicit bind/rebind; Repository Intelligence refresh after availability |
| unsupported format version | Versioning owner `unsupported` | original bytes/state와 safely inspectable metadata | partial import, field dropping, empty initialization 또는 write-back | format owner의 supported upgrade, Derived rebuild 또는 newer implementation |

각 propagation result는 root cause, affected scope, downstream degradation과 independent
success를 함께 보존한다. Aggregate caller는 모든 bounded child outcome을 모은 뒤
failure/partial/degraded를 판정하며 첫 실패에서 나머지 독립 작업을 조용히 생략하지
않는다.

Checkpoint 요청의 Goal과 기준 스냅샷에 해당하는 Materiality Review가 없으면 그
검토가 필요하다고 보고한다. MCP 오류는 요청의 두 식별자와 현재 Discovery 또는
Review 절차를 함께 안내한다.

Campaign mutations serialize on the campaign directory for the lifetime of
the writer. An interruption during preparation releases the lock. The
publication journal becomes visible only after the rollback files and staged
updates are ready. Once the journal is visible it identifies the stage and
protects reads and writes until publication or rollback finishes. Evaluation
and review directories are published by rename and verified by their receipts.
A completed immutable directory stays readable after an interrupted publisher.
The directory is installed by an atomic no-replace rename. A synchronization
failure after the rename reports a visible publication with unconfirmed directory
durability, so inspection can verify the receipt before any further action.
When a destination requires new containing directories, the publisher
synchronizes each introduced parent entry as it creates the directory.
A file batch whose final journal removal could not be synchronized reports the
visible publication or rollback and keeps the staged recovery data. A failure
to synchronize the initial journal leaves the previous files in place and
reports that the journal needs inspection.

Retained Naturalistic campaign reprocessing is a validation correction, not a
Product retry or source repair. A separate immutable collection run may normalize
the original observations with a new collector revision while retaining the exact
observed candidate and historical rejection. Product-dependent materialization
requires the original executable/repository/canonical inputs and verified private
Runtime copies. Missing material yields a bounded incomplete publication with one
causal blocker; evaluation/CLI/review/qualification/lineage dependencies are
`not_run` with that prerequisite, never independent Product failures. Source or
collector drift rejects publication. Original campaign bytes, late resource limits
and post-session explanation provenance remain unchanged. The validation owner
defines collection/publication verification and the exact affected observation;
missing post-session material does not by itself require eight new measured chats.

## 5. Repair와 rebuild

`repair`는 authoritative 또는 durable state가 invariant를 만족하도록 검증된
transformation/cleanup을 수행하는 일이다. `rebuild`는 disposable Derived State를
Canonical Context와 Source basis에서 다시 계산하는 일이다.

| Responsibility | Repair | Rebuild |
|---|---|---|
| Typical target | canonical transaction marker, supported schema publication, binding/integrity metadata, managed durable artifact | index, graph, embedding, cache, layout, Analysis Snapshot, generated preview |
| Required basis | authoritative last-known state, invariant, repair plan과 post-check | current supported Source/canonical basis와 producer version |
| Allowed semantic change | 없음; user judgment/lifecycle을 발명하지 않음 | 없음; derived meaning만 재계산 |
| Failure result | prior safe state 유지 또는 `repair_required`; success로 추측 금지 | target capability `failed`/`degraded`; canonical은 유지 |
| User visibility | affected durable scope, risk, backup/restore가 아니라 new-product repair consequence와 outcome | deleted/rebuilt scope, progress, coverage, unavailable input과 outcome |

Canonical Context를 Derived State에서 rebuild하지 않는다. User Decision, correction,
supersession, forgetting과 conflict resolution은 repair algorithm이 자동 선택할 수 없는
domain operation이다. Conversely, rebuildable index corruption에 canonical migration이나
semantic repair를 요구하지 않는다.

이미 user-authorized canonical forgetting이 commit된 operation의 recovery는 새
forgetting 의미를 선택하는 semantic repair가 아니다. Content-minimal operation record는
target identity, authorization Source identity와 `prepared` → `canonical_committed` /
`repair_required` → `completed` 진행 상태만 보존한다. Reconciliation은 tombstone을
확인한 뒤 missing Candidate/managed Derived cleanup과 destructive residue post-check만
idempotently 수행한다. `completed`는 세 owner postcondition이 모두 검증된 뒤에만
기록하고, provider deletion outcome은 local completion state에 합치지 않는다.
Local Operations는 이 invariant에 한해 durable forgetting operation identity를 받는
explicit recovery를 제공한다. CLI의 safe next action은
bound repository에서 `volicord doctor repair --forgetting <OPERATION_ID>`이며,
repository resolution을 사용할 수 없는 source-independent recovery에서는
`--project <PROJECT_ID>`를 추가한다. stored target과 authorization Source를 사용해
missing owner cleanup/post-check만 reconcile한다. Caller가 새 user fact나
provider deletion success를 제공했다고 추론하지 않는다.

### Expiry maintenance recovery

`privacy cleanup` / MCP `expiry_cleanup` is bounded logical maintenance, with
separate Candidate and managed owner receipts. Store failure preserves committed
per-record cleanup; unknown removed identity sets are reported as unknown rather
than empty success. An independent owner may finish while the other is incomplete.
After process interruption, inspect lifecycle receipts and repeat the same bounded
operation; it neither restores content nor recreates canonical records. A completed
batch with remaining eligible records requires another batch. Physical sanitization
and provider erasure are outside this expiry receipt. Pure reads still withhold
expired bodies before any maintenance. Canonical forgetting repair remains separate.

### Selective annotation deletion recovery

The annotation deletion operation validates the complete exact selection and current
metadata fingerprint under the mutation lock before local mutation. Local removal
is transactional; physical SQLite sanitization is a later independent boundary.
A sanitization failure cannot become completed cleanup, even when bodies are already
logically unavailable. Replan the same persisted IDs and retry sanitization after
releasing readers. A process interrupted after commit returns no completion receipt;
inspection and that same retry remain available. Keep original deletion receipts.
Provider deletion is a separate explicitly requested step and outcome; a local-only
retry does not retry a remote effect, revoke opt-in, or overwrite its failed/unknown
receipt. The current production transport returns unsupported without remote effects.
No local failure or provider failure restores content or mutates canonical records.

## 6. Retry ownership

Retry에는 original operation identity, input/source version, idempotency/commit state,
attempt number와 prior outcome이 필요하다.

- Kernel은 canonical mutation retry와 duplicate prevention을 소유한다.
- Repository Intelligence adapter는 language/area analysis retry를 소유한다.
- Provider Boundary는 opt-in/scope를 재확인한 request retry를 소유한다.
- Projection owner는 current grounding basis의 render/generation retry를 소유한다.
- Portable Context owner는 import/export validation과 conflict result retry를 소유한다.
- Local Operations는 scheduling, cancellation과 observation을 조정하지만 lower owner의
  semantic retry safety를 추측하지 않는다.

Automatic retry는 bounded하고 같은 failure를 숨기지 않는다. User input, opt-in,
conflict judgment, unavailable resource 또는 unsupported version이 필요한 경우 반복
실행으로 해결하려 하지 않는다.

## 7. Process와 long-operation result

Analyzer, provider adapter, document renderer, export/import, rebuild, repair와 다른
long-running operation은 최소 다음 result contract를 가진다.

- exact operation identity와 requested scope
- start/end time과 monotonic `duration`
- independent `stdout` and `stderr` completeness, based on each stream's EOF and
  successful artifact storage. Stdin delivery and process outcome are separate.
- numeric `exit status` 또는 spawn failure
- signal/forced `termination` kind와 child cleanup outcome
- user/host `cancellation` request, observation time와 completion outcome
- configured `timeout`, timeout trigger와 실제 post-timeout process state
- `bounded progress`: phase/unit, completed/total 또는 total이 unknown이라는 사실,
  last update와 stalled/active state
- partial-result manifest, completed/failed/omitted units와 publication state
- retry owner, safe retry basis와 next action

Complete stdout/stderr는 maintained document나 canonical record에 무제한 저장한다는
뜻이 아니다. Full streams는 ignored managed operational artifact에 보존하고 UI/host에는
bounded preview, truncation count와 artifact reference를 제공할 수 있다. Secret/source
retention boundary는 그대로 적용한다.

Phase 8 candidate-bound CLI reviewer evidence는 이 private operational stream과 별도다. Raw
stream bytes는 ephemeral execution surface에서 exact byte count/SHA-256를 고정한 뒤 제거하고,
known private absolute path를 typed placeholder로 대체한 reviewer text와 별도 byte count/SHA-256,
changed state와 substitution count를 보존한다. Projection failure 또는 known-path 잔존은
observation publication을 fail closed하며 numeric exit, explicit termination, order와 duration을
failed collection으로 다시 쓰지 않는다.

Ordinary Checkpoint verification을 host가 이미 실행한 경우 durable Command Source에는
Source identity, bounded human-readable label, exact invocation의 SHA-256 fingerprint와
numeric exit/termination outcome만 남긴다. Exact invocation/raw argv는 fingerprint derivation
동안만 transient하며 long-operation artifact, canonical storage, portable bundle 또는
projection으로 복사하지 않는다. `not_run`은 execution fingerprint나 process outcome을
만들지 않고, caller가 digest를 asserted한 것만으로 observed execution을 만들 수 없다.

### Cancellation, timeout과 termination

시간 제한은 적용 단위와 목적을 함께 유지한다. 고정 fixture의 regression ceiling과
검증 client의 watchdog은 모든 Project의 latency SLA나 누적 사용 기간 상한이 아니다.
Local Work command는 호출자가 지정한 양수의 유한 monotonic deadline을 사용하며,
일률적인 300초 상한으로 더 긴 명시적 요청을 거부하지 않는다. Deadline 초과·취소·
실제 종료와 cleanup 결과는 계속 독립적으로 보존한다. 저장소·이력 증가에 따른 비용은
규모와 실행 환경을 기록해 별도로 평가하며, 실패 결과를 지우거나 작업 범위를 줄여
기존 성능 검사를 통과시키지 않는다.
Local command Source에서 UTC 종료 샘플이 시작 샘플보다 앞서면, 관측한 종료
시각과 단조 시계로 잰 실행 시간으로 구간을 계산한다. 원래 UTC 시작 샘플과 계산
근거를 같은 관측에 보존한다. 종료 상태와 실행 제한, 보존 기한은 별도로 유지한다.

- Cancellation intent와 process termination 완료는 별도 사실이다.
- Timeout은 종료 요청의 원인이며 actual exit/termination/child cleanup을 대신하지
  않는다.
- Forced termination 뒤 canonical commit 여부와 partial publication을 owner가 확인한다.
- Child cleanup failure를 operation completion으로 숨기지 않는다.
- 자식 종료와 stdout/stderr의 EOF를 확인한 뒤에도 프로세스 그룹이 사라졌는지 남은 정리 기한까지 확인한다.
- 부모가 0을 반환해도 남은 그룹에 종료 신호를 전달했다면 강제 정리 결과를 별도로 표시한다.
  강제 정리가 확인된 실행은 부모의 정상 종료 코드를 보존하며 전체 실행 성공은 미확정으로 처리한다.
- Cancellation 전에 safely committed independent units가 있으면 manifest에 보존하되
  aggregate complete success로 표시하지 않는다.

현재 `openai-codex` background provider subprocess도 이 process observation primitive를
사용한다. Login-status preflight와 source-bearing execution은 서로 다른 observed child
operation이고, preflight unavailable은 source execution을 만들지 않는다. Source-bearing
execution의 timeout은 provider `timed_out`, cancellation은 `cancelled`, nonzero exit·stream
observation failure·invalid structured response는 `provider_failed`로 보존한다. Partial과
stale provider response는 process success와 별개의 normalized semantic outcome이다. Complete
stdout/stderr, final raw response와 schema는 private ephemeral artifact에서 bounded parse 후
제거하고, durable provider request에는 exit/termination/cleanup/stream byte count/duration의
content-free summary만 남긴다.

### Bounded progress와 partial result

Progress는 heartbeat만으로 success를 뜻하지 않는다. Total work를 모르면 percentage를
만들지 않고 current phase/unit과 unknown total을 표시한다. Partial result는 owning
subsystem이 independently valid하다고 판정한 unit만 publish하며 coverage와 missing
scope를 함께 제공한다.

## 8. Technology deferral

Process group/session, signal strategy, pipe capture, filesystem publication, lock,
transaction, journal, timeout primitive, child-tree cleanup과 repair implementation은 V10이
비교·검증한 뒤 선택한다. 이 문서는 process crate, database, API, command 또는 daemon
topology를 정하지 않는다.

기존 process/filesystem code는 V10의 `adopt_as_new_primitive`,
`reimplement_from_behavior`, `reference_only`, `reject` 판정과 새 responsibility test를
거치기 전 production implementation 이름으로 사용하지 않는다.

## 9. Validation hooks

### V08 — Linux install과 Codex integration

V08은 clean Linux/Codex journey에서 startup, health, adapter lifecycle, connection
failure/degradation, process cleanup, locale rendering과 unsupported/failed user-visible
result를 검증한다. Guarded request/response를 current host가 운반하고 host가 elicitation할
수 없을 때 local viewer/CLI fallback이 같은 identity/revision/Source contract를 유지하는
성질도 검증한다. Install/reinstall failure가 canonical user data를 조용히 삭제하지
않고 legacy runtime 접근으로 복구하지 않는 성질도 확인한다.

### V10 — Process/filesystem primitives

V10은 complete stdout/stderr, exit/termination, duration, cancellation, timeout, bounded
progress, child cleanup, partial publication, atomicity, corruption/repair/rebuild와 retry
ownership을 fault injection으로 검증한다. 구체적인 primitive 선택은 이 evidence 뒤에
이뤄지며 legacy workflow type이나 Wave 1 prototype을 production 이름으로 승격하지
않는다.

### V11 — Combined recovery journey

V11은 세 repository에서 analyzer/provider/index/source/process failure, canonical
transaction fault, bundle conflict, document/Recall projection failure와 unsupported
newer format을 결합해 다음을 확인한다.

- canonical mutation과 projection result 분리
- unaffected capability와 independent success 보존
- state matrix의 read/write/user visibility/retry/rebuild consequence
- restart 뒤 committed-state recovery와 duplicate prevention
- repair/rebuild 후 provenance, coverage와 user correction 유지
- long-operation result와 forced-termination child cleanup
- Guarded missing/denied/stale/expired/mismatched/reused rejection, no-dispatch-before-valid
  confirmation, exact operation outcome과 indeterminate no-silent-retry behavior
- Candidate Inspection failure가 promotion/deletion/retention/disposition mutation으로
  전파되지 않는 성질

Qualification aggregates cannot erase failed, skipped, partial, unsupported, or
environment-blocked required leaves. Final command process outcomes and V11 step
statuses/counts remain authoritative; contradictory aggregate success or readiness
is rejected by the maintained validator and gate consumers. A successful Codex
process exit alone cannot establish tool success: the bounded authenticated health
probe must supply structured completed-call and healthy exact-Project evidence.

Official qualification treats candidate/Final identity drift as a blocking failure.
The exact clean candidate must continue through Final, V11 and archive publication;
a parent-issued same-gate Final binding is required independently at V11 preflight
and run boundaries. Failed continuity preserves observations but cannot publish
readiness, reuse ancestor evidence, or be waived for validation-only changes.

## 10. Non-goals

이 문서는 database, transaction engine, process supervisor, signal/tree cleanup library,
filesystem atomicity primitive, retry count/backoff, timeout value, CLI/API와 repair command
catalog를 선택하지 않는다. Legacy recovery, migration, dual-runtime fallback과 parallel
production implementation은 recovery path가 아니다.

### Observational MCP lifecycle recovery

Candidate MCP registration is separate from connection and canonical success.
Startup publication failure leaves the Product usable with a fixed stderr diagnostic;
EOF records stopped state, restart establishes a new instance, and abrupt termination
can leave a registration that the external observer marks gone. PID reuse/executable
mismatch reject subsequent samples. Observer failure preserves earlier samples as
failed measurement; zero samples never imply zero consumption. Attachment, sampling
limits/gaps and teardown are inspectable through the maintained
[observer interface](../../validation/dogfood/resource-observation.md).

### Live display observation failure

Unavailable Linux executable/process binding or render identity leaves the normal
Viewer read usable with a fixed observation-unavailable marker. The supporting
capture then fails rather than inventing candidate/display binding. Browser capture
checks actual DOM, URL and geometry stability, preserves complete process streams
and exit/timeout details, and disconnects from the existing browser. A failed capture
cannot supply a human observation context. Observation artifact cleanup never
retries a canonical mutation, grants trust or closes an external browser/MCP.

Per-Runtime operational coverage is separate from process termination. Operator-known
not-yet-launched Homes may be armed/waiting; undeclared absence is unknown, and an
explicit active expectation with no sampleable candidate remains incomplete. Positive
registration/RSS, Product EOF stop, uncertain disappearance, identity rejection and
observer interruption remain distinct facts. Stop does not close an expected active
window or erase earlier gaps/samples. Current validators recompute completeness from
retained per-Runtime tick facts, not an operator's verdict. Sequential observation does
not count independently known waiting Homes as lost data, and zero samples never qualify
as measured. These declarations carry no canonical or host-trust authority.

Explicit local analysis records a bounded operation receipt after success or failure;
a failed newest attempt can coexist with a retained prior Analysis Snapshot. Read-side
status retains the prior snapshot's actual coverage/freshness rather than presenting
it as the failed attempt's successful result. Receipt publication failure is itself
an operation-observation failure; it does not roll back published analysis or claim
canonical work failed. If analysis and receipt recording both fail, the analysis
error and its source chain remain primary and the receipt failure is separately
inspectable. If analysis was published, the failed response retains its operation
and snapshot identities and completed/partial state; it never implies the published
result is absent. CLI/MCP expose only these closed identities/states and an explicit
receipt-unavailable diagnostic, not the storage error chain. Inspect stored analysis
before retrying after a receipt failure. In both CLI output modes the human recovery
line selects the actual Runtime Home, Project, and published snapshot for the
read-only evidence command. The machine diagnostic keeps its existing fields and
the failed attempt still exits nonzero with empty stdout. Missing/corrupt/non-current receipts cannot
prove a latest attempt. The safe action remains explicit `volicord analyze` after restoring the
reported repository/analyzer prerequisite, or `volicord doctor repair` for unreadable
stored analysis. Ordinary reading performs neither action.

In the receipt diagnostic, `primary_failed` reports whether analysis itself
returned an error. `published_analysis_snapshot` identifies an independently
readable published result when present. `published_operation_state` reports the
published analysis operation's state before the receipt write failed. A `partial`
state alone supplies neither the snapshot's identity nor the cause of partial
coverage or of the receipt failure.

### Exact retained evidence read failure

Complete MCP consumption also has `explanation_read` publication pages. A
continuation fingerprint binds the entire compact document and managed publication
identity, not merely its prefix. Missing/foreign tokens, replacement and publication
authority loss reject before returning a suffix. Ordinary body expiry updates
per-range availability without changing publication continuation. There is no historical fallback,
successful incomplete document or assumption that a paragraph fits one chunk.
An oversized Repository MCP result for a current, identifiable publication returns
the first exact publication page with `read_status: publication_page`, the measured
result size and limit, and a fingerprint-bound continuation when more bytes remain.
The page is a chunk of the original compact document. It must be reassembled before
reading the full article. If the publication changes between selection and first-page
read, return a failure without the page. Oversized results without a current
publication still refuse intact and provide scoped inspection guidance. Reading an
already retained article requires no preparation, generation, Source retention or
transmission.

Repeated Guarded confirmation for an already answered exact request revision is
refused under the Local Operations mutation lock before recording a user Source.
The original response and canonical basis remain unchanged for either repeated
confirmation or denial. HTTP, CLI and MCP share this check; rejection neither
dispatches an effect nor creates a new canonical audit event.

Canonical inspection in Operations uses the maintained read-only Store connection,
including its existing bounded reader contention policy. Concurrent document and
selected-citation readers must not use zero-wait writer initialization and mistake
transient SQLite WAL recovery contention for corrupt canonical data or changed
Source support. This changes no mutation lock, writer policy, authority, revision,
retention, schema or read-time regeneration behavior. Actual corrupt/unavailable
stores and lifecycle/scope mismatches still withhold dependent content.

Forgetting-barrier inspection likewise opens only an existing read-only database,
with a five-second bounded reader wait, and never runs writer durability/schema
initialization. A missing or malformed store fails closed; an ordinary read does
not create it. Reads observe committed barriers while a writer is active. Mutating
forgetting operations retain their zero-wait writer and exclusive mutation lock.
A real multi-process Reader audit exposed this second writer-initialization race
as `cannot configure forgetting store` / SQLite `DatabaseBusy`; healthy document
reads could otherwise temporarily lose their current explanation and Source links.

Evidence-detail `state: partial|complete` measures transport progress through a
retained serialized field. `metadata.retained_state` independently reports
retained, partially retained, withheld, unavailable, not retained or policy
withheld material; Source availability/freshness is never upgraded by completing
transport. Deleted Source witnesses preserve their unavailable use/position/count
alongside surviving canonical facts. An absent optional field differs from a
non-retained historical body, an unavailable revision and a policy-withheld body.

Changed field/source/privacy fingerprints reject continuation. Invalid offsets,
selectors or Work associations and failed/corrupt/incompatible store reads fail
explicitly; no path retries generation, mutates source state, falls back to current
content for an old revision, or returns empty success. Safe retry is a new exact
inspection using currently retained identities and explicit state. Original Recall,
projection excerpt and source omissions remain separate from detail transport byte
counts, including after persistence and Host readback.

Bounded Work Source capture rejects unsafe paths, unavailable inventory hashes,
changed bytes and missing before-state before publishing a file observation.
A body-store failure after canonical Source commit reports the exact surviving
Source and unavailable body; it issues no retention receipt and cannot claim
cross-store atomic success. Failed/spawnless execution supplies no fabricated
command Source. Raw stream cleanup failure prevents a retention receipt.
Fresh observation is explicit and distinct from recovery of historical bytes.
Snapshot-stale copies carry historical-only meaning; invalidated, expired,
deleted, corrected-Work or forbidden Source content cannot supply body readback.
An expired before-body does not erase independently permitted after-bytes; the pair
remains historical and cannot supply new authoring without adequate current evidence.

### Explicit host explanation failure

Malformed explicit authoring input remains a non-writing failure. CLI includes
at most 512 escaped characters of the input decoder's cause alongside
the input context, including supported enum names for an unknown role/kind.
This diagnostic is confined to caller-supplied draft/realization decoding;
underlying storage/provider error chains do not gain disclosure authority. MCP
keeps its existing schema-path/allowed-value diagnostics before decoding.
Correction requires a valid current preparation and the existing Source checks,
not an implicit alias, rewritten prior publication or automatic retry.

MCP generation preparation is `awaiting_host_interpretation`; missing host
capability/authority is scoped incomplete generation, with canonical read-only facts
usable. No fallback is labeled completed prose. Request expiry/restart or denied
Source retrieval requires explicit new generation or corrected scope; no model retry
is scheduled. Invalid/stale citation, Work, repository or edited-claim bindings reject
recording before managed insertion and preserve earlier valid records. Current
reading/publication keeps intact admitted prose after ordinary body expiry,
body corruption/unavailability or repository change. Each range has a precise
body-free failure state. Publication corruption and explicit deletion/withholding
still block all dependent meaning. Diagnostics name the affected dependency
and explicit observe/prepare/generate recovery. Existing managed cleanup owns deletion
and incomplete sanitation retry; local deletion never claims host/provider deletion.

Bounded file excerpt capture also rejects oversized verification scope, malformed
UTF-8 anywhere in the verified file, split character boundaries, empty/reversed
or out-of-file byte ranges and incompatible before-state intervals. No Source is
published for these failures. Corrupt excerpt bytes, hashes, counts or absolute
coordinates cannot pass the canonical File Source binding on retrieval. A later
filesystem version never repairs a historical excerpt. Expiry, deletion, corrected
Work revisions, unavailable Sources and the canonical forgetting read barrier apply
to excerpts and their dependent explanations through the existing lifecycle.

### Repository explanation failure and recovery

Missing/foreign/stale Analysis Snapshots and redirected/unavailable local bindings
prevent current repository preparation, observation or publication. Missing,
expired/corrupt repository Source copies cannot supply body bytes; retained prose
has independent readability. Explicit deletion/withholding still blocks dependent meaning;
no ordinary read repairs them from current files. Unsupported retained formats have
explicit current preparation/recording recovery. Failed record admission leaves
earlier valid content unchanged. Source capture may publish a canonical identity
before a body-store failure; that failure reports the surviving identity and body
unavailability without a success receipt. Model generation, retained recording,
structural validation and user comprehension remain separate observations.

Repository explanation preparation and cited-file publication require verified
analysis metadata/inventory, exact included file hashes and current repository
identity. An unrelated unavailable/corrupt analysis graph does not erase permitted
Source reading; this path explicitly establishes no graph integrity. Exact full
analysis evidence still reports that graph failure. Corrupt/unavailable metadata,
changed repository, expired/deleted Source or binding mismatch fail closed. Bulk
scope lists are excluded with counts/hashes and an exact analysis evidence command;
over-budget scope metadata still rejects before authoring without ceiling changes.

Selected live citation reads fail closed when publication authority/identity or the
selected exact range is unavailable, including a split UTF-8 offset. Ordinary
repository change and other expired ranges do not deny a permitted historical range. The HTTP response contains no Source bytes; the evidence pane removes its
previously displayed code and keeps the exact claim/return target with an unavailable
notice. Reopening a current permitted explanation is read recovery, never automatic
observation, retention renewal, generation or a fallback to another realization.
Offline clipping remains an explicit inclusion limit rather than a promise of live
retrieval. Source/claim hashes continue to establish binding rather than entailment.

Independent Work verification reads preserve canonical reports and Command Source
outcomes when retained observation metadata is unavailable. They never infer test
assertions, environment, intended test IDs, comparable retest or recovery from prose.
Typed observation unavailability does not erase the original report. Viewer snapshot
publication rejects changed/expired/deleted execution-copy dependencies under the
mutation lock, independently of article validity. Re-render is explicit recovery;
reads never reacquire bodies or invoke a host/model.

Command observation v4 reads additionally validate the immutable artifact Source
hash and original expiry. Mutating streams, provenance, operation identity or
retention cannot establish a fresh execution. Missing/forgotten integrity Source
withholds the copy; canonical Command outcome remains historical. Earlier copy
formats are Unsupported with explicit new-observation recovery, never conversion.

Scoped check admission fails without mutation on wrong Project/Work/revision,
unavailable/corrupt/expired/deleted command copy, absent sealed declaration, invalid
assertion coordinates/hash, contradictory passed process state or invalid prior
Checkpoint/run. Missing assertion becomes explicit Partial only when requested.
A target changed during execution remains recorded with unstable target and cannot
support comparability. Failed spawn retains the operational failure and yields no
fabricated command observation or Checkpoint. Fresh explicitly authorized execution
is a different attempt. Canonical scoped evidence survives stdout expiry/deletion;
readers distinguish that original report from unavailable current output.

Scoped command capture fingerprints are checked by canonical admission and portable
semantic validation. Same invocation, later successful output or rehashed envelope
metadata cannot substitute another execution or changed Work/target basis. A mismatch
rejects the transaction/import, preserving earlier canonical state. Disposable body
loss cannot remove the Source capture seal or establish new assertion evidence.

### Canonical structured-value allocation admission

Canonical list/byte-length headers must fit the retained encoded input before a
reader reserves memory from them. Source identity lists additionally require the
complete fixed-width identity payload. Impossible/truncated counts are corrupt
state, not an empty list, a retry or an allocation request. This is current-format
read validation; it introduces no schema version, repair write or compatibility
path. Local inspection preserves its bounded dependency-failure HTTP response.

A repository explanation may reuse its complete freshly verified comparison only
within one read/render/publication operation. The internal basis is not serialized
or retained, and cannot survive an error, later request, expiry or forgetting.
Shared code payload aliases retain distinct claim/return identities; unavailable
live Source reads remove shared and fetched code, never restore it from an alias.
Atomic export recomputes its own read basis under publication validation rather
than treating render-time success as current authority.

### Retained-reading recovery boundary — accepted 2026-10-27

Unsupported or corrupt retained explanations require no deletion as a prerequisite
to explicit replacement. Keep original artifacts for inspection; the existing
CLI/MCP preparation, host authorship/composition and recording path can admit a
new publication from permitted evidence. An unavailable evidence body is not
recovered by that instruction. The read-only Viewer offers no regeneration or
cleanup control; exports describe their export-time availability. Withheld/deleted
content is never restored by finishing cleanup. Independent records and valid
name/summary scopes remain usable within their own authority.

The retained-reading policy in the Projection and Privacy owners supersedes prior
blanket withholding on ordinary expiry/change. Safe read recovery needs no new
capture/authoring and never resurrects erased bodies. Source bodies are resolved
independently; typed publication failures still remove cached prose/diagrams and
alternatives. Expired/corrupt range errors carry readable-publication scope so
consumers remove only affected code. New exports compare captured range availability
before writing; a changed body permission requires re-render, with no partial file.
New authoring retains the complete current-evidence admission checks. Independent
publication deadlines, latest-record replacement, canonical correction/forgetting,
foreign selectors, corrupted publication and access withdrawal remain negative cases.

### Ordinary production interruption

Explicit host `produce` persists exact-scope intent before awaiting authorship.
`fail` retains the observed bounded failure category, while previous independently
valid publication and ordinary Work remain usable. Composition/admission failures
return their existing errors without secretly persisting or retrying. The host may
correct the current request or explicitly report failure. Read-only `status` exposes
remaining work; after host restart it reports resume required rather than pretending
a live request survived. Explicit produce retries current preparation and requires
new request-local Source reads. Superseded intents reject admission under the same
mutation lock; no background retry, automatic capture or lifetime renewal exists.


### Initial Viewer delivery

A top-level live document can send its identity-only loading frame before the full
read completes. The opening tags and requested-language metadata are shared with
the complete document. Both deliveries use the same reader content and observation
binding, which the renderer supplies directly to the transport. Authority, query
and missing-identity failures keep their ordinary HTTP status before any frame
is sent. A later read failure cannot revise already-sent
HTTP headers: it completes with an explicit error body and a completion marker
carrying the read status, never a successful article. The completed error retains
the Project navigation from the identity read and a native reload link for the
requested view. The first frame keeps a reload link while the body is pending
and if it ends before completion. With script, it reloads the exact URL. The
fallback directs readers to browser reload until the exact reload handler is
installed. Enhanced navigation announces the completion marker's outcome and
offers a scripted retry after a read failure or an interrupted body.
API/fetch reads and guarded actions retain complete
response status behavior. Disconnects stop writing; reads do not create records,
Source captures, retention renewal or background retries.


An enhanced same-scope catalogue query failure replaces only the results with its
explicit error/retry surface. Search, filters and ordering remain usable, including
a new query while a previous one is pending or failed. Retries still perform the
authoritative GET and all current binding checks. No stale rows or count can be
shown as the new query's result, and late/aborted reads cannot overwrite a later
selection. A Project/language/destination change retains full-page recovery.
