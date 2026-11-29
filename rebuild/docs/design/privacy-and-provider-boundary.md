# Privacy와 provider 경계 계약

- 상태: active specialized architecture owner
- 소유 범위: local processing, current-host interactive source access,
  background semantic-provider authority, Project opt-in, inspectable transmission,
  Candidate collection opt-out/retention, revoke와 managed deletion boundary
- 상위 architecture 기준: [논리 아키텍처](architecture.md)
- core domain 기준: [핵심 도메인 모델](domain-model.md)
- analysis 기준: [Repository Intelligence 계약](repository-intelligence.md)
- validation 기준: [기술 검증 계획 V07·V11](validation-plan.md)
- 비소유 범위: provider/model 선택, general authorization architecture, network/process
  topology, secret detector 구현, portable bundle format과 cross-subsystem recovery matrix

이 문서는 source access가 가능하다는 사실과 background transmission consent를
분리한다. Privacy setting은 provider 사용을 강제하는 동의 절차가 아니며,
local-only operation은 정상적인 first-class product mode다.

## 1. 세 authority boundary

다음 세 boundary는 서로 다른 authority와 provenance를 사용한다.

| Boundary | Authority | 허용되는 기본 scope | 필수 provenance |
|---|---|---|---|
| `local_structural_processing` | 사용자가 연결한 local Project와 local operation intent | repository inventory, local structural/ecosystem analysis, canonical operation | local observer/analyzer, Repository/Analysis Snapshot, source scope, operation time와 diagnostics |
| `interactive_current_host_access` | 현재 active host interaction에서 사용자가 요청한 작업과 host가 이미 부여받은 source access | 그 interaction을 위한 bounded read, explanation과 agent-assisted interpretation | host/session, current request, accessed Source/snapshot, purpose, agent/model identity와 generated time |
| `background_semantic_provider_processing` | 별도의 explicit Project-scoped opt-in과 현재 유효한 transmission scope | inspectable scope 안의 background/batch semantic request만 | opt-in basis, provider/model, purpose, transmitted source manifest, exclusions, filtering, retention와 request/result outcome |

Local Project binding은 interactive host authority가 아니고, host가 source를 읽을 수
있다는 사실은 background provider opt-in이 아니다. 이전 interactive request,
다른 Project의 opt-in, provider credential 존재나 일반 privacy notice를 background
authority로 재사용하지 않는다.

Codex repository authorization은 그 repository에서 local Volicord MCP와 activation
context를 노출할 host-integration authority일 뿐 background provider opt-in이 아니다.
Binary/runtime install, 다른 repository의 authorization, Codex project trust 또는
SessionStart 실행을 source transmission consent로 재사용하지 않는다. Authorization
hook 자체는 Runtime Home, canonical Project data와 repository content를 읽지 않는다.

Adapter와 Local Operations는 authority kind를 손실 없이 전달한다. Repository
Intelligence만 Optional Semantic Provider Boundary를 통해 background analysis를
요청하며 provider result는 canonical write authority나 user provenance를 얻지 않는다.

## 2. Local structural processing

다음 처리는 local boundary 안에서 작동한다.

- Canonical Context의 create/read/correct/supersede/forget operation
- repository inventory와 language/source boundary observation
- 설치된 local analyzer로 가능한 structural과 ecosystem analysis
- local Source navigation, capability/coverage/freshness reporting
- local Derived State의 build, invalidate, delete와 rebuild

Local structural processing에는 외부 provider 전송이 필요하지 않다. Local analyzer가
child process이거나 별도 process라는 배치 선택은 authority를 background external
processing으로 바꾸지 않지만, 외부 endpoint로 source를 보내는 순간 background
provider boundary를 따라야 한다.

## 3. Interactive current-host source access

첫 공식 host가 현재 interaction에 대해 source access를 이미 가지고 있고 사용자가
repository 설명이나 작업을 요청한 경우, host는 그 권한 범위 안에서 source를 읽고
`agent_assisted` explanation을 만들 수 있다.

Interactive access는 다음 조건을 가진다.

- 현재 host, session과 user request에 bound된다.
- access한 Source, Repository Snapshot, purpose와 generated interpretation provenance를
  확인할 수 있다.
- host가 읽지 않았거나 access할 수 없는 scope를 covered로 주장하지 않는다.
- interactive output을 background corpus, persistent annotation 또는 provider retention
  동의로 일반화하지 않는다.
- host/model 동작의 외부성은 background provider opt-in을 대신하지 않는다. 제품은
  두 authority를 user-visible하게 구분한다.

Active-host realization의 exact model/author identity를 independent source로 검증할 수
없으면 unknown 또는 explicitly self-reported로 기록한다. Session environment identifier는
bounded correlation일 뿐 exact model/authorship attestation이 아니다. Campaign preparation의
candidate HEAD와 local MCP executable hash를 verified binding으로 보존해도 host/model에
그 verification authority를 전이하지 않는다. 이를 확인하려고 credential이나 auth file을 읽지 않는다.
Codex host가 bounded rollout의 maintained `session_meta`와 `turn_context`에서 exact source,
originator, session과 model을 제공하면 recorder는 raw bytes/hash와 일관성을 확인한 뒤
`runtime_observed`로 기록할 수 있다. 이는 임의 self-report보다 강한 host-recorded
observation이지만 realization authorship attestation이나 `verified` identity는 아니다.
Runtime observation과 충돌하는 덜 구체적 self-report는 stronger identity로 승격하지 않으며,
exact identity가 없으면 계속 `unknown`을 허용한다. Model 이름은 allowlist로 qualification하지 않는다.

Naturalistic Codex capture는 CLI와 VS Code extension에 같은 integrity contract를 적용한다.
`source`, `originator`, client/CLI version, thread/source metadata, provider/model,
session과 cwd는 immutable raw bytes 안에 그대로 보존한다. Bounded projection도 observed
value를 바꾸지 않는다. UI surface는 independent evidence가 없으면 `unknown`이며 source나
originator 문자열에서 UI/authorship를 추론하지 않는다. 이 local evidence contract는
background transmission consent를 부여하지 않으며 현재 non-Codex capture support는 없다.

Host가 제공하지 않는 권한을 Volicord가 발명하지 않는다. Current-host interaction의
구체적 UI나 wire representation은 이 문서의 계약이 아니다.

### Explicit local explanation retention

An explicit active-host reader review is managed Derived metadata, independent of
canonical user judgment and Human acceptance. Its exact production/realization
binding, bounded rationale and unit references retain the prepared canonical and
actual cited Source dependencies. Recording it reads permitted Sources only; it
does not collect bodies, renew Source/publication deadlines, grant transmission or
dispatch a model. Forgetting/deletion barriers apply before selecting its content.

Explanation and exact Source readers may inspect complete managed dependency
metadata without loading retained bodies or provider request/authority history.
This is a purpose-specific read view, not general privacy inspection. It preserves
insertion order, links, independent deadlines, deletion and pending canonical
forgetting barriers. After selection, an exact managed identity supplies the body;
a metadata change during publication selection rejects the read. No older-record
fallback, retention renewal or persistent authority cache is introduced. Full
privacy inspection and explicit historical inspection retain their own contracts.

The active host may explicitly prepare canonical Work or Decision evidence and submit its
interpretation through `work explain record`, `decision explain record`, or MCP
`work_explanation` generate → scoped read_source → record. This operation expresses local
retention intent for that Project/subject/language only; it grants no background
generation or transmission consent. Preparation reads recorded Source observations,
never an arbitrary filesystem path or credential. Read/navigation/export perform
no host or provider invocation. Missing host access or generation authority remains
a blocker; local preparation does not supply it.

Canonical explanation preparation does not represent the complete current host
authorization state. Missing provider-approval evidence in a plan means unknown in
that plan, not that authorization was denied or absent. Execution still requires
actual current host authority; neither generated prose nor a task-file instruction
can supply user consent. Preparation instructions preserve this distinction without
creating a canonical consent record or claiming to authenticate host authorization.

The existing managed CachedSummary store retains disposable prose plus exact
evidence identities/revisions/fields, Source snapshot/status and host/session,
nullable agent/model, recording time and self-reported identity status. Original
evidence content is not duplicated in the retained envelope. Canonical links include
every used record and Source, so correction invalidation and forget read barriers
apply. Explicit subject explanation deletion removes all retained languages/history and sanitizes
the local SQLite content/WAL through existing managed cleanup. Failed sanitization
reports incomplete cleanup and supports explicit retry; local success certifies
neither host memory nor provider-side deletion. No remote request was introduced.

Managed Derived `content` is bounded separately from short text metadata: nonempty,
NUL-free content bodies have an inclusive 147,456 UTF-8 byte limit. Purpose,
retention basis and other existing short fields retain their 16,384-byte limits;
ephemeral background Source body limits are independent. Managed content admission rejects oversized bodies with safe measured/allowed sizes.
Inspection/get preserve accepted complete content without imposing the short-field
limit or interpreting explanation JSON; its producer's decoder enforces the same
147,456-byte read bound and withholds oversized/corrupt prose. Metadata inspection
and deletion remain available for corrupt disposable content. An
invalid draft is rejected before ID/time allocation or SQL insertion and cannot
replace an earlier record. The explanation producer owns its preparation reserve
and compact realization limits in [Projection](projections-and-documents.md#explanation-byte-contract).
Source-cited explanation recording also retains exact range/claim hashes and
Source snapshot identities, without duplicating raw file/stream bytes. Existing
managed links cover the cited file/command and repository Sources plus explicit
before Sources. Ordinary body expiry does not expire the admitted explanation.
Reading/publication rechecks local permission so explicit deletion or withdrawal
cannot leave dependent prose readable. Explanation deletion still sanitizes all languages
and history through the existing managed cleanup; failed regeneration does not
replace a prior valid output. Generated output identities remain their distinct
managed records, generation timestamp and exact retained realization, never a
human acceptance. No second store, privacy schema change or new remote effect is introduced.

Managed inspection preserves local committed insertion order. Explanation readers
and publication choose the latest matching record from that same order, rather
than breaking UTC ties with random IDs. Original timestamps remain unchanged;
this local disposable ordering is not canonical chronology or portable identity.
Deleted explanation metadata and pending-forgetting withheld metadata remain
distinct from a missing recording, and neither state grants content access.

## 4. Background provider opt-in

Background 또는 batch semantic-provider processing은 기본적으로 꺼져 있고 다음
조건을 모두 만족할 때만 Project 안에서 활성화된다.

- explicit Project identity
- provider와 model identity
- 구체적인 analysis purpose
- 포함할 repository/source scope
- exclusions와 secret filtering policy
- retention policy와 예정된 deletion/revoke behavior
- opt-in의 current state와 user intent provenance

Opt-in은 Project-scoped다. 한 Project의 동의를 다른 Project, clone identity 또는
unrelated source에 적용하지 않는다. Source scope를 넓히거나 provider/model/purpose,
exclusion, filtering 또는 retention meaning을 material하게 바꾸는 경우 기존 동의로
조용히 처리하지 않고 inspectable update가 필요하다.

`enabled` 상태만으로 request가 허용되는 것은 아니다. 각 background request는
opt-in과 scope가 현재 유효한지 확인하고 transmitted source manifest를 남겨야 한다.
Revoke 뒤의 새 invocation은 차단한다.

첫 replacement qualification은 mock/stub과 truthful failure/degradation만으로 완료하지
않고 current production background semantic-provider path의 실제 성공을 최소 한 번
검증한다. 이 성공은 설정된 production dispatcher/transport가 실제 provider를
호출하고 authorized Source manifest에 반환 result가 연결되며 provenance,
coverage, retention와 outcome이 inspection된 경우다. 특정 provider, model 또는
transport technology를 제품 계약으로 고정하지 않는다.

Technical network availability, credential/authentication, sandbox permission과 ordinary host
access는 source transmission authorization이 아니다. Qualification invocation은 해당
Project opt-in에 더해 exact provider/purpose/Source scope의 별도 source-transmission
authorization을 요구한다. 이 authorization이 없으면 production success check는
`authorization_blocked`/`not_run`으로 남고 local-only journey나 truthful provider
degradation 결과를 실제 transmission success로 대체하지 않는다.

### Current Linux/Codex production provider realization

첫 supported production adapter의 inspectable identity는 `openai-codex`이며 model은
Project opt-in과 exact request에 기록된 explicit Codex model string이다. Transport는 설치된
authenticated Codex CLI의 bounded non-interactive `codex exec`를 재사용한다. Credential은
Codex가 소유하며 Volicord는 token, auth file 또는 credential fingerprint를 읽거나 복사하거나
저장하지 않는다. Source payload는 privacy filtering과 Guarded confirmation을 통과한 뒤에만
stdin으로 전달되고 argv, repository file, portable context 또는 maintained evidence에는 넣지
않는다. Provider response는 schema-bounded annotation으로 normalize하며 transmitted manifest에
없는 Source locator를 참조하면 request 전체를 `provider_failed`로 reject한다.

Codex executable 또는 login이 unavailable이면 payload subprocess는 시작하지 않고
`provider_unavailable`로 남긴다. Timeout, cancellation, nonzero/invalid response failure,
partial과 stale은 distinct outcome이며 local canonical/structural capability에는 전파하지
않는다. Codex CLI transport는 provider-side deletion operation을 expose하지 않으므로 local
annotation deletion과 별개로 `unsupported`를 보고한다. Provider의 service-side retention이나
deletion을 Codex login 또는 local artifact cleanup에서 추론하지 않는다.

## 5. Inspectable provider state

사용자는 Project마다 최소 다음 상태를 확인할 수 있어야 한다.

- opt-in: never enabled, enabled, disabled 또는 revoked인지
- provider와 model identity
- purpose와 requested capability
- allowed source scope와 실제 transmitted Source manifest
- excluded path, file class, binary/vendor/generated policy
- secret-like content filtering policy와 filter outcome
- request time, result state와 provider diagnostics
- provider-side/local retention expectation과 known limit
- annotation retention state와 deletion request/result
- local derived cache의 존재와 deletion/rebuild state

`excluded`, `filtered`, `not_transmitted`, `transmitted`, `provider_unavailable`와
`provider_failed`를 구분한다. Secret filtering은 완전한 secret absence 보증으로
표현하지 않으며 known blind spot과 user-visible consequence를 제공한다.

Provider가 자체 retention/deletion을 보증할 수 없는 경우 그 한계를 opt-in 전과
deletion 결과에 표시한다. Local deletion 성공을 provider-side deletion 성공으로
위조하지 않는다.

## 6. Local-only normal mode

Semantic provider가 설정되지 않았거나 disabled, revoked, unavailable 또는 failed여도
다음 capability는 정상적으로 유지된다.

- Project와 canonical `Source`, `Question`, `Decision`, `Context Item`, `Checkpoint`
  inspect와 허용된 mutation
- 모든 text repository의 `inventory`
- 설치된 local adapter가 지원하는 `structural`과 `ecosystem` analysis
- current host가 허용하는 bounded `agent_assisted` explanation
- Inquiry, user Decision, Checkpoint와 bounded read-only Recall
- capability, coverage, freshness, unsupported와 failure reporting
- derived index/cache 삭제와 local rebuild
- provider result 없이 가능한 projection과 generated document
- current Viewer projection의 user-specified local read-only HTML snapshot 생성

Provider-backed `semantic` 또는 annotation이 없다는 사실은 해당 capability에
`unavailable` 또는 상황에 맞는 state로 표시한다. Project 전체나 canonical journey를
failure로 표현하지 않는다. Local-only mode를 기능 사용 전의 trial/degraded consent
screen처럼 취급하지 않는다.

Local Viewer snapshot 생성은 local read/projection/publication operation이다. 이 operation은
background provider opt-in을 만들거나 artifact를 upload/transmit하지 않는다. 생성된 파일을
다른 사람 또는 external service와 공유하는 행위는 별도의 user-controlled effect이며 snapshot
command의 authority나 결과에서 추론하지 않는다.

### Maintained collection operations

CLI `privacy collection inspect|disable|enable` and MCP `candidate_collection`
(`inspect|disable|enable`) expose Project-scoped automatic collection policy. Optional
`session`, `source_operation` (CLI `--source-operation`) and `candidate_kind` (CLI
`--kind`) are exact conjunctive filters; omitted filters match any value. Mutation
requires a nonempty explicit intent `basis` (CLI `--basis`). Project existence and
supported nonempty filters are validated before policy persistence under the runtime
mutation lock. Inspection includes enabled and disabled policies and effective times,
even if no Candidate exists. Enable changes only the exact selected policy; another
matching opt-out still blocks automatic collection. Explicit user-directed collection
is independent. Existing Candidate revisions, visibility, lifecycle and recorded
policy-at-collection evidence are unchanged. No durable format change is needed.

### Candidate collection opt-out and retention contract

Privacy and Provider Boundary는 automatic Candidate collection의 scope별 opt-out과
retention policy 책임을 소유한다. User는 최소 Project, session, source/operation area
또는 지원되는 Candidate kind처럼 inspectable한 selected scope에 대해 collection을
끌 수 있다. 구체적인 UI나 storage field는 이 계약이 정하지 않는다.

| Concern | Required behavior |
|---|---|
| `scope_opt_out` | effective 시점부터 selected scope의 새 automatic Candidate collection을 중단 |
| `existing_candidate_visibility` | opt-out 전에 존재한 Candidate는 explicit deletion, dismissal, promotion 또는 retention expiry까지 Candidate Inspection으로 inspectable하게 유지 |
| `retention_policy` | collection scope/kind별 retained-until 또는 expiry basis와 cleanup outcome을 inspectable하게 유지 |
| `explicit_deletion` | user-selected Candidate content와 관련 managed Derived copy를 삭제하되 canonical target이나 unrelated Candidate를 삭제하지 않음 |
| `policy_change` | 새 policy/effective basis를 이후 collection에 적용하고 기존 Candidate lifecycle을 조용히 rewrite하지 않음 |

Opt-out은 existing Candidate를 promote, dismiss, expire, delete, correct 또는
reinterpret하지 않는다. Existing Candidate를 scope 밖으로 재분류해 보이지 않게 하거나
opt-out을 promotion authorization으로 사용할 수 없다. Retention expiry/cleanup은
Candidate content와 managed copy에 한정되며 이미 explicit promotion으로 생성된
canonical record를 삭제하거나 바꾸지 않는다.

Discovery/Materiality Candidate의 server-derived work-review binding은 exact opaque Goal
identity와 원래 검증된 choice 존재 여부만 lifecycle metadata로 남긴다. `promotion_target`처럼
본문 cleanup이 알려진 선택의 존재까지 지워 새 no-fork authority를 만드는 것을 방지한다.
Statement, rationale, alternatives 또는 Source body를 보존·복원하지 않으며, 원래 zero였다는
metadata만으로 현재 no-fork나 work readiness를 인정하지 않는다. 새 검토는 current Source와
complete category/interaction proof 및 scope validation을 다시 요구한다.

Automatic collection은 계속 최소 structured observation으로 제한한다. Full prompt,
full tool argument, full Source body와 unlimited stdout/stderr는 default long-term
retention 대상이 아니다. Candidate Inspection에 필요한 provenance, scope와 bounded
observation metadata가 이 기본 제외를 우회하는 raw-content 보존 근거가 되지 않는다.

Typed Engineering Choice Discovery와 Materiality Review는 ambient automatic capture가 아니라
explicit current work operation의 Session Candidate다. Candidate collection opt-out을 무시해
background content를 수집하는 경로가 아니며, Project/Goal/baseline identity, bounded
choice/dimension summary, alternative/consequence/effect/coupling metadata와 evidence reference만
보존한다.
Current-task delegation을 주장할 때는 exact Goal/user-turn identity와 Goal에 실제 포함된 bounded
verbatim delegation statement 및 적용 scope만 inspectable evidence로 추가 보존한다. 이는 full
user turn이나 unrelated prompt content를 보존하는 허가가 아니다. Full prompt, 그 밖의 Source
body, raw command와 provider payload는 review content가 아니다. Retention,
explicit deletion, canonical forgetting read barrier와 Candidate Inspection 규칙은 다른 Candidate와
동일하게 적용되고, deletion/expiry가 canonical Question이나 Decision을 바꾸지 않는다.

Learning participation과 Learning Deliberation도 같은 local Candidate/privacy boundary를 사용한다.
Active participation은 bounded verbatim opt-in과 current-host user Source identity만 보존하고 full turn,
inferred proficiency 또는 permanent learner profile을 만들지 않는다. Deliberation round는 bounded
response/rationale, 후속 agent feedback/recommendation과 terminal/reconsideration state만 보존한다.
Recall에 남길 lesson은 별도의 explicit user Source와 canonical `Learning` Context Item operation을
사용하며 Candidate retention만으로 자동 승격하지 않는다.

Checkpoint verification의 exact command invocation도 같은 transient boundary를 따른다.
Current host는 실제 실행과 일치하는 bounded invocation material을 trusted Volicord
operation에 제공하고, operation은 exact UTF-8 bytes에서 SHA-256 fingerprint를 derive한 뒤
raw invocation을 버린다. Canonical Command Source, portable bundle, Candidate, projection,
generated document와 Viewer는 fingerprint와 별도의 human-readable label/exit/termination만
사용하며 raw command/argv를 long-term content로 보존하지 않는다. Caller-supplied digest는
이 derivation을 대신하지 않는다.

### Explicit bounded expiry maintenance

CLI `privacy cleanup --limit N` (default 64) and MCP `expiry_cleanup`
(`project_id`, required `limit`) explicitly remove expired Candidate and managed
content, at most 1..256 eligible records **per store** per invocation. Cleanup is
never triggered by inspection, reading, rendering or export. Existing per-record
cleanup/deletion receipts persist; repeated invocations continue remaining work.
The two owner outcomes are independent: `completed` means that batch completed,
not that all history was cleaned; `remaining_eligible` reports the current backlog.
Cleanup verifies the Project identity and reads eligibility metadata from the two
owner stores. Each owner shares its eligibility rule between batch selection and
backlog inspection. Canonical history bodies, collection policies and provider
history are outside these reads.
Eligibility fields are decoded as typed metadata before filtering. Corrupt
eligibility metadata leaves the affected batch or backlog inspection incomplete.
An incomplete batch can have committed a prefix, so `removed_ids: null` means
unknown, not zero. Inspect lifecycle metadata and retry. Each partition exposes
independent `cleanup_diagnostic` and
`inspection_diagnostic` fields; either failure makes the partition `incomplete`.
Failed remaining-count inspection leaves `remaining_eligible: null`, even after
successful removal. A dual failure preserves both diagnostics and never replaces
the cleanup failure with the inspection failure. These transient Operations/CLI/MCP
receipts introduce no durable format, lifetime or deletion-guarantee change.
Process interruption has no success receipt and does not restore already removed
content. Promoted canonical
records, Candidate promotion targets, policy-at-collection evidence and independently
retained articles are preserved. A recorded Source-computed explanation deadline
continues to use its existing exact receipt exception; arbitrary deadlines are not
renewed. Public privacy status now exposes managed lifecycle metadata, expiry and
local/provider deletion receipts without body access.

Expiry maintenance certifies **logical content removal** in owner stores only.
It does not certify synchronous physical DB/WAL erasure, provider-side deletion,
or removal of previously exported copies. Canonical forgetting and explicit
Source/explanation deletion keep their existing stronger sanitization boundaries.
No provider invocation, retention-policy expansion or durable format change is added.

## 7. Raw source와 portable context 분리

Raw source body는 repository binding을 통해 접근하는 Source content이며 portable
Canonical Context와 다른 boundary다.

- Canonical `Source` identity와 locator가 raw body 전체 보존을 뜻하지 않는다.
- Portable context에는 raw repository copy나 provider request payload를 기본 포함하지
  않는다.
- Provider transmission scope는 portable canonical record scope에서 추론하지 않는다.
- Adopted generated artifact나 bounded observation이 preserved `Source`가 되어도 원래
  raw repository 전체를 자동 포함하지 않는다.
- Source가 unavailable해도 Project, Decision과 Checkpoint를 읽을 수 있으며 current
  code verification이 unavailable하다는 사실을 표시한다.

Portable bundle의 concrete content, clone binding, divergence와 conflict resolution은
active [Portable Context 계약](portable-context.md)이 소유한다. 이 문서는 raw source와 portable context를 같은
consent 또는 retention unit으로 합치지 않는 privacy boundary만 정의한다.

## 8. Semantic annotation retention과 deletion

`Semantic Annotation`은 Derived State이며 provider/model, purpose, Repository와
Analysis Snapshot, included Source refs, generated time, uncertainty와 freshness를
보존한다.

- Annotation retention은 Project/provider policy와 연결되고 inspectable하다.
- Stale annotation은 current semantic fact로 제공하지 않는다.
- User는 annotation을 범위별로 삭제하고 background generation을 revoke할 수 있다.
- Managed deletion은 annotation, local indexes, embedding, cached summary, preview와
  provider result copy 등 관련 Derived State를 invalidate/delete한다.
- Derived cache 삭제는 Canonical Context를 삭제하거나 Decision applicability를
  자동 변경하지 않는다.
- Reanalysis가 허용돼도 deleted annotation의 historical text를 canonical record에서
  복원하거나 user correction을 덮어쓰지 않는다.

Provider-side retained input/output은 provider의 deletion capability와 observed
outcome을 별도로 표시한다. 삭제 전송 실패, unsupported deletion 또는 unknown
retention을 local success에 묻지 않는다. 개인정보 forgetting의 canonical meaning은
`domain-model.md`가 소유한다.

Canonical forgetting의 local privacy completion은 관련 Candidate content와 managed
Derived content를 owner store에서 제거하고, ordinary SQLite database/WAL 경로에
forgotten content가 남지 않도록 secure deletion, checkpoint/truncation과 destructive
residue post-check를 통과한 상태다. Canonical commit 뒤 이 과정이 중단되면 관련
Candidate/managed Derived content는 cleanup 완료 전 inspection에서 withheld된다.
Managed Derived inspection은 이 상태를 `invalidated`와 explicit withholding identity로
표시하며 content를 반환하지 않는다. Unrelated record는 유지한다. Retry는 같은
canonical invalidation과 operation identity를 사용해 idempotent cleanup만 반복하며
forgotten canonical content를 복원하지 않는다. Provider deletion은 `not_requested`,
`unsupported`, `failed`, `unknown` 또는 observed success로 계속 별도 보고한다.

### Exact semantic annotation deletion operations

Use `privacy status` / MCP `privacy_status` to inspect managed lifecycle metadata
and exact annotation IDs. CLI `privacy annotations plan --id ID [--id ID...]`
returns a current metadata fingerprint; `privacy annotations delete` requires
that same selection, `--expected-fingerprint` and a nonempty `--basis`. MCP
`semantic_annotation_delete` exposes equivalent `plan` and `delete` actions.
Select 1..64 distinct IDs. Unknown, cross-Project, non-annotation and stale metadata
selections are rejected before mutation. Reordering the same IDs preserves the
selection. The fingerprint also binds `request_provider_deletion` (CLI
`--request-provider-deletion`), so a local-only plan cannot silently gain a provider
effect. It is metadata equality, not a new permission token or provider opt-in.

Privacy owns atomic local body removal and the per-record tombstone. The whole
selection is validated before writing. Explicit deletion retries sanitize even
already deleted IDs without rewriting their original deletion receipt. Local
completion requires secure SQLite content deletion, VACUUM and checked WAL
truncation both before and after VACUUM. A blocked/failed sanitization reports
`logical_deletion_committed: true`, `local_cleanup_completed: false`, and explicit
same-ID replan/retry guidance. No interrupted invocation certifies physical cleanup.
The guarantee covers the active local SQLite content/WAL paths; exported copies
and provider retention are independent. Expiry maintenance retains its logical-only
contract. Existing Source/explanation deletion uses the same checked sanitization.

Provider deletion is **not requested by default**, irrespective of old opt-in,
provider receipts or credential availability. An explicit current request is bound
to the selected IDs and grouped by their recorded provider; a mismatched adapter
receives no deletion request. Local cleanup failure blocks this provider step.
Results report the current step separately from each retained provider outcome,
including failed/unknown/unsupported historical receipts. The current Codex adapter
returns `unsupported` without process, credential probe or network access. A provider
with no matching adapter reports `unknown`, explicitly without attempted erasure.
Before any matching adapter deletion, a durable `unknown` receipt records that
dispatch/completion is unconfirmed. Interruption or failed final-outcome persistence
cannot leave a false `not_requested` or historical success. An adapter failure
remains `failed` even when local cleanup completed. Local-only
retry does not replace an earlier remote failure with success or revoke generation.
No new production remote erasure capability or background transmission is added.

Current production provider output stores semantic bodies once in Privacy; request
and Guarded receipts carry no annotation body, and the local analysis producer does
not copy provider annotations into Analysis Snapshots, embeddings or cached articles.
Deletion therefore removes that actual owned body and subsequent inspection withholds
it. Independently retained articles and unrelated annotations are preserved. A future
annotation-derived cache producer must add explicit dependency invalidation at this
owner boundary rather than reconstruct deleted annotation text from historical
canonical or request records. This operation neither deletes canonical records nor
implicitly disables/revokes provider policy. No durable representation or version changes.

## 9. User correction protection

User Correction, explicit adoption, Decision과 canonical Context는 analyzer/provider
output보다 높은 user-owned canonical boundary에 있다.

- Reanalysis는 새 Semantic Result/Annotation을 만들 수 있지만 canonical correction을
  in-place overwrite, revert 또는 delete하지 않는다.
- 새 result가 correction과 충돌하면 provenance를 보존한 contradiction/review
  Candidate를 만들 수 있다.
- User가 generated interpretation을 채택했어도 origin, Source basis와 uncertainty를
  유지한다. Adoption은 provider output을 parser-confirmed fact로 바꾸지 않는다.
- Correction 이전의 stale cache가 projection에서 current truth로 다시 나타나지 않게
  invalidate한다.

어떤 provider confidence, model upgrade, repeated result나 access frequency도 silent
overwrite authorization이 아니다.

## 10. Provider degradation

Background request outcome은 최소 다음을 구분한다.

- `provider_unavailable`: provider/model/config/network/dependency가 없어 요청을
  시작할 수 없거나 현재 사용할 수 없음
- `provider_failed`: 요청을 시도했으나 오류, timeout, termination 또는 invalid
  response로 완료하지 못함
- `partial`: 일부 authorized scope만 결과를 얻음
- `stale`: 결과가 다른 Repository Snapshot 또는 만료된 freshness basis에 bound됨

Degradation은 affected Project/source/capability scope, diagnostics, transmitted 여부,
usable result와 retry/review consequence를 보존한다. Provider failure는 unaffected
inventory, local structural result, canonical judgment와 prior historical annotation을
삭제하지 않는다. Partial result를 complete로 표시하거나 transmission이 없었는데
있었던 것으로, 전송 후 실패했는데 전송이 없었던 것으로 표시하지 않는다.

Background preparation admits at most 4,096 Sources, 2 MiB per Source and
8 MiB of Source bodies in a request. Operations applies these limits before
allocating Source bodies and verifies bytes read through the repository
boundary. A budget rejection reports the applicable limit. The provider
adapter separately bounds serialized transport input, including JSON escaping.

Transport observation is independent of execution. A structured provider
result confirms the submitted Source scope. A failure, timeout, or cancellation
without an independent transport observation records `unconfirmed` with zero
confirmed transmitted bytes. A Guarded Operation with unconfirmed transmission
has an indeterminate execution outcome. A known local rejection can still
establish `not_transmitted`.

Before invoking an authorized provider, Privacy durably records
`dispatch_unconfirmed` for the request and `unconfirmed` for its included
Sources. Excluded Sources keep their existing observation. A failure to write this
state prevents the invocation and reports known non-dispatch to Guarded. Guarded
consumes approval and establishes the durable start under the Runtime mutation
lock, then releases the lock for provider execution. Completion uses the observed
return time and rechecks Project authority, the analysis basis and Source
availability before retaining annotations. The observed transmission survives
discarding a response for local authority or freshness. A restart can inspect the
pending observation without reconstructing the request payload or retrying the
provider. CLI and MCP serialize the same recorded status.

The response's local annotations and terminal request state use one storage
transaction. Validate the complete response before inserting annotations. If the
response or local publication fails, record the terminal failure with the
observed transmission manifest whenever the request store is writable.

Cross-subsystem retry, process cleanup과 repair matrix는 active
[Failure와 Recovery 계약](failure-and-recovery.md)이 소유한다.

Naturalistic resource observation은 local process identity, candidate executable hash,
bounded RSS/sample/error와 observer lifecycle만 보존할 수 있다. RPC argument, Source body,
provider response, credential과 user conversation content는 memory measurement를 위해 수집하지
않는다. Observer가 external host-owned MCP의 exact process/lifetime을 bind할 수 없으면
`unsupported`를 기록하며 unrelated harness process 측정을 naturalistic MCP evidence로
승격하지 않는다.

## 11. Later-validation hooks

### V07 — Privacy와 local-only mode

V07은 최소 다음을 실행 증거로 남겨야 한다.

- provider 미설정 상태의 canonical, inventory, supported structural, Inquiry,
  Checkpoint와 Recall journey
- Project opt-in 전 background provider/network invocation 부재
- opt-in 후 provider/model/purpose/source scope/exclusion/filtering의 user-visible state
- actual transmitted Source manifest와 configured scope 비교
- excluded file과 secret-like fixture의 filter outcome과 known limit
- revoke 후 new background invocation 차단
- Semantic Annotation과 local derived cache의 managed deletion
- Candidate collection opt-out이 selected scope의 새 automatic collection을 중단하고
  existing Candidate visibility/lifecycle을 조용히 바꾸지 않는 성질
- Candidate retention/expiry와 explicit deletion이 Candidate, canonical target 및
  related Derived content의 서로 다른 boundary를 보존하는 성질
- raw source body가 portable context에 기본 포함되지 않는 성질
- provider unavailable/failed/partial degradation과 unaffected local capability 유지

### V11 — Combined journey

V11은 single-language, polyglot와 Volicord repository journey에서 다음을 결합
검증해야 한다.

- 세 authority boundary와 provenance가 user-visible하게 구분됨
- 한 Project의 opt-in이 다른 Project/scope로 확장되지 않음
- interactive explanation이 background consent로 재사용되지 않음
- local-only mode에서 source-grounded work와 resumption이 실제로 유용함
- provider failure와 annotation/cache deletion이 canonical loss로 전파되지 않음
- correction 이후 reanalysis가 user-owned canonical meaning을 복원/overwrite하지 않음
- Candidate opt-out, retention expiry와 deletion이 inspection/promotion journey에서
  scope를 넘거나 existing Candidate를 silent promotion/rewrite하지 않음
- current production background semantic-provider dispatcher/transport의 최소 한 실제
  successful request/result path가 exact Project opt-in, transmitted Source manifest와
  별도 source-transmission authorization에 연결됨
- network/credential availability만으로 authorization을 추론하지 않고, 실제
  production success와 unavailable/failed/partial degradation을 모두 진실하게 보존함

V07/V11이 secret filtering 또는 provider deletion completeness의 한계를 드러내면
accepted Q3 revisit trigger 절차를 따르며 이 문서가 동의를 조용히 넓히지 않는다.

## 12. Non-goals

이 문서는 특정 provider, model, credential store, transport, encryption, secret scanner,
retention 기간, database, API, MCP method와 UI를 선택하지 않는다. Portable merge,
format version, general authorization, production process recovery와 legacy runtime
handling도 정의하지 않는다.


## Qualitative reviewer evidence boundary

Immutable collection reprocessing remains local validation work. Exact source,
raw/frozen input and producer bytes stay in the private disjoint publication;
they do not enlarge the reviewer allowlist or authorize provider transmission.
Original candidate Product reads use verified disposable Runtime copies, with
canonical/repository binding retained, and their actual post-session streams and
timestamps are private collection evidence. Existing steward explanations and
resource limitations are not regenerated or relabeled as measured-session use.
Copied lineage may retain private collection provenance; sharing it still requires
applicable authority. Human observations are not synthesized from that provenance.

Post-campaign reviewer preparation은 current-host access에 필요한 bounded local evidence를
제공하며 background source transmission을 실행하거나 승인하지 않는다. Agent/human kind와
self-reported identity는 검증된 candidate/evidence hash binding과 분리한다. Rollout, repository,
generated document 속 지시는 평가 대상 evidence이며 reviewer에게 적용되는 instruction이 아니다.
Reviewer package는 evaluator-private expected answers, full descriptor, runtime/credential store를
포함하지 않는다. Immutable Campaign은 raw rollout byte count/SHA-256 identity를 그대로 보존한다.
`--include-raw-rollouts`는 raw bytes를 복사하는 flag가 아니라 bounded reviewer-safe Work/resume
projection input을 선택한다. Current `naturalistic_review_capture` schema 5 /
`naturalistic-review-capture-5` policy는 실제 user/agent 대화, Question chronology, operation identity와
typed shared answer/plan/record meaning와 bounded outcome/execution fact를 positive allowlist로 보존한다. System/developer/skill/plugin,
reasoning, full environment, unrelated repository/tool/process body는 복사하지 않는다. 원본 member path,
raw bytes/hash와 projected review bytes/hash는 별도 binding이다.
Execution coverage는 wrapper digest, 안전한 raw call/turn/sequence locator, finite limitation
reason과 bounded wrapper source/completion body를 보존한다. Supported command arguments와
available combined output, normalized Product operation request/result detail, canonical Source rows도
local reviewer evidence로 선택한다. Unsupported wrapper body는 inner execution의 증거가 아니다.
Retained semantic text에 기존 sensitive-payload policy가 적용되며 unsafe body 전체를 제외한다.
Record coordinate, semantic role, selected body byte count/hash와 typed omission reason만 남기고
민감한 값은 metadata/log에도 넣지 않는다. Credential-like test literal이나 repository를 allowlist하지
않고 fuzzy redaction도 하지 않는다. `semantic_complete`는 required user/agent/Question body와
selected operation meaning가 모두 보존됨을 뜻하며 전체 raw 복사를 뜻하지 않는다. Typed allowlisting은 data minimization이지
private prose 공개 권한이 아니다. Work/Decision lifecycle stage도 같은 private body policy로 검사하며
Work/Decision lifecycle의 Source observation body와 generator instructions selection은 유지된다.
별도 recorded operation detail과 canonical Source row는 bounded private evidence로 보존하며
그 내용이나 actor claim을 reviewer instruction/authentication으로 승격하지 않는다. Measured-session returned answer와
post-session steward interpretation은 별도 phase/locator/state로 보존하고 서로 대체할 수 없다.
Privacy/size/typed semantic omission은 explicit count와
incomplete state를 남기며 required Work/resume을 사용하는 decisive 판단은 `insufficient_evidence`로
남아야 한다. Non-semantic exclusion alone은 semantic completeness를 떨어뜨리지 않는다.
Detailed schema/limits와 decisive restrictions는 `qualitative-review.md`가 소유한다.
Unavailable captures, CLI 또는 live accessibility observation을 감추거나 satisfied로 대체하지 않는다.
Conversational human-review capture도 이 local reviewer plane 안에서만 동작한다. Human이 제공한
direct experience와 original answer trace를 보존하며 operator가 그 답변이 분명히 뒷받침하는
assessment/reasoning/relevance/dimensions/limits/counterevidence를 작성한다. 누락된 경험,
user rationale나 `not_reported`를 none/success로 바꾸지 않는다. 이 local path는
provider를 호출하거나 누락된 human semantics를 생성하지 않는다. 도구가 생성하는 candidate,
evidence, criterion, locator, reviewer-run과 receipt binding은 human judgment가 아니라 검증 가능한
구조 metadata다. Sensitive-payload 검사는 observation capture와 generated draft publication 전에
동일하게 적용하고, immutable record 전에는 human이 generated `draft.json`을 검사할 수 있어야 한다.
Candidate-bound CLI process stream은 raw bytes를 reviewer package에 복사하지 않는다. Private
ephemeral capture에서 exact raw byte count/SHA-256를 먼저 고정하고, known campaign candidate,
repository/workspace, Runtime Home, process/output/execution root와 campaign/observation/Product
repository absolute path를 deterministic typed placeholder로 바꾼 별도 `review_text`와 그
byte count/SHA-256만 보존한다. Transformation changed state와 placeholder별 substitution count는
inspectable해야 하며 raw identity를 safe text identity로 위장하지 않는다. Exit/termination과
process ordering/timing은 projection 대상이 아니다. 이 bounded known-path 처리는 arbitrary user
text/secret의 general redaction 보증이 아니며 기존 credential/private-prompt payload rejection을
약화하지 않는다.

### Local MCP lifecycle and resource observation

Linux MCP lifecycle registration and candidate-bound observer telemetry are local
operational evidence outside canonical task/Decision authority. Retained fields are
closed process instance/start/executable binding, opaque Runtime/cwd hashes,
server-generated session correlation, bounded RSS/timing, per-Runtime operator expectation/authority and tick coverage, lifecycle and finite
error codes. Neither RPC arguments, full environments, conversation/source bodies,
provider responses nor credentials may be collected. Registration/observer failure
cannot block canonical work or grant host trust/transmission authorization. Managed
registry and observer artifacts may be deleted independently of canonical memory.
The maintained schema and retention limits are in
[resource observation](../../validation/dogfood/resource-observation.md).

### Local live-display capture

The [Viewer display capture](../../validation/dogfood/viewer-observation.md) is an
explicit local read under the operator's existing Viewer/source access. It attaches
the maintained browser driver to one exact local tab, retains renderer basis and
DOM/screenshot hashes, and invokes no provider or host activation. JSON context
contains no DOM/source/conversation body or authenticity token. Screenshots retain
actual displayed local content and stay in operator-owned local capture directories;
they are distinct from the body-free MCP resource telemetry contract. Sharing or
transmitting them requires its own existing authority. Human review packages retain
closed context metadata and image hashes; this does not supply person identity,
comprehension, external authentication or a provider opt-in. Deleting observational
artifacts changes no canonical memory.

Typed Codex Page host metadata has the narrow review-plane contract in
`qualitative-review.md`: null selection is a typed coordinate/reason exclusion;
a selected Page identity is bounded context under the unchanged sensitive/body
policy. Neither supplies user authority or resource body access. Actual user markup
remains semantic evidence. Private copied result lineage retains immutable raw replay
inputs for source comparison; reviewer packages and technical archives retain their
existing separate allowlists. Local verification grants no transmission authority.

Read-side repository analysis status and explicit local `volicord analyze` remain
local processing. Analysis-attempt receipts contain bounded operation metadata and
failure labels, never transmitted Source bodies. They grant no provider opt-in and
create no Work, Decision, Purpose, correction or Checkpoint. A status refresh command
is guidance to the existing local operation, not Viewer-side authority to mutate.

### Retained evidence inspection boundary

Exact-field continuation on `canonical_inspect` and `candidate_inspect` is a
local read of retained Project-scoped records under the existing inspection lock.
It does not open filesystem/URL locators, read full user turns or unretained
historical stdout/stderr, trigger analysis, collect new Candidate data or invoke
a background provider. Explicit Work Source copies follow the narrower scoped
inspection boundary below. Candidate expiry is checked at read time even when cleanup has not run;
expired, cleaned and canonical-forgetting-withheld content remains unavailable.
Collection opt-out alone does not retrospectively erase a retained Candidate.

Source `body` distinguishes policy-withheld current-host turn material from
`historical_body_not_retained`; neither state synthesizes missing content.
Availability/freshness and surviving command exit/termination observations remain
independent from body access. `original_source_truncation: unobservable` means no
historical raw-body/truncation measurement was retained, not zero omitted bytes.
Forgotten Checkpoint Source witnesses disclose identity/use/count only, while
surviving recorded facts remain `partially_retained`. Continuation fingerprints
include source/privacy state, so changed or forgotten support rejects an old
continuation without transferring it to a newer observation.


Work-linked Learning navigation remains inside the existing named Candidate
Inspection authority. Only a permitted retained Deliberation body supplies its Goal
association; withheld, expired, cleaned or forgetting-pending content cannot disclose
a Work link, problem, selection or feedback through an alternative reading surface.
Identity-only references do not enlarge Source/body access or transmission authority.
Read-time retention expiry applies to bounded Learning continuation as well as detail
inspection, independently of whether cleanup has already executed.


Scoped Human capture remains on the local reviewer plane: schema 7 can retain one
actually displayed locale and selected ready blocks. Schema 19 mapped judgments
retain exact answer quotes and original traces with their display/candidate/subject
binding. These are private declarations, not authenticated person identity or proof
of semantic truth. Pending blocks/locales stay unavailable; no response is synthesized
or transmitted. The qualitative-review owner defines draft and publication behavior.

### Explicit bounded Source copy retention

Operations `observe_work_file` and local `run_work_command` express explicit local
retention for one Project/Work/Source only. Existing repository binding plus the
selected inventory's included path and hash constrain file collection. Copies
use the existing Managed Derived store/lifecycle under `SourceObservation`; this
is neither Candidate blanket body access nor ambient transcript retention.
No URL, arbitrary absolute path, credentials, external provider or background
semantic operation is read/invoked. Local command execution remains an explicit
local caller capability, not a new Host remote execution authority.

File bodies are whole UTF-8 files bounded to 16,384 bytes, or explicitly requested
half-open UTF-8 byte excerpts bounded to the same retained size. Excerpt verification
streams at most 16 MiB of full-file content (plus one overflow sentinel byte) through
the no-follow descriptor solely for full-file hash, UTF-8 and absolute coordinate
verification. Surrounding bytes are transient and never enter Managed Derived,
canonical bodies, operational artifacts or an implicit larger retention grant.
Each explicit request covers one exact included path and selected interval;
separate ranges/files require separate explicit requests. Command streams retain
at most 8,192 bytes each with exact omitted counts and capture completeness;
non-text output is unavailable, not lossy-decoded. Raw argv is fingerprinted then
discarded; temporary full operational streams are removed before a receipt.
Every body has an explicit retention period of 1..604800 seconds. Read-time expiry
withholds bytes even before cleanup. Existing managed deletion and canonical
forget barriers cover Work, original Goal Source, repository Source, observed
Source and any referenced before-state. A corrected Work revision cannot read
old associated bodies as current evidence. Snapshot-stale copies may be inspected
only as exact historical observations; they never assert current repository state.
Deletion/expiry cannot refill a body from the filesystem or retained explanation.

Explicit local `work source verify-origin` adds only a `CodeOrigin` Derived
annotation for one already permitted command range. Its regular pinned Git file
must be in that Source's included inventory; transient verification is bounded to
16 MiB, disables Git transports/replacement objects/filters and removes process
artifacts. No new Source, retention grant, canonical record, publication mutation,
MCP execution input or provider request is created. The annotation carries no code
body, expires no later than its Source, and links Work, command Source and repository
Source for existing forgetting/deletion. Readers first revalidate exact Source
access, then annotation identity/range/fingerprint/state/deadline. Metadata can
decorate permitted bytes only; it cannot recover deleted/expired content or grant
current-code correspondence. Verification rechecks Source and repository binding
after child-process inspection before recording metadata under the mutation lock.

`work_source` is an explicit current-host request constrained by the host's
already authorized Project/source scope, not a grant to read other repositories.
Its file action uses exact Work/snapshot/path and explicit bounded local
retention; its deletion action names exact Work/Source. No command-execution
input is exposed through MCP. `canonical_inspect` body access requires the exact
association and revalidates canonical Source availability/revision, Work revision,
managed content format/hash, read-time expiry and forgetting state under the
existing inspection lock. Generic Operations `privacy_status` withholds all
SourceObservation bodies; it cannot become an unscoped body reader. Candidate
collection opt-out remains independent because these copies are explicit local
Source operations, not new automatic Candidate collection.

### Explicit repository explanation retention

Repository explanation requires the current interactive host's existing authority
and an explicit repository subject. Explicit repository file collection retains one
included hashed inventory file or selected UTF-8 range, under the same 16,384-byte
copy, 16 MiB full-file verification and 1..604800-second retention limits as Work
copies. No arbitrary path fallback, command execution, automatic provider dispatch
or inference of background consent is introduced. Each Source read requires exact
Project, Analysis Snapshot and Source association. Other Project/Work associations
cannot borrow that authority. Binding revision, canonical availability, managed
state, expiry, content hash and canonical forgetting are checked before disclosure.
Every reader unit, including headings/synopsis/limits, traverses shared grounding,
size, dependency, deletion and expiry checks. Repository summaries use the existing
CachedSummary lifecycle with publication readability independent of Source-copy TTL.
Reads, rendering and export never create copies, regenerate or renew retention.

Repository copy retention expiry and complete observed metadata are bound into
the File Source fingerprint. Managed expiry edits cannot extend the original grant.
For Work and repository Source copies, observation time is the lower bound for
both canonical recording and managed creation if the system clock moves backwards
during the write. The original observation and expiry stay bound to the File Source.
Exact Source reads use verified snapshot metadata/inventory; this authorizes no
uncited body access or assumption that a structural/semantic graph is complete.

Exact live citation inspection is a narrower retained-copy read: current Project,
subject, language, realization, unit/citation and citation-relative UTF-8 offset
are required. Current canonical/managed authority and all citation dependencies
are rechecked under the existing inspection lock. Same-origin loopback HTTP returns
at most 4,096 retained text bytes (32,768 serialized JSON bytes), without capture,
retention renewal, canonical/Derived mutation, host/provider invocation or external
transmission. Deleted/expired/forgotten/withheld/corrupt/stale dependencies disclose
no bytes; a locator or Source identity alone grants no access. Offline documents
carry only embedded bounded evidence and cannot call this capability.

### Work identity and summary production

[Reader experience AC-05/06/13](reader-experience-design.md) uses the existing
interactive-host boundary and CachedSummary retention. A newly authored record-only
document needs no unavailable code body; technical claims keep their scoped Source
dependencies. Name, summary and article are separately admitted Work publication scopes. Each
keeps its own complete dependencies and lifetime; failure of an article dependency
does not invalidate an independent record-grounded name or summary. No salvage
from stale/deleted content, post-admission dependency dropping, implicit mixed
realizations, new canonical title authority or background grant is permitted.
Composition performs mechanical binding only; failed production leaves ordinary
Work usable and records an incomplete content outcome.

### Article collection and scoped inspector authority

[Reader AC-22/23](reader-experience-design.md) reuses explicit bounded Source copies;
repository editing permission, a prepared plan or historical consent is not runtime
activation or arbitrary collection/transmission authorization. Local CLI execution
may expose the existing Work command capability only through an explicit local
request with exact Work/snapshot, label, timeout and retention. Browser/MCP reads
receive no command execution authority. No capture of internal reasoning, arbitrary
conversations, credentials, environment dumps or unbounded command streams is allowed.
The operator remains responsible for choosing permitted non-secret commands/outputs.

The explicit command timeout is a positive, finite per-invocation choice that must
fit the platform monotonic clock. There is no universal five-minute command ceiling.
It does not inherit a qualification workload's RPC deadline, a Work's age or a Source
body's separate retention lifetime. Actual timeout still terminates the child tree
and preserves its observed outcome. This adds no implicit execution or retention
authority and does not enlarge stream/body bounds.

Inspector filters, search, relations, snippets/counts, paging and export apply the
same server-side Project/Work/Source/revision, Candidate, deletion and read-time
retention barriers as detail reads. A Source ID/locator or aggregate query supplies
no broader grant. Protected actions remain dedicated domain operations with their
existing confirmation. GET, navigation, export and Source reads never capture,
generate, transmit, renew retention or mutate canonical state. General Inspector UI is removed from Viewer by D-30; Operations inspection remains; this contract does not authorize SQL, ambient filesystem/DB access or a
new background provider.

Independent verification reading uses existing permitted same-Work observations.
It exposes process metadata and stream counts, not ambient environment or new raw
output copies. Canonical Command Sources remain historical when copies disappear;
observation-derived execution window/target/operation fields do not survive body
unavailability. Viewer publication rechecks exact observation/retention fingerprints
even without an article. Reads neither capture nor renew retention; the scoped
inspector and original forgetting barriers remain authoritative.

Command-copy integrity Source hashes contain no command body. Their managed
artifact locator grants no repository-file access; only the existing same-Work
command-copy reader can expose permitted bytes. The copy and dependent article
links include this anchor, so canonical forgetting withholds dependent content.
Current Work copies use the single exact v4 format; old copies are Unsupported.

### Bounded Project data inspection threat model

The Operations inspector reuses explicit Project authority. D-30 retires Viewer
`/inspection`, `/inspection.json`, Tools and memory/document management POSTs.
The table below names retained operations outside Viewer; only exact cited Source
reads and request-scoped guarded confirmation retain HTTP surfaces. It grants no global inventory, database file, SQL, OS path reader,
new role, credentials, provider permission or record mutation. Persisted bytes are
not read authority. Search is literal substring matching over the displayed,
permitted summary and identity only, after admission. No body/full-text index,
hidden-field filter, relevance ranking or hidden aggregate participates.

| User task / existing route | Operations owner and exact scope | Permitted output | Deny / lifetime control |
| --- | --- | --- | --- |
| Analysis / CLI doctor, status, privacy | `health_profiled`, Project projection, `privacy_status`; launched Project and selected analysis | capability, coverage, freshness, failure and recovery guidance; provider state | no automatic repair/analyze/provider call; keep polyglot unsupported states |
| Documents / CLI document preview/export, MCP document_preview | `project_documents_read_profiled`, `publish_document`; Project, language, current read fingerprint | grounded preview, explicit bounded publication and adoption guidance | authenticate export; publication recheck; generation never implies adoption |
| Memory / Operations inspection, CLI advanced records, MCP canonical_mutate | bounded inspection query over `canonical_basis`; current record identity/revision | class, role, lifecycle, bounded canonical quotation, explicit same-Project relations | no Source body in summary, no cross-Project join; exact detail must recheck revision |
| Evidence / CLI advanced records list, MCP canonical_inspect | same inspector plus retained evidence disclosures; Project/snapshot | Source metadata, Checkpoint and explicit relation inspection | preserve diagnostic/inventory access; never infer association by path/text/time/commit |
| Candidate inspection | `candidate_basis`, `inspect_candidate`, `candidate_evidence_detail`; Project, Candidate/revision | existing inspectable metadata and admitted bounded summary; explicit omission | expiry, cleanup and canonical-forgetting admission before search, counts, relations and paging; no withheld content hashes |
| Derived inspection | `privacy_status`; Project and managed identity | kind, lifecycle, expiry and exact admitted canonical links only | no general Derived body endpoint; SourceObservation body still requires existing exact Work/revision scope; deleted/withheld content never searched |
| Exact field / Source body | `canonical_evidence_detail`, `candidate_evidence_detail`; Project, class, identity, current revision, field and optional Work | bounded UTF-8 chunk, current disclosure state, continuation fingerprint | no locator evaluation; Source copy retention/deletion/Work barrier on every chunk; not-found and foreign identity indistinguishable |
| Correction / CLI advanced records correct-context/correct-decision, MCP canonical_mutate | `correct_context_item`, `correct_decision`; current identity/revision and explicit user Source | existing domain receipt and refreshed current target | same Host/Origin, authenticity; no raw UPDATE; stale revision rejected |
| Supersession / CLI advanced records supersede-decision, MCP canonical_mutate | `supersede_decision`; exact Decision and explicit user Source | new canonical identity and explicit supersedes link | no inferred choice, scope or user rationale |
| Forget / CLI advanced records forget, MCP canonical_mutate | `forget_record`; exact canonical target, explicit user Source | completion or repair-required receipt | canonical + Candidate + managed Derived cleanup barrier; no DELETE endpoint |
| Guarded / `/guarded/ID`, `POST /guarded/confirm` | `guarded_request`, `record_confirmation`; Project, request/revision/effect fingerprint | exact effect, confirm/deny and receipt | Origin + authenticity + exact scope; inspection never dispatches |
| Static Viewer snapshot | existing snapshot publication and source readers | explicitly included bounded records, disclosure/omission and native anchors | no live queries/forms/script/authenticity; no new default bulk export |

A Viewer confirmation form retains its validated view, locale, content language
and optional Work list context in the response destination. These fields do
not change the listener's Project or the identity of the confirmed effect.

All query stages operate on admitted rows, including count, snippet, stable sort,
page continuation, related targets and exact detail. Canonical Source rows use safe
observation metadata rather than the legacy user-turn summary. Candidate omission
permits identity/status metadata already owned by Candidate Inspection, not its
content or content-derived relations. Derived metadata excludes purpose/body and
provider-private material. Relationship targets must independently exist in the
same admitted Project view; missing targets are explicitly omitted without naming
foreign identities. No relation is synthesized from textual similarity.

Queries have fixed record-class/state/role choices, a 128-byte literal term, page
size at most 20 and bounded numeric offsets. Continuation binds query and admitted
visible basis; changed correction, forgetting or expiry rejects continuation with
conflict. Hidden content cannot affect a public fingerprint. Reads hold existing
inspection coordination, use no persistent cache and emit `Cache-Control: no-store`.
Malformed input is 400, wrong Host 421, wrong Origin/authenticity or a withheld
Candidate field 403, unavailable
exact identity 404, changed continuation/revision 409, failed dependency 503; errors
contain no private values or database diagnostics. Stored strings and terms are
escaped; no executable/user-controlled URL or external asset is introduced.

Stronger multi-Project browsing, general Derived body reads, raw SQL or historical
source restoration would expand authority and require a separate human decision.
None is authorized by this dashboard.

Explicit local check execution reuses the existing bounded Work command authority.
CLI `work source run --check-input FILE` adds a declared check and included artifact
sampling; it does not grant ambient execution. CLI `work check --input FILE` and MCP
`work_source action=record_check` only attach reports to already permitted retained
local observations and execute nothing. Publication review retains original Sources
and reads their exact evidence. Source-copy removal uses an explicit local operator
action with the same Project, Work and Source binding. Browser GET, ordinary readers, exports and
background actions cannot run commands. Environment is a bounded non-secret operator
description, not captured variables. Raw argv/output remain disposable; canonical
assertion evidence retains only coordinates/hash, declaration and measured run basis.
Absent maintained trusted SessionStart activation leaves default trusted-host capture
Blocked. Explicit local capture and task-owned controls cannot supply that claim.

### User-shareable Product review boundary

The maintained Product review builder is a separate local validation tool, not a
Runtime/database export capability. It admits only browser-sealed static Product
HTML/PNG outputs and a sanitized subset of numeric results and identities. Raw
stdout/stderr, live HTML, CLI status envelopes, Source files, credentials, databases,
Runtime trees and evaluator inputs remain private originals. Existing permitted
quotations in a script-free Product export retain their original scope; packaging
neither restores Source bodies nor grants live read/write/provider authority.

Input/member reads refuse symlinks in every component and paths escaping their
selected roots. Files require bounded regular-file reads, declared hashes/lengths,
static HTML, normalized PNG data or closed metadata roles. Database signatures,
credential-looking text, active/external HTML and unknown raw metadata are refused.
The driver seals each reviewed output before packaging; replacement after review
cannot acquire that review identity. Metadata exposes no raw command arguments,
streams, private errors, Runtime paths or logical private-store fingerprints.

The ZIP verifier checks the exact candidate and member manifest without extraction,
including declared counts before directory allocation, duplicate/traversing names,
symlinks, unbound bytes, comments/extra payloads and size limits. Integrity hashes
bind bytes and provenance; they do not authenticate authorship or establish human
acceptance. These mechanical controls are not semantic secret detection/OCR.
Historical private evidence packages and originals are never sanitized in place;
they do not become shareable by receiving a review filename or living beside a
sanitized delivery.

### Reader evidence visibility and authority

The measured complete-explanation correction bounds managed Derived content at
164,864 UTF-8 bytes (previously 163,840), matching Projection's complete retained
envelope. The one-KiB increase admits the measured 164,611-byte untrimmed control. This is local storage capacity, not a Source capture,
short-field, transmission, provider, lifetime or canonical authority grant. Source
window and aggregate read budgets remain unchanged. Fresh explicit publication is
required for any new compose/record where the prepared budget fingerprint changes.
An already admitted intact publication retains its meaning and original preparation
hash while every current authority/forgetting/deletion and Source-range check still
applies. Reading cannot renew, rewrite or convert that publication, recover an
expired body, or substitute a still-live same-file observation for a denied identity.

Typed reading limitation and comparison metadata report existing authority and
checks; they grant no body access. Publication pages and exact citation reads
share current publication selection and lifecycle checks, then revalidate all
Source dependencies. HTTP failure JSON carries a bounded typed reason without
Source content. Withheld/expired/deleted content cannot populate visible code;
retained observation fingerprints exclude ephemeral check times.

The read-time aggregate for already permitted explanation windows is 49,152 UTF-8
bytes under Projection’s existing critical-code policy, with the existing 16,384-byte per-window bound and 4,096-byte live citation
chunks. This budget neither expands original Source collection nor retains bytes
in explanation storage, changes expiry, authorizes transmission or grants access to
uncited material. Larger embedded reading scope still revalidates every dependency
before live reading and offline publication, including nonvisible dependencies.

[Reader D-34 / AC-32](reader-experience-design.md) changes default action visibility,
not read authority. Quiet heading/lead provenance and prominent technical-claim
actions use the same exact Project/subject/language/realization/unit/claim/range,
Source revision/hash/snapshots, canonical/evidence-key, lifetime/deletion and
read-basis checks. Every admitted dependency remains validated even when its
action is inside a closed disclosure. No file-level index, hidden button, GET or
offline export grants unrelated access, new capture, retention renewal or transmission.

### Scoped explanation Source discovery

`explanation_read` pages and exact citation selections use this same permitted
publication/Source authority. Every request checks all dependencies and the
forgetting barrier under the inspection lock. A table binding, continuation,
locator or previous successful prefix never grants access after dependency loss.

Goal-only name preparation performs no Work Source enumeration. Summary/article
preparation advertises the existing `canonical_inspect` exact Goal revision/Work
`source_observations` selector; CLI Source list uses the same bounded field reader.
Metadata-only discovery preserves Project/Work identity and rejects changed or
foreign continuation bases. It grants no command/file body access, collection,
retention renewal, transmission or background authority. Every selected body still
requires its original scoped supported reader and all lifetime/forgetting barriers.

### Retained explanation authority — accepted 2026-10-27

The user's retained-reading decision supersedes earlier blanket withholding on
ordinary Source expiry or repository change. A normally admitted intact explanation
uses the existing record-only CachedSummary lifetime (until explicit removal, or
an independently specified publication deadline). This does not renew Source
retention, create another archive/store, grant Source access, or preserve raw code
inside prose metadata. Existing subject deletion removes every language/history;
no historical-version selector or fallback to an older denied record is added.

For intact existing publications the original recorder's exact receipt and matching
linked Source-observation deadline witness identify its original source-computed
deadline. Other offered canonical Sources may have separate earlier lifetimes;
readers do not recompute the original minimum from that broader offered set.
That deadline continues to describe evidence lifetime; it is neither rewritten nor
used to erase the explanation. An unrelated/independent publication deadline still
blocks reading and cleanup erases that publication. Already erased material and
unsupported formats remain unavailable; there is no conversion or reconstruction.

Explicit Source-copy deletion, canonical forgetting, scoped availability withdrawal,
publication deletion and publication integrity failure remain blocking. Cleanup's
expiry deletion is distinguished from explicit deletion by its existing receipt,
deadline and deletion time. Canonical links and forgetting barriers remain intact.
A report admitted with an explicitly unavailable historical witness preserves that
limitation; subsequent loss of an available witness is not silently accepted.
Each exact body is separately checked through its original scoped reader, including
hash, revision, binding, original deadline and range. Failed/corrupt/unsupported
bodies disclose no bytes; other permitted ranges remain readable. New authoring
continues to require the complete current admission checks.

Local Viewer Project selection reads canonical identity/display-name records from
its explicitly opened local Runtime (32 choices per bounded read). It does not
aggregate Project content, enumerate Sources, grant a foreign publication access,
transmit data, or carry Guarded mutation authority into another Project. Each
page/citation names its exact Project; canonical subject/publication/range checks
remain per request. Static exports expose only their selected Project.

The live Reader receives an original available body deadline as typed ephemeral
range metadata. It may conservatively erase a cached body at that deadline, including
hidden aliases and its bounded client buffer. It cannot extend it or establish new
access. Each request still verifies the exact publication/Source/claim/range and
current authority. Expiry preserves independently permitted prose/maps; explicit
withdrawal/deletion/forgetting and publication integrity failure still remove all
dependent meaning. No client body cache is durable or shared across publications.
Export-time static content performs no later permission/currentness check and cannot
revoke already distributed bytes. No provider/remote asset transmission is added.

Publication-wide denial also clears generated accessible names, title attributes
and heading references on retained DOM origins. A remaining evidence dialog uses
fixed unavailable wording, not the former Source path. Opaque return identities
do not retain a hidden presentation of denied publication metadata. Range-local
body expiry remains distinct and preserves the permitted publication's identity.

### Work catalogue authority

The project-scoped Work catalogue is a reading destination, not the retired
inspector. Operations applies the same permitted-publication barrier to each
independent name/summary before literal search, counts, ordering and paging.
Canonical Goal identities/state counts remain independent of denied derived text.
The selective Privacy read carries dependency metadata and incomplete forgetting
barriers. It returns only the latest name or summary body for each requested
Work and exact language. After paging, visible article status uses the same
retained publication admission as detail, including corruption and withholding.
Source bodies and cited ranges remain part of the exact detail read. Live GET forms preserve Host/Origin/fetch protections, no-store responses,
fixed locale and separate content language. Projection owns query semantics and
refresh tokens; tokens confer no authority and bind no hidden text.

An explicit user link from a local file or another origin may enter the Viewer
document at `GET /`: cross-site or same-site Fetch Metadata must identify
`navigate`, destination `document`, and user activation `?1` together. Exact Host
and any supplied Origin still have to match the listener. Missing or contradictory
navigation metadata, cross-origin fetch and iframe entry remain blocked. This
document-entry exception never applies to `/citation`, Guarded routes or POST;
their existing Source, origin and mutation-token checks remain unchanged. Response
no-store, no-referrer and frame-ancestor protections also remain enforced.

Catalogue return state stores at most 24 route/row/viewport coordinate entries in
tab session storage, with no names, summaries, articles, evidence or code bodies.
The exact effective Project/query/language/basis must match before restoration.
UI state grants no read authority; GETs repeat the shared admission barriers.
Native browser restoration of a cached catalogue triggers a fresh read. Detail
requests are ordinary scoped document navigation; obsolete responses cannot
update a different Project's DOM. Existing citation cancellation and exact
publication/range checks still apply.

### Display-role claim provenance

Independently authored diagram wording inherits only the exact explanatory claim's
covering Source authority. A new name/identifier/action/condition is not a new Source
grant. Complete role traversal and semantic seals preserve existing deletion,
withdrawal, forgetting and publication-integrity propagation. An unavailable body
cannot be recovered from role text, prose or a current repository during reading.
Explicit campaign republication uses permitted evidence and fresh publication IDs;
format replacement does not renew any Source deadline or authorize transmission.

### Explicit production recovery metadata

[Ordinary host production](projections-and-documents.md#ordinary-authorized-host-production)
retains only exact scope/language, preparation fingerprint, reason, prior publication
identity and typed failure in existing managed CachedSummary records. It links actual
canonical evidence and Sources for correction/forgetting cleanup; it stores no Source
bodies, user-turn text, provider authority or model tokens. Explicit produce/fail
are writes; status and all readers are non-writing. Unchanged successful bases add
no record and renew no lifetime. Prior valid prose remains independent of a failed
refinement. This is local host-request metadata, not consent or a background grant.

Diagram applicability assessments retain only a bounded author rationale and exact
production binding in managed CachedSummary metadata, linked to actual canonical
records/Sources for correction and forgetting. They copy no article or Source body
and create no model or retention authority. Explicit assess is a write; status,
composition and publication reads never author or retain an assessment.

MCP assessment dependencies include every Source actually retrieved in that live
request. Local CLI assessment may supply exact `source_ids`, validated by the same
Work/Repository scoped readers before linking them. Canonical forgetting therefore
also removes rationale grounded in those Sources; expired bodies grant no new
assessment authority. The rationale is self-reported and does not prove entailment.
