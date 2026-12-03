# 재구축 기술 검증 계획

- 상태: 실행 준비 완료
- 목적: 확정된 제품 계약을 production architecture와 구현 전에 실험으로 검증
- 제품 결정 기준: `product-charter.md`, `open-decisions.md`
- 실사용 판정 기준: `acceptance-scenarios.md`
- 원칙: 검증은 구현 방식을 선택하기 위한 것이며 accepted product scope를 조용히 축소하는 절차가 아님

## 1. 검증과 제품 결정의 경계

제품 결정과 기술 검증 상태를 분리한다.

- `open-decisions.md`는 사용자가 확정한 제품 의미와 revisit trigger를 소유한다.
- 이 문서는 그 의미를 구현할 수 있는 기술 조합, 위험과 known limit를 검증한다.
- prototype 실패는 자동으로 제품 Decision을 바꾸지 않는다.
- 다른 구현 접근을 평가한 뒤에도 accepted contract가 현실적으로 불가능하다는 근거가 있을 때만 새 제품 Question을 등록한다.
- disposable spike code는 명시적 review 없이 production contract나 dependency로 승격하지 않는다.

## 2. 공통 실험 규칙

모든 검증은 다음을 지킨다.

1. 입력 fixture와 source revision을 고정한다.
2. 실행한 command, 환경, dependency와 결과를 기록한다.
3. 성공 결과뿐 아니라 실패, unsupported, partial과 timeout을 보존한다.
4. 구조적으로 확인된 fact와 agent-generated interpretation을 구분한다.
5. 외부 semantic provider 사용 여부와 전송 source 범위를 기록한다.
6. spike output은 runtime 또는 experiment artifact이며 maintained design truth가 아니다.
7. production에 채택하는 primitive는 새 책임, dependency boundary와 테스트를 다시 정의한다.
8. legacy Runtime Home, schema와 API를 검증 입력 또는 compatibility target으로 사용하지 않는다.
9. Linux에서 실행하며 Codex를 첫 host integration 대상으로 사용한다.
10. 각 실험은 재현 가능한 report를 남긴다.
11. Generated-content language 성공은 requested-language metadata가 아닌 actual
    body realization으로 검증하고, 불가능하면 explicit unavailable/degraded를
    성공 fallback과 구분한다.

Spatial entry controls retain the ordinary initial screen before selection.
Readable camera placement must expose admitted content even when the layout
origin is empty; script-free output retains an exact native location link.
No-JS browser controls inspect synchronous layout rather than awaiting animation
callbacks that disabled page scripting cannot schedule. Observer failures remain
separate from Product failures and keep their original streams and screenshots.
Entry obstruction checks intersect actual rendered wording/cards with the clipped
viewport, rather than treating blank SVG bounds as content. An actual-page positive
control and a test-only toolbar overlay must respectively pass and reject.

Maintained Wave 1 asset은 capability 기준 경로인
`rebuild/validation/repository-intelligence/polyglot-structural/`,
`rebuild/validation/canonical-context/portability/`와
`rebuild/validation/inquiry/frontier-resume/`에 둔다. Fixture catalog와 report
template은 각각 `rebuild/validation/shared/fixture-manifest.json`과
`rebuild/validation/shared/report-template.md`가 공동 소유한다. V01, V03와
V05는 path가 아니라 stable validation metadata와 report identifier다.

### Experiment language와 production language ownership

- Python 또는 다른 적합한 external language는 disposable feasibility
  experiment, fixture orchestration, external analyzer invocation,
  cross-language black-box comparison과 end-to-end harness에 사용할 수 있다.
- Rust는 production domain semantics, Canonical Context invariant, durable
  storage behavior, Inquiry transition, production serialization, production
  crash/recovery behavior와 production integration/property test를 소유한다.
- Python experiment를 Rust production behavior의 두 번째 long-lived reference
  implementation으로 유지하지 않는다.
- production 의미를 disposable Python prototype만으로 검증된 상태로 남기지
  않는다.
- V01 orchestration은 language-neutral black-box validation에 이점이 있으면
  external로 유지할 수 있다.
- V03와 V05 semantics는 production promotion 전에 실제 Rust production
  implementation을 대상으로 다시 표현하고 검증한다.

## 3. 검증 보고서 형식

각 실험은 다음 형식의 보고서를 작성한다.

```text
Validation ID and title
Status
Goal
Accepted decisions being validated
Input repositories and revisions
Environment and tool versions
Candidate approaches
Commands and configuration
Observed results
Coverage and failures
Performance and resource observations
Privacy and external transmission
Acceptance results
Known limits
Recommended implementation choice
Rejected alternatives and reasons
Reusable primitive decision
Decision revisit trigger status
Follow-up work
Artifacts
```

보고서에는 raw 전체 source나 secret를 복제하지 않는다. 필요한 artifact는 ignored experiment output에 두고 maintained report에는 path, hash와 요약만 기록한다.

### 3.1 Maintained final, provider qualification, V11과 documentation handoff lifecycle

Production/test candidate를 봉인하는 exact final, V11 acceptance와 그 결과를 해석하는
documentation conclusion은 서로 다른 책임이다. Maintained lifecycle은 다음 한 방향이다.

```text
implementation and focused checks
→ admission gate
→ exact final once and mapped-test confirmation
→ local product-backed Dogfood evidence rehearsal once
→ separately authorized production provider qualification once
→ same-session V11 once
→ sanitized evidence archive creation and independent verification
→ sanitized evidence capsule
→ independent documentation-only conclusion
```

`rebuild/scripts/validate admission`은 optional diagnostic/preflight다. Candidate
identity/cleanliness, required executables, disposable filesystem/runtime home,
bounded disk estimate, loopback, authentication material, network, model과 두
operator authorization을 검사한다. 성공은 `preflight_passed`와
`preflight_eligible = true`이며 authoritative `eligible`은 false다. Support는
`not_run`/`diagnostic_preflight_only`로 남고 exit 0은 cheap prerequisite 통과만
뜻한다. Gate는 이 artifact를 읽거나 신뢰하지 않으며 gate 직전에 standalone
admission을 실행할 의무는 없다.

Authoritative gate admission은 같은 cheap checks를 자체 실행한다. 하나라도
막히면 모든 support command를 `not_run`/`cheap_preflight_blocked`로 남기고
blocking check IDs를 기록한다. Final/rehearsal/provider/preflight/official V11/audit는
시작하지 않는다. Cheap checks가 통과한 경우 아래 deterministic support를 그
candidate revision에서 정확히 한 번 실행한다. Suite가 시작된 뒤에는 첫 failure로
중단하지 않고 모든 command의 stdout/stderr, numeric exit와 result를 보존한다.
Support failure는 `validation_failed`이며 Final을 시작하지 않는다.

| Local exact-revision owner | Preserved invariant/evidence |
| --- | --- |
| runner `self-test` | argv, streams, exit/signal/spawn truth, non-fail-fast aggregation |
| V11 `self-check` | required leaves/authenticated probe, recovery, credential audit, bounded execution and resource regressions |
| `gate-self-test` | blockers, one-call lifecycle, fresh Final selection, coverage execution and candidate continuity |
| `gate-entrypoint-self-test` | actual CLI in isolated candidates, dirty state, gate-parent Final binding and refusal controls |
| `evidence-archive-self-test` | real collector/sanitizer, bounds, membership/hash/mode/candidate and prohibited-content controls |
| report checker `--self-test` | report shape and capsule stage consistency, including contract-execution failure and skipped support |
| contract coverage + `--self-test` | required entrypoints, real non-ignored declarations and negative controls |
| architecture checker + `--self-test` | owner routing and cross-owner structural drift controls |
| realistic RI assertions | seven-language fixture matrix and absent/available external-corpus integration |
| Dogfood assertions | maintained contract checks, review workflow and one transitive harness self-test |
| Dogfood campaign self-test | collection/activation plus resume, realization, long-lived Project, repository state, task freezing and evidence controls |
| remediation integration | finite machine authority, attribution, immutable evaluation/lineage and certainty-based review routing through the inspection command |
| Dogfood rehearsal self-test | isolated stage/identity/privacy controls and actual child timeout/reaping; no full rehearsal |
| provider qualification `--self-test` | provider evidence/degradation and source-boundary controls |
| fixture checker | actual maintained fixture hashes/integrity |

The architecture checker validates repository-relative file links and preserves
missing-file rejection. A standard URI scheme is not a repository path, including
non-hierarchical `work:`, `mailto:` and `urn:` examples. This structural check does
not validate a URI destination or authorize a Product Work link; those identities
and authority remain with their normal Product consumers. Its fixture copier
uses the same classification, with positive URI and negative relative-path controls.

Qualification build inputs and outputs are owned by the maintained gate before
admission. Each invocation receives a new target and compiler/test identity
receipts; inherited diagnostic compiler/cache/output settings and ambient Cargo
configuration are refused. Runner children check the recorded source/configuration
and tool basis before and after execution. Installation and the actual-product
realization check select this Cargo invocation's JSON artifacts, never a hard-coded
prior target. Focused checks remain independently scoped and may reuse their own
targets. Producer/consumer links, contamination controls, original failed evidence
locations and the bounded unresolved scoped-check investigation are maintained in
[build-isolation.md](../../validation/end-to-end/multi-repository/build-isolation.md).
The original invariant rejection and the separately established diagnostic target
contamination are distinct findings; non-reproduction establishes no causal fix.

The multi-Work Git-boundary fixtures require Checkpoint call order when asserting
their expected latest Work and history. Their writing Store therefore uses an
explicit strictly advancing fixture clock, retaining system-generated identities,
real Git changes and all public-consumer assertions. They do not test monotonic UTC.
Product time is unchanged: latest still follows recorded UTC and identity, equal
instants remain equal, and late older records remain older. Keep independent event
ordering/tie/late-record controls. A diagnostic clock counterfactual demonstrates
the fixture premise, not the unknown exact clock/state of an original failed run.

The gate may select an already installed complete Rustup toolchain with
`--toolchain <installed-rustup-name>`. This is an owned execution input, not an
ambient override: inherited `RUSTUP_TOOLCHAIN`, flags, caches and configuration
remain refused before selection. Missing tools, paths and duplicate options refuse
before admission; the runner neither installs nor silently falls back. Private
context binds the canonical selection, actual Cargo/compiler/rustdoc/Clippy/rustfmt
and compiler-library bytes. Children verify those identities; portable evidence
retains only bounded names and hashes and the effective selection argument.
Same-repository nested gates of an explicitly selected parent inherit that toolchain
with a fresh target and cannot change it. The no-option default policy is unchanged.
Independent synthetic fixtures may explicitly leave the parent's
owned environment. Real installer/test/Clippy/fmt and contamination controls cover
these boundaries. An alternate toolchain requires fresh exact-candidate gate
evidence with unchanged commands, flags and acceptance limits; its success does
not diagnose or erase a compiler failure in the original environment.

Reconstruction CI also runs the runner/gate/entrypoint/archive/report self-tests;
CI is an additional execution environment, not the local gate's execution owner.
The gate does not reuse a different HEAD's CI or diagnostic result.

No separate Dogfood harness command repeats the harness already invoked by
assertions. Authority regression IDs are checked against that completed harness
result rather than rerunning their suite. Campaign owns current repository-state, task-freezing, evidence-control,
resume, document-realization and long-lived Project regressions previously
selected again by remediation. Assertions/harness own WorkflowTests, FrontierTests,
ContractTests and PolicyTests/FileBoundaryTests; remediation retains the distinct
MachineFindingTests. Gate self-test's former direct V11 required-step/credential
regressions remain owned by V11 self-check.

Final's existing all-targets/all-features workspace test command owns the formerly
repeated remediation Rust selections: operations `multi_work_project` and
`work_authority`, projections `current_work_flow` and `project_documents`, viewer
`viewer` (understanding, disclosure and bounded profile), and host `mcp` (Inquiry,
Decision and learning). These crates declare no package feature variants and the
removed filters/`--exact`/`--nocapture` did not add integration semantics. Final also
owns RI `realistic_qualification` and the injected structural adapter-failure unit
test. The external-corpus Rust run remains: its explicit
`VOLICORD_EXTERNAL_CORPUS_ROOT` supplies different evidence from the ordinary
workspace run. Official V11's Rust fixture-control invocations also remain because
they seed/inspect that journey's actual Runtime Home and Project.

Contract coverage is registration/execution evidence, not a semantic oracle.
Its maintained Viewer entries follow the current reader boundary: canonical
forgetting is observed through dependent article withdrawal, while mutations
remain in Operations/CLI/MCP. General readers explicitly leave Candidate
inspection NotRequested even when that unrelated store fails. The remaining
request-scoped Guarded HTTP writer has concurrent confirmation/source-uniqueness
coverage, and whole snapshots retain distinct Work destinations. Retired Viewer
management/inspection tests are not required entry points or compatibility gates.
The mapping's owner is `exact_candidate_final_workspace_tests`. Static inspection
accepts only direct integration-test declarations with plain `#[test]`, strips
comments/literals, and rejects ignored/conditional/nested/ordinary declarations.
After successful Final, the gate resolves each mapped source to one package and
test target in the captured Cargo metadata. The existing Cargo runner observes
each compiled test executable in the Final attempt and keeps its paired start
and completion receipts and test outcomes. When the executable exits, the runner
forwards the bytes already queued on its output pipe and leaves descendant
cleanup to the enclosing command capture. Forced cleanup makes the stage
ineligible even if the executable exited successfully. The gate requires exactly
one successful result for each mapped source and test name from that executable.
The capsule retains one normalized execution receipt per mapped target and
binds the coverage evidence to the candidate mapping, the captured metadata and
test streams, the target inventory, and the Final receipt scope. The independent
archive and later readers check those same bindings and recompute the receipt
digest referenced by each mapped test.
Missing or conflicting proof, an interrupted executable, or a result from
another target blocks qualification before either external stage.

Authenticated V11은 installed Codex CLI가 사용하는 OpenAI Codex service를 destination으로
하고, 세 target(`volicord`, `small-python`, `polyglot-medium`)에서 installed
`project_health` MCP tool을 선택하는 세 bounded turn을 purpose/scope로 하는 외부 전송을
필요로 한다. Gate의 explicit `--provider-model`은 background qualification과 세
인증된 probe에 동일하게 전달하며 host/global default model로 대체하지 않는다.
Official V11 run은 `--model`을 명시하고 missing/empty model이면 전송 전에 거부한다.
Intended transmitted scope는 bounded V11 prompt, Project identity와 tool
result이며 repository source body 전송은 의도하지 않는다. 이 전송에는 current
invocation의 exact assertion
`v11-openai-codex-project-health-three-targets`가 필요하다. Credential 소유,
`--external-network available`, sandbox escalation, 이전 session/report, 또는 Project
provider opt-in에서 authorization을 추론하지 않는다. Missing assertion은
`authorization_blocked`이며 operator prose나 credential content는 retained evidence에
저장하지 않는다.

`rebuild/scripts/validate gate`는 authoritative admission을 자체 평가하는 유일한 exact-final
entry point다. Admission이 통과하면 gate parent process는 admission에서 기록한 HEAD를
다시 확인하고 existing final owner의 ordered command vector를 정확히 한 번 실행한다.
그 호출이 직접 반환한 새 `summary.json`만 읽으며 older ignored artifact를 검색하거나
대체하지 않는다. 모든 exact command와 `failure_count = 0`, mapped-test execution을 확인한 경우에만 그 같은
HEAD에서 Product-backed `dogfood_rehearsal`을 정확히 한 번 실행한다. Passed rehearsal,
완료된 process teardown과 candidate continuity를 확인한 경우에만 separately authorized
production-provider qualification을 정확히 한 번
실행한다. 이 stage가 통과한 경우에만 final path와 HEAD를 existing V11 preflight에
전달한다. Preflight가 통과한 경우에만 official
V11을 정확히 한 번 실행하고 credential-retention audit을 수행한다. Final failure는
provider/V11이나 final retry를 만들지 않고, provider failure는 V11이나 final retry를
만들지 않으며, V11 failure도 final/provider retry를 만들지 않는다. Direct
`rebuild/scripts/validate final` invocation은 이 lifecycle을 우회할 수 없도록 거부한다.

Rehearsal은 첫 candidate 자원 관찰을 `actual-resource.json`에 보존한 뒤
measured/nonzero 조건을 검사한다. Partial, zero-sample, failed 관찰도 원래
ticks/samples/finite error를 보존하고 failure에는 status/count/code를 남긴다.
거부 뒤 Product teardown과 후속 provider/V11 중단은 유지한다. 별도 진단의
성공은 과거에 보존하지 않은 관찰의 원인을 확정하거나 failed gate를 복구하지 않는다.

초기 자원 관찰은 준비 coordinator와 분리된 기존 observer attachment process로
실행하며 원래 1초 window/250ms 간격, 전체 executable SHA, PID/start/Runtime
신원 검사와 measured/nonzero 조건을 유지한다. Producer는 명시적으로
`dogfood_rehearsal`을 기록하고 frozen campaign purpose 변경을 거부한다.
Parent는 child exit, candidate/Runtime/repository/path/purpose/cadence를 확인한
뒤에만 관찰을 사용한다. Observer CPU/RSS와 coordinator/launch 비용은 구분한다.
동일 관찰 안에서 전체 SHA를 검증한 executable은 device/inode/size/mtime/ctime가
같은 configured path와 `/proc` alias 사이에서 한 항목만 공유한다. 매 사용의 open
descriptor 전후 stat과 현재 path 신원이 일치해야 하고 변경은 재해시, 경합은 거부한다.
관찰 간 hash를 재사용하지 않는다. 매 sample의 PID/start/boot/path와 RSS 전후 검사는
유지한다. Window 시작·끝, sleep/tick scheduling, gap 한도와 partial 거부는 바꾸지 않는다.
Repository identity inventory는 기존 제외 디렉터리 진입을 prune한다. 허용 파일과
symlink-file 집합, 언어·문서 counts를 줄이거나 V11 workload/한도를 바꾸지 않는다.

Exact final의 command vector, ordering, invocation count와 orchestration owner는 이 단일
gate/runner에만 남는다. Final clippy command의 intended acceptance는 exit success에
더해 preserved stdout/stderr에 compiler/clippy warning이 없는 warning-clean result다.
문서, 별도 script 또는 later session이 exact final이나 V11을 복제·재실행하여
이 계약을 대신하지 않는다.
어느 stage까지 진행됐든 candidate identity가 있으면 gate는 bounded sanitized evidence
archive를 만들고 independent verifier로 검사한다. Exact final, V11과 credential audit
성공은 필요조건일 뿐이며 archive creation/verification까지 성공한 뒤에만 top-level gate와
handoff가 full readiness를 표시한다. Archive stage 전에는 retained capsule과 gate result가
`evidence_archive_pending`과 `phase_8_ready = false`를 기록하고, creation 또는 verification
failure는 대응하는 blocker를 보존한다.

Exact final은 그 HEAD의 production code와 tests가 통과한 candidate라는 사실을
봉인한다. 이후 V11과 credential audit이 acceptance evidence를 만들며, 나중의
documentation-only conclusion commit까지 exact-final candidate에 포함됐다는 뜻은
아니다. Documentation session은 copied capsule과 tracked maintained input만 해석하고
production/test code를 바꾸거나 final/V11을 다시 실행하지 않는다.

Gate는 numeric legacy version branch가 없는 현재 `validation_handoff_capsule` 하나를
stdout에 전부 출력하고 ignored `capsule.json`에도 쓴다. Capsule은 다음 bounded evidence를
보존한다.

- contract-coverage execution owner/status/mapped-test count from Final metadata and test output
- validated candidate HEAD, sanitized admission check name/status, pre-final candidate check와
  blocking classification
- 실제 Linux OS/release/platform, machine/architecture와 Python runtime identity
- bounded `--version` probe에서 얻은 Python, Git, Cargo, Rust compiler와 installed Codex
  CLI version 또는 probe별 explicit `unavailable`/`error` state
- reconstruction `Cargo.lock`, workspace `Cargo.toml`과 maintained fixture manifest의 path,
  SHA-256 및 V11 required fixture identity
- gate의 reproducible `argv`, technical external-network assertion, exact bounded
  authorization assertion ID, maintained destination/purpose/target/source scope
- exact final aggregate status/failure count/summary SHA-256와 command별 actual `argv`,
  outcome, exit/termination/spawn state 및 duration
- final artifact가 같은 gate invocation에서 생성되고 V11 preflight와 official V11에
  전달됐는지를 나타내는 artifact-flow fact
- V11 status/result SHA-256, fixture identity, required-step/status count,
  `phase_8_ready`, credential-audit count/result, target별 authenticated Codex
  classification과 reported active Decision revisit-trigger ID
- production provider qualification status/evidence SHA-256, exact provider/model/source
  scope, usable success/degradation outcome와 raw material non-retention state
- sanitized evidence archive filename/SHA-256/size/member count, independent verification
  status와 archive 이전 prerequisite completion state

Sanitized evidence archive의 current process representation은 payload마다 하나의
`sanitized_argv_policy`를 두고, execution마다 sanitized argv와 projected/redacted
argument의 index·classification·semantic role만 한 번 기록한다. Policy에서 생략된
argument-role entry는 approved structural token이라는 명시적 default이며 independent
verifier의 closed allowlist를 통과해야 한다. Exact raw argv는 ignored local execution
evidence에만 남는다. Builder는 tar를 쓰기 전에 모든 JSON member를 encode하고 manifest가
선언하는 256 KiB uncompressed per-member bound를 검사하며, verifier는 같은 선언과
bound를 독립적으로 다시 검사한다. 기존 512 KiB compressed archive bound도 별도로
유지한다. Verifier는 membership/hash/mode/size/candidate와 prohibited-content
integrity를 검사하며 Final, provider, V11이나 Product semantics를 독립 재실행하지
않는다. Technical qualification은 gate의 실제 execution evidence가 소유한다.
다른 process schema, numeric format branch 또는 legacy decoder는 두지 않는다.

Version probe는 fixed non-secret command만 사용하며 environment variable, home content,
username 또는 unrelated host metadata를 수집하지 않는다. Capsule은 Credential/API/session
token, `auth.json` content, credential content나 reusable fingerprint, source body, full
command log, raw provider payload와 private prompt body를 포함하지 않는다. 따라서 raw
`.local` evidence가 session 뒤 삭제돼도 copied capsule과 terminal gate result는 독립 conclusion handoff로
충분하며, ignored artifact의 cross-session persistence는 maintained contract가 아니다.

`check-validation-report`의 기본 one-report mode는 기존 generic report shape만 검사한다.
V11 documentation conclusion은 `--capsule <copied-capsule.json>`을 함께 전달하는 semantic
mode를 사용한다. Capsule과 `gate-result.json`을 같은 디렉터리에 복사한다.
이 mode는 terminal verdict와 capsule의 바이트 해시를 대조하고, raw `.local` artifact를 읽거나 추론하지 않고 capsule의
structured value를 report section과 비교해 candidate/environment/tool/dependency,
exact command/configuration, final/V11 hash와 count, credential audit, `phase_8_ready` 및
Decision revisit-trigger state가 실제로 기록됐는지 검사한다. Capsule에 value가 있는데도
version이나 command가 unavailable/not projected라고 대체한 report는 통과하지 않는다.

Semantic mode는 success 전용 capsule을 가정하지 않는다. 같은 현재 capsule contract에서
관찰된 stage를 admission status, blocker, final status, official V11 status와 same-session
artifact-flow fact로 판정하고 다음 evidence를 조건부로 요구한다.

- admission 또는 immediate pre-final check가 막히면 blocker를 뒷받침하는 sanitized check를
  요구하고 final/V11/audit evidence는 `not_run`과 truthful false flow로 둔다.
- final이 실패하면 exact final command/process/failure/hash evidence를 요구하고 V11
  preflight와 official V11 evidence를 허용하지 않는다.
- successful Final 뒤 V11 preflight가 실패하면 호출 영수증을 남기고 official V11은
  `not_run`으로 둔다. 보존된 응답이 후보, gate invocation, Final 경로와 해시를
  확인한 경우에만 Final 사용을 기록한다. 호출 횟수는 호출 영수증에서 계산한다.
- official V11이 시작된 뒤 실패하면 successful final과 same-session ownership, 실제 V11
  result/status/count, attempted target outcome과 credential-audit evidence만 요구한다.
- fully passed이면 exact final, 세 target, official V11, credential audit과 모든 artifact-flow
  fact에 더해 sanitized archive identity와 independent verification이 완전할 때만
  `phase_8_ready = true`를 허용한다.

아직 시작하지 않은 stage의 hash, command, authenticated target 또는 consumption evidence는
요구하지 않는다. 반대로 earlier-stage failure와 later-stage success를 함께 주장하거나,
gate-produced final 없이 V11 consumption을 주장하거나, required target이 빠진 V11 pass처럼
관찰 순서와 모순되는 조합은 거부한다. 별도 failure schema, numeric capsule version 또는
legacy decoder는 두지 않는다.

### 3.2 Validation responsibility and evidence reuse

Explicit private review code selection may attach complete regular-text files at
already recorded Work commit boundaries. The existing review index carries the
Work-scoped bodies and exact-current independent Git witness, with native artifact
hash binding rechecked in qualification and copied lineage. This supplements
post-hoc Source inspection only: original returned context, authority chronology,
execution and Human guards remain unchanged. Focused real-Git/corruption/bounds and
original-repository-unavailable checks own this optional path; existing technical
Product evidence and original eight conversations retain their recorded scopes.
See [recorded-code evidence](../../validation/dogfood/review-code.md).

This matrix owns validation responsibilities and reuse boundaries. A campaign ID,
session label such as “final”, or instruction-only preparation change does not
invalidate applicable evidence. Claims remain limited to the recorded candidate,
producing contract, inputs and environment; reuse never asserts an unobserved user
experience. A new candidate or invalid/inapplicable required technical evidence
still needs the authoritative gate in §3.1. Focused success is not an aggregate pass.

The execution evidence contract derives the command outcome from the observed
child exit, process-group cleanup, stop and stream binding. The gate runner,
collection recorder, CLI observations and rehearsal share that rule. The Final
command inventory has one owner. Archive verification independently reads the
retained receipts and applies the same capsule contract as terminal reuse and
report checking. An attempted qualification stage retains both capture-time
stream identities alongside its process observation. The archived wrapper
must retain the explicit termination field and agree with both identities.
The gate runner and independent archive verifier share the stage artifact routes
for rehearsal output, provider evidence, V11 output and credential audit input.
The archive binds the wrapper arguments to these routes before campaign reuse.
Successful execution requires both complete identities. Missing capture-time
identities cannot be reconstructed from a later read. The report checks its own
rendered assertions against the capsule. Campaign qualification reads the
independently verified snapshot and compares its published terminal record
without loading the live gate runner.
The authored roundtrip control runs real child processes to confirm clean and
nonzero exits, forced cleanup, timeout and lost or contradictory receipts. This
control supplies technical evidence about the boundary. Independent review
continues to evaluate each session's observed decisions and reader experience.

| Category | Claim and identity/environment scope | Reuse condition | Invalidation / new observation | Genuinely user-owned action |
| --- | --- | --- | --- | --- |
| Focused tests | Named checks on recorded source, fixtures, command and tools; support only | Relevant inputs and assumptions unchanged; retained numeric outcome and streams | Changed relevant code/fixture/tool assumption or missing/failed result requires that focused check | None for local checks; authorize any actual external transmission separately |
| Ordered Final | Exact clean candidate's ordered workspace aggregate and mapped test execution | Verified gate capsule/archive for that exact candidate and applicable producing contract | Different candidate, failed/tampered/missing aggregate or incompatible contract requires gate; similar binaries cannot establish candidate equality | Current transmission authority only if the replacement gate reaches an external stage |
| Formal rehearsal | Gate-owned local Product/collection/review/lineage and technical observer controls, bound to Final/candidate/executables | Same verified exact-candidate gate artifact, including current rehearsal contract and controls | Missing/failed controls, altered executable/source binding or incompatible producer; standalone diagnostic cannot substitute | None; authored fixtures supply no user or human outcomes |
| Provider / V11 technical checks | Recorded provider/model/source scope and three-target technical integration, resource budgets and credential audit | Applicable passed exact-candidate archive/capsule independently verified and consumed by `qualification_policy.verify_technical()` | Candidate/contract/binding/integrity failure or changed environment assumption limits affected claim; required replacement execution goes through gate | Explicit applicable current authority for future real transmissions; reading recorded evidence needs no new approval |
| Fixed browser / cost checks | Candidate-bound synthetic browser/render/profile measurements with recorded browser, driver, fixture and host | Exact recorded candidate and applicable fixture/tool/environment scope; retained artifact verified by its owner | Changed relevant candidate/browser/driver/fixture or resource environment requires affected supporting check; no claim of human experience | None for local support; personally observe actual Viewer separately |
| Current-installation smoke | Actual installed CLI/MCP/Viewer, Runtime, repository, host-shell permissions, trust and activation readiness | Installation/host/permissions/bindings remain applicable and actual activation is still observed in each raw session | Local permission, path, executable, Runtime or host change requires local readiness check; it does not invalidate unrelated technical claims | Grant repository/hook trust in the actual host; authorize intended target work |
| Target / task qualification | Exact target revision/origin/license/class floors and approved exact ordinary task bytes | Same qualified target and authorized task scope; existing approvals and adopted Purpose remain applicable | Changed target/task/scope or failed class qualification requires affected preparation; README never supplies Purpose | Select useful tasks, authorize changes and supply ordinary task/resume text; declare Purpose or its absence |
| Optional Naturalistic telemetry | Only actual candidate-bound per-instance samples and lifecycle/coverage in selected windows | Retain valid observation within its actual candidate/Runtime/window; never reuse V11 RSS as user-run telemetry | Default not selected retains initialized `not_observed` and null/unmeasured values. Selected but not started remains unmeasured; attempts preserve partial/failed facts. Malformed submission is rejected, never reset | None on default user-experience path; operator explicitly selects and runs characterization when desired |
| Raw integrity | Frozen task/session/activation/candidate, inventory, privacy and source binding of exact submitted bytes | Immutable same evidence set passes maintained integrity checks | Tampering, candidate/binary mismatch, malformed raw/resource evidence or changed binding rejects processing; fresh campaign needs fresh raw sessions | Perform actual authorized sessions and provide original captures; never edit historical evidence |
| Agent review | Independent evidence-grounded semantic judgment over exact evidence/rubric/policy identities | Same recorded judgment remains applicable to its bound inputs; preparation does not pre-award quality | New evidence or applicable policy/rubric change needs new append-only review; conflicts/high-impact gaps retain escalation | No substitute user judgment; actual independent agent assesses Learning, grounding and interaction coverage |
| Human observation | Scoped reader acceptance of a verified Viewer delivery and any detailed live claims actually assessed | Exact delivered evidence or captured live context and recorded human scope | Changed delivery, missing required locale or material conflict needs scoped observation or resolution | Confirm the inspected language and judgment once; use detailed captures for exact live claims |
| Final qualification | Exact candidate technical evidence plus immutable campaign, evaluation, reviews, topology and required human criteria | Maintained consumer verifies original inputs; copied lineage replays only packaged claims | Missing technical evidence stays `not_provided`/unresolved; verified failed evidence blocks; invalid/inapplicable evidence rejects. Required Learning/human/coverage gaps and hard findings remain effective | Explicit replacement/Phase 9 approval only after complete qualification; no such approval is implied by preparation |

After an original live campaign has been collected, a separate explanation-only
refinement may be materialized by `reprocess-collection` from that same original
live root. Verify its complete evidence set and require the exact same eight raw
input hashes. Seed only the new staging tree from its retained pre-collection
input; retain the collected source and all its artifacts as provenance. Never
reset the source to `pending`, relocate its repository/Runtime bindings, or count
later authored prose as first-output success. A previously reprocessed publication
is an output, not a replacement for the original live source. The run's existing
input and producer hashes bind this additional observation; no new conversation or
Product candidate is inferred.

Preparation and qualification consume retained evidence; neither invokes a nested
gate nor reacquires provider authority to read it. Preserve actual verifier errors
and prerequisite states. A successful archive check establishes recorded integrity,
not current host readiness, naturalistic adoption or human comprehension. Optional
telemetry selection is an operator preparation fact, not an evidence verdict; once
attempted, observation facts cannot be erased or relabelled as unselected. Frozen
campaign promises require a separate retained operator scope-change record rather
than rewriting manifests, task approvals or historical observations.

Current-installation readiness is owned by the existing Linux/Codex integration operator
path in [Linux setup](../linux-codex-setup.md). Generate actual integration before hook
review, satisfy only missing host trust/exact Runtime access, and run a scoped smoke in
that actual execution channel. `launch_readiness.py` retains minimal context in its existing
result: candidate/install/CLI/MCP route and bytes, relevant integration/permission config,
Runtime/store access identity and caller-observed host/sandbox/trust conditions. Hash-bound
stdout and numeric execution permit same-context reuse without Product execution. Relevant
scope changes rerun only that local smoke; unrelated task/config/campaign-label changes
require none. Local/elevated channels cannot attest default VS Code use; older evidence
without context remains a separate raw-host review, never a fabricated reused identity.
Unselected telemetry requires no lifecycle/PID/EOF/cleanup actions. Conflicting Runtime use,
wrong executable, required locks and actual connection failures retain independent blockers.
The changed remediation HEAD requires its own gate; later unchanged campaign preparation
consumes that candidate archive without a second gate. Support regression coverage lives
in the existing qualification/campaign consumers and leaves human criteria unresolved.

## 4. 실행 순서

```text
Wave 1 — Core feasibility
V01 Polyglot structural analysis
V03 Canonical Context and portable bundle
V05 Inquiry frontier and resume

Wave 2 — Quality and integration
V02 Semantic adapters
V04 Divergent bundle merge
V06 Source-grounded documents
V09 Recall and Checkpoint

Wave 3 — Trust and product operation
V07 Privacy and local-only mode
V08 Linux install and Codex integration
V10 Reusable process/filesystem primitives

Wave 4 — Combined acceptance rehearsal
V11 End-to-end multi-repository journey
```

V01, V03와 V05는 서로 독립적으로 시작할 수 있다. 목표 architecture를 확정하기 전에 Wave 1 결과가 필요하다.

## 5. V01 — Polyglot structural analysis

### 목표

Java, Python, JavaScript, TypeScript, C, C++와 Rust를 하나의 Repository Intelligence model로 표현할 수 있는지 검증한다.

### 입력 fixture

- Java Maven 또는 Gradle project
- Python `pyproject.toml` project
- JavaScript Node project
- TypeScript Node 또는 monorepo
- C CMake project
- C++ CMake 또는 `compile_commands.json` project
- Rust Cargo workspace
- 최소 세 언어가 섞인 polyglot repository
- 첫 structural 목록 밖의 텍스트 언어 repository

Fixture는 작지만 각 언어의 핵심 차이를 포함해야 한다. 이 deterministic
fixture gate는 adapter contract를 검증하지만 realistic repository generalization
evidence를 대체하지 않는다. Production qualification은 V11의 multi-file
single-language application과 medium polyglot repository에서 practical analysis usefulness,
cross-component grounding과 resource behavior를 별도 검증한다.

### 비교할 접근

- 공통 incremental parser framework와 언어별 query/normalizer
- compiler frontend 또는 언어별 parser를 직접 사용하는 접근
- 두 접근의 혼합

특정 library 선택은 이 문서의 계약이 아니다.

### 공통 내부 model 후보

```text
CodeEntity
- repository
- package
- module / namespace
- file
- class / interface / trait
- struct / enum / type
- function / method
- field
- test
- configuration
- document

StructuralRelation
- contains
- declares
- imports / includes / exports
- inherits / implements
- calls_syntactically
- tests
- configures
```

언어에 존재하지 않는 개념을 억지로 채우지 않는다. 언어별 extension이나 capability-specific property를 허용한다.

### 측정 항목

- known declaration recall과 precision
- source range 정확성
- stable entity identity
- package/module/file hierarchy
- import/include/export 관계
- test detection
- syntax error와 partial parse
- macro, generated code와 conditional compilation coverage
- incremental update 범위와 안정성
- polyglot normalization 난이도
- analysis 시간, peak memory와 output size
- parser unavailable 또는 crash degradation

### 통과 조건

- 모든 첫 structural 언어에서 known entity와 range를 재현 가능하게 추출한다.
- 언어별 unsupported construct와 coverage를 표현한다.
- 동일 snapshot을 반복 분석했을 때 안정적인 entity identity와 serialization을 얻는다.
- 변경된 file에 대해 전체 재분석 없이 affected derived state를 갱신할 수 있다.
- 한 언어 analyzer 실패가 다른 언어 inventory와 structural result를 무효화하지 않는다.
- first structural language set을 축소하지 않고 production 후보 architecture를 제시한다.

### 실패 시

- 언어별 adapter를 분리하거나 internal model extension을 추가한다.
- parser-only로 보증할 수 없는 relation을 capability에서 제거하고 semantic 또는 agent interpretation으로 이동한다.
- 모든 합리적 접근이 accepted structural gate를 충족하지 못할 때만 Q2 revisit trigger를 제기한다.

## 6. V02 — Semantic adapter normalization

### 목표

최소 세 ecosystem에서 definition, reference, type와 implementation 관계를 공통 semantic model로 정규화할 수 있는지 검증한다.

### 후보 입력

V01 fixture 중 analyzer 생태계와 설치 가능성이 좋은 최소 세 곳을 선택한다. 선택 이유는 다음을 비교해 기록한다.

- indexer 또는 language service의 maturity
- reproducible setup
- build 준비 요구
- offline 가능성
- result stability
- license와 distribution 영향
- Linux packaging 가능성

### 비교할 접근

- language server protocol 기반 query
- language-neutral code index format
- compiler 또는 native analyzer output
- parser structural result와 semantic result의 결합

### semantic model 후보

```text
SemanticRelation
- defines
- references
- resolves_to
- type_of
- implements
- overrides
- instantiated_by
```

### 측정 항목

- known definition/reference accuracy
- overload와 동일 이름 symbol 구분
- implementation/override 관계
- package dependency resolution
- incomplete build 또는 missing dependency degradation
- index 생성과 incremental update 시간
- output normalization complexity
- source snapshot binding
- analyzer diagnostics와 failure visibility

### 통과 조건

- 최소 세 ecosystem에서 fixture의 known semantic relation을 source range와 함께 제공한다.
- analyzer가 실행되지 않았거나 실패한 경우 semantic capability를 `unavailable` 또는 `failed`로 표시한다.
- semantic result와 parser structural fact를 별도 provenance로 저장한다.
- broken-build fixture에서도 가능한 capability와 누락 이유를 정직하게 제공한다.
- chosen adapters가 Linux distribution과 Codex journey에 현실적으로 포함 가능하다.

### 실패 시

- 첫 세 ecosystem 후보를 바꾸거나 adapter approach를 교체한다.
- semantic capability가 없는 언어도 inventory, agent_assisted와 structural mode를 유지한다.
- 최소 세 ecosystem gate가 여러 접근에서 불가능할 때만 Q2 revisit trigger를 제기한다.

Focused semantic-binding controls use the production Rust `semantic` tests and the
self-authored `semantic-binding/receiver.ts` runtime oracle. Keep top-level `log` and
`demo` on separate lines with matching arity: Node execution independently establishes
that `console.log` does not call the local declaration. Rust controls separately cover
Java/TypeScript/Rust lexical/member/module ownership, import aliases, shadowing, ambiguity,
unsupported binding, types/implementations/overrides, and valid local/qualified targets.
Search/grounding controls inspect real target, producer, uncertainty, diagnostics and exact
occurrence ranges. Superseded-producer fault injection is labelled synthetic; it verifies
unchanged historical bytes/identity, metadata/full-read stale state and fresh semantics
with structurally reused inputs. Public consumer controls must use normal analysis and
reading entry points with independent positive/negative expectations. Run only these affected
checks through `validate focused`; their numeric outcomes are supporting evidence, never
a rerun or replacement of historical V02, aggregate qualification or user acceptance.

## 7. V03 — Canonical Context와 portable bundle

### 목표

Repository Intelligence와 LLM 없이도 Project, Source, Question, Decision, Context Item과 Checkpoint를 durable하고 portable하게 보존할 수 있는지 검증한다.

### 필수 기능

- stable Project ID
- clone/path binding
- canonical record creation과 read
- revision과 supersession
- contradiction/review_due
- deletion과 minimal tombstone
- deterministic export/import
- schema/format version
- process restart
- crash/fault recovery
- derived state 완전 삭제 후 canonical read

### 입력 시나리오

- 새 Project 생성
- user Decision과 rationale
- source-grounded fact
- open Question dependency
- agent-authored Checkpoint
- record correction와 Decision supersession
- sensitive Context deletion
- 다른 path의 clone import

### 측정 항목

- transaction atomicity
- restart consistency
- deterministic serialization
- bundle size와 readability
- source ref portability
- deleted data 잔존 여부
- schema version handling
- derived index independence

### 통과 조건

- hard process termination 후 committed record만 복구된다.
- derived directory를 삭제해도 모든 canonical record를 읽을 수 있다.
- export/import 후 Project identity와 record relation이 유지된다.
- 다른 clone path에서 Source를 rebind할 수 있다.
- deleted sensitive content가 bundle, index와 recoverable log에 남지 않는다.
- legacy schema와 Runtime Home을 읽거나 참조하지 않는다.

## 8. V04 — Divergent bundle merge

### 목표

두 clone에서 독립적으로 바뀐 canonical context를 사용자 Decision을 덮어쓰지 않고 병합할 수 있는지 검증한다.

### 입력 시나리오

```text
common base bundle
├─ clone A: independent Context Item + Decision revision
└─ clone B: independent Checkpoint + same Decision semantic change
```

추가 conflict:

- independent record additions
- same-record non-semantic revision
- same Question state change
- conflicting Decision choice
- delete/modify
- supersede/supersede
- no source repository

### 측정 항목

- common base discovery
- automatic merge safety
- three-way presentation clarity
- conflict result portability
- branch relation
- Recall after merge

### 통과 조건

- independent additions는 안정적으로 자동 병합된다.
- semantic conflict와 delete/modify는 사용자 선택 없이 해결되지 않는다.
- conflict view는 base, A, B와 consequence를 설명한다.
- user resolution이 canonical Source와 함께 기록된다.
- source가 없어도 context conflict를 해결할 수 있다.
- merge 후 export/import와 Recall이 일관된다.

## 9. V05 — Inquiry frontier와 session resume

### 목표

material Question dependency를 단계적으로 제시하고 process/session 종료 후 같은 frontier를 복구하는지 검증한다.

### fixture decision tree

최소 다음 branch를 포함한다.

- repository fact로 해결되는 Question
- 사용자 가치 판단
- agent에 위임 가능한 implementation choice
- prototype이 필요한 UX choice
- 사용자가 모른다고 답하는 Question
- 상위 Decision으로 superseded되는 branch
- 독립 질문 batch
- broad feature Goal 아래 서로 독립적인 public API/failure choice
- broad reload Goal 아래 서로 독립적인 persistence/reload semantics
- actual outcome 하나가 반드시 함께 해결하는 legitimate coupled choices

### 측정 항목

- materiality classification
- fact research before ask
- dependency frontier accuracy
- user turn과 Question revision linkage
- recommendation와 user choice 분리
- terminal branch handling
- pause/resume
- answered Question repetition
- Engineering Choice identity completeness와 every-choice-to-one-dimension binding
- independent-choice collapse rejection과 symmetric complete coupling acceptance
- broad Goal이 subordinate observable/durable outcome authority를 대신하지 않는 counterfactual

### 통과 조건

- 현재 prerequisite가 해결된 Question만 표시한다.
- repository에서 확인 가능한 사실을 사용자에게 묻지 않는다.
- 사용자의 `delegate`, `research`, `prototype`, `defer`와 `out_of_scope`를 보존한다.
- process 종료 후 같은 open frontier를 복구한다.
- answered Question을 표현만 바꾸어 반복하지 않는다.
- 질문 수 상한 없이 모든 material branch를 terminal 상태로 만들 수 있다.

## 10. V06 — Source-grounded 문서 생성

### 목표

Canonical Context와 Repository Intelligence에서 네 필수 문서를 생성하고 각 핵심 주장을 source와 capability에 연결하는지 검증한다.

### 문서

- Project & Architecture Guide
- Decision Report
- Implementation Plan
- Handoff / Resume Document

### 입력

- 최소 하나의 단일 언어 fixture
- polyglot fixture
- partial/failed analyzer가 있는 fixture
- active와 superseded Decision
- latest Checkpoint와 open Question

### 측정 항목

- source citation validity
- structural fact와 agent interpretation 구분
- included Decision completeness
- coverage/known-gap visibility
- stale invalidation
- Markdown portability
- self-contained HTML
- Korean, English와 추가 사용자 요청 언어 output
- requested-language metadata/HTML tag와 generated body language의 분리

### 통과 조건

- 모든 핵심 architecture claim에 source 또는 명시적 inference marker가 있다.
- 문서 metadata에 Project, snapshot, Decisions, capability coverage, gaps, generator와 time이 있다.
- partial analyzer 영역을 complete로 표현하지 않는다.
- generated document는 명시적 adoption 전 canonical record를 변경하지 않는다.
- user-specified path가 없으면 Product Repository에 쓰지 않는다.
- Connected model이 요청 언어를 실현하면 generated body가 실제 그
  언어로 생성되고, 실현할 수 없으면 English body success가 아닌
  explicit `unavailable`/`degraded` result를 남긴다.
- Project Understanding body와 diagram이 required work/Decision/code/architecture meaning,
  fact/interpretation distinction과 inspectable relation-grounded topology를 유지한다.

### Focused Viewer reading foundation

Self-authored adversarial inputs belong to
`end-to-end/multi-repository/fixtures/viewer-reading/` and the shared fixture
manifest. Independent invariants cover exact identity selection before upstream
and presentation bounds, same-Work history, Goal-only/code gaps, Decision scopes,
Purpose absence, separate status dimensions, multilingual excerpts, missing
rationale and stale/unavailable/polyglot analysis. Rust projection and Local
Operations tests own production semantics. A disposable navigation prototype lives
under ignored `.local/`; reproducible inputs, generator and reviewed findings may
be maintained with the capability owner. Hand-authored explanatory examples are
prototype annotations and supply no canonical facts or human-observation claims.

Before read-path changes, use existing profiled focused workloads to retain HEAD,
fixture/test hashes, environment/tool identities, numeric execution/termination
and complete streams under ignored validation state. Retain a reviewed bounded
measurement summary; missing tools are measurement limitations. These samples
are diagnostic profiles, not a universal SLA or aggregate qualification. Run
owner/fixture checks and affected projection/Operations/Viewer/V06 targets through
`validate focused`, inspect every result, and keep each commit coherent. This work
invokes neither gate/direct final nor official V11/fresh naturalistic campaigns.

Focused question-answer replacement adds independent `answer-cases.json` claims
and explicit baseline reproductions in Viewer `answer_contracts`. At the starting
HEAD, all three product-entry-point reproductions fail: null result suppression,
current Work hidden beyond 64 IDs, and Korean Debug state output. They remain
ordinary regression checks after their corresponding replacements connected; the default
suite remains coherent. Full original reproduction streams and numeric exit 101 are
preserved by `validate focused answer-contract-reproductions-complete`. Source-rich
cases are synthetic new evidence; the generic implementation-changed input is
unchanged and cannot justify a feature explanation.

`work_explanation` tests cover preparation/record/read through public CLI and
Viewer, exact language/fingerprint/evidence roles, correction/conflict invalidation,
no-record versus NotRun, corrupt/non-current cache, explicit deletion and forgetting.
Fake realizations establish lifecycle only. The maintained fresh canonical fixture
seed plus public `work explain prepare/record` lets the current authorized active
host author actual responses from evidence, without preloading expected prose.
`work_explanation_browser.py` and the existing browser driver then check seven Work cases and two Decision cases
(audit-heavy search, reordered variant, independent CSV failure, limited generic result, damaged-download checksum, bounded queue retry failure, and unspecified maintenance)
in English and Korean. Required independent claims are visible before evidence opens;
generator uncertainty remains inspectable. GET-only navigation changes neither canonical
export nor provider/managed-record counts. Complete streams, exits, screenshots and
font hashes remain ignored artifacts. Korean-capable fontconfig is a required browser
prerequisite; DOM text success alone cannot establish readable Korean glyphs.
Reproduction commands and the selected mechanism are maintained in the Viewer README.
This is focused supporting proof, not an official V11, human assessment or gate.

Focused explanation-size support uses authored `viewer-reading/explanation-size-cases.json`
and `volicord-operations --test explanation_budgets`: actual binary prepare/record/status/
decisions for Work/Decision in en/ko, metadata-heavy 3,181-byte realizations and full
16 KiB responses whose retained envelopes exceed the former 128 KiB decoder limit.
Independent controls cover inclusive limits and one-byte excess, formatted input,
UTF-8/escaping, variable generator metadata, impossible metadata before generation,
stale plans, atomic rejection and a valid retry. Privacy short fields and content
have separate boundary/inspection tests. Viewer `work_explanation` exercises shared
answers, all documents and actual offline publication; `explanation_cli` exercises
real Product-backed Dogfood collection, correction and immutable historical/final
selection with the metadata-heavy fixture. These are structural support, not fresh
model generation, authoritative gate, measured Dogfood, human review or Phase 9.

The 2026-11-05 retained-read correction adds independent old-producer/current-reader
controls: original fingerprint/ID/prose/diagrams remain exact while new writes reject
old preparations atomically. `retained_read_tests` isolates dependency/identity/content
negatives and a retained envelope whose current producer preparation cannot fit.
Actual old-binary publications plus final CLI/MCP pages, Source reads and static
exports must cover the original rejected drafts, >=20% prose and >=50% critical-claim
growth, complete code, expiry within one live process, replacement, foreign selectors,
withdrawal/deletion/forgetting and unavailable evidence. Current response/retained
limits are 56,320/164,864; all other bounds remain independent. Complete original
streams, binaries, attempts, costs and receipts stay ignored; the maintained
[capacity report](../../validation/end-to-end/multi-repository/explanation-capacity.md)
separates structural results, current execution, earlier evidence and absent semantic/
human/official qualification. No producer limit is reapplied as historical freshness.

### Browser supporting observations under V11

The bounded `end-to-end/multi-repository/viewer_browser.py` runner and coupled
`viewer_browser_driver.cjs`, self-tests and Rust Runtime fixture own repeatable
browser support for current Viewer reading. Procedures/tool prerequisites are in
[validation README](../../validation/README.md#browser-support-for-viewer-reading-v11-owner).
This check uses actual CLI/server/snapshot entry points, independently authored
canonical/source expectations, both locales, 390/768/1440 base CSS-pixel widths,
native keyboard/disclosure/graph scrolling and actual 200% browser tab zoom.
It retains executable/candidate/fixture/environment identity, screenshots and
machine observations only under ignored paths. Five disposable HTML mutations
must fail for their intended geometry, identity, fragment or snapshot boundary.
Runtime-unavailable offline reads, canonical bundle equality and restored
analysis/source copies remain separate supporting facts.

Requested-section counts follow the current maintained Rust workload: Overview,
Work and snapshot each read Candidate Inspection once; Decision and Code do not.
The browser count manifest now matches the pre-existing Learning association read
contract (`db929dd1`); no production read requirement changed here. Named stage
ceilings remain unchanged. Their earlier zero Candidate-time ceiling for Overview
and Work does not qualify the added inspection read, so supporting browser runs
without timing enforcement report counts and observations, not named timing success.
Actual HTTP response completion, Rust server-render stage profiles
and browser input/two-animation-frame scheduling are separate measurement classes.
Native first-paint/first-contentful-paint marks and keyboard-navigation input-to-FCP
use browser time origins across document navigation. Disclosure frame observations
do not attest incremental paint completion.
No browser observation claims human responsiveness, complete accessibility,
semantic comprehension, a percentile SLA or Naturalistic MCP memory evidence.

This additional focused check is not registered inside the gate. Final technical
completion for this Viewer verification requires candidate-bound browser execution
as well as the repository-authoritative gate; either missing execution stays
blocked/unresolved. The gate remains the sole Final/provider/V11 owner with its
two current explicit transmission authorizations, capsule/archive and independent
archive verification. Fresh naturalistic sessions, independent semantic review,
direct en/ko human observations and explicit Phase 9 approval remain unchanged.

## 11. V07 — Privacy와 local-only mode

### 목표

external semantic provider 없이 핵심 기능을 사용할 수 있고, interactive host access와 background transmission을 구분하는지 검증한다.

### 시나리오

- semantic provider 미설정
- Candidate collection 활성/selected-scope opt-out와 pre-existing Candidate
- Candidate retention expiry, explicit deletion과 promoted Candidate
- Project opt-in 전 background analysis 요청
- opt-in 후 explicit scope 전송
- current production background semantic-provider dispatcher/transport의 실제 success request
- excluded file과 secret-like fixture
- annotation 삭제
- portable bundle export

### 측정 항목

- network/process observation
- transmitted path/source manifest
- exclude와 secret behavior
- opt-in persistence와 revoke
- annotation provenance
- Candidate retention/expiry와 opt-out state
- Candidate, annotation, canonical forgetting과 related Derived deletion propagation
- deletion completeness
- technical network/credential availability와 exact source-transmission authorization의 분리
- production provider request/result usability, provenance, retention와 transmitted manifest

### 통과 조건

- provider 미설정 상태에서 inventory, supported structural analysis, Decision, Checkpoint와 Recall이 작동한다.
- background semantic analysis는 명시적 Project opt-in 전 실행되지 않는다.
- 사용자에게 provider, model, source 범위와 exclusions를 표시한다.
- raw source body가 portable bundle에 포함되지 않는다.
- annotation 삭제 후 cache와 derived output에서 제거된다.
- Candidate opt-out은 selected scope의 새 automatic collection을 중단하고 existing
  Candidate를 explicit deletion/dismissal/promotion/retention expiry까지 inspectable하게
  유지한다.
- Candidate retention/deletion은 canonical target을 silent rewrite/delete하지 않고,
  canonical forgetting은 관련 managed Candidate/Derived content로 전파된다.
- 첫 replacement qualification은 mock/stub이 아닌 production dispatcher/transport에서
  최소 한 건의 usable background semantic-provider success를 보존한다.
- Project opt-in, network, authentication과 별개인 current-invocation exact
  provider/purpose/source-scope transmission authorization 전에는 dispatch하지 않는다.

### Maintained production-provider qualification

`rebuild/validation/privacy/background-provider-qualification/`은 V07의 production
dispatcher/transport evidence owner다. Maintained entrypoint는 network-free `--self-test`와
explicit `--live` mode를 분리한다. Live mode는 caller가 exact assertion
`openai-codex-background-semantic-bounded-rust-v1`을
`--authorize-source-transmission`으로 전달할 때만 실행한다. 이 assertion은 V11의
`v11-openai-codex-project-health-three-targets`와 다르며 서로 대신할 수 없다.

승인 범위는 authenticated OpenAI Codex service의 `openai-codex` provider, caller가
명시한 exact model, `qualify the bounded background semantic provider fixture` purpose,
`semantic_annotation` capability와 maintained one-file
`fixtures/bounded-rust/src/lib.rs` Source뿐이다. Harness는 승인을 생성하거나 저장하지
않고, missing/다른 assertion이면 fixture read와 live subprocess 전에
`authorization_blocked`로 종료한다. Sanitized evaluation은 request outcome, manifest
locator/byte count, snapshot/provenance completeness와 degradation classification만 보존하며
Source body, provider response body/event stream, credential과 raw provider artifact는
보존하지 않는다. Live success 뒤 missing configured executable을 사용한 독립 요청으로
`provider_unavailable`, `not_transmitted`, Guarded confirmation consumption과 local canonical
continuity를 함께 확인한다. Provider-side deletion은 unsupported로 남긴다.

## 12. V08 — Linux install과 Codex integration

Current V08 conformance runs executable invariants from the current candidate.
Historical commit subjects, changed-file whitelists and prior aggregate sentences
are not prerequisites. `historical_provenance.py` separately validates preserved
Phase 7 provenance; historical success never becomes current success. Actual
Work/Decision prepare/record/delete/readback in both languages is required in
addition to parser parity. Authenticated external probes keep their real authority
and environment prerequisites.

### 목표

clean Linux 환경에서 install, Project init, Codex 연결과 health를 반복 가능하게 검증한다.

### 시나리오

- clean install
- binary path와 permissions
- Runtime Home init
- Project init/bind
- install-only global-registration exclusion과 explicit repository-scoped Codex enable/disable
- trusted-project-owned setup과 `startup|resume|clear|compact` SessionStart activation
- Guarded confirmation의 current-host transport와 elicitation-unavailable fallback
- host restart
- health degraded/failure
- uninstall/reinstall

### 측정 항목

- required dependencies
- install artifacts
- startup time와 failure message
- adapter lifecycle
- exact confirmation request/revision과 user-response Source transport fidelity
- local viewer/CLI fallback equivalence
- process cleanup
- locale rendering
- task-oriented CLI discovery, repository-relative Project resolution, human-readable default
  output, explicit structured mode와 actionable error/next step
- ordinary command의 opaque Project-ID-free journey
- no legacy dependency or runtime access
- unauthorized second repository에 project-local Volicord config/hook이 없음
- hook matching/nonmatching execution 모두 Runtime Home과 canonical state를 touch하지 않음

### 통과 조건

- documented command로 clean install과 first Project journey가 가능하다.
- install만으로 user-global Volicord MCP가 생기지 않고, explicit enable 뒤 authorized
  trusted repository에서만 required MCP와 SessionStart hook이 발견된다.
- unrelated config/hook 보존, tracked/unowned conflict rejection과 exact disable removal을
  deterministic하게 검증한다.
- Codex가 high-level MCP surface를 발견하고 Recall/Decision/Checkpoint를 호출할 수 있다.
- authenticated activation probe의 plain repository request가 repository inspection 전에
  `project_resolve`와 existing-Project `recall`로 진입한다. Explicit `project_health`
  connection probe는 별도 deterministic subject로 유지한다.
- 연결 실패와 degraded capability를 구분한다.
- Current host가 Guarded response를 받을 수 있고, 받을 수 없으면 local viewer/CLI가
  같은 logical confirmation identity/revision과 Source linkage를 유지한다.
- uninstall/reinstall이 canonical user data를 조용히 삭제하지 않는다.
- active product에 legacy command alias, import 또는 migrate path가 없다.
- Bound repository의 ordinary CLI journey는 Project UUID를 요구하지 않고, ambiguous/
  unbound state는 explicit init/bind/select next action을 제공한다.

## 13. V09 — Recall과 Checkpoint 정확성

### 목표

첫 project-scoped request의 bounded Recall과 meaningful boundary의 Checkpoint가 실제 작업 맥락을 정확히 복구하는지 검증한다.

### 시나리오

- prior Decisions와 Checkpoint가 있는 fresh agent session
- unrelated greeting
- large context with truncation
- stale Source와 superseded Decision
- ordinary work with unrelated dirty changes
- canonical Work/Git independence: zero commits (including unborn HEAD), multiple commits
  inside one Goal, changing HEAD, distinct Works without an intervening commit, a later
  combined commit, overlapping paths and pre-existing dirty state
- fresh/resumed work에서 Recall 뒤 첫 ordinary repository write 전 Analysis Snapshot baseline
- current Goal/baseline에 bind된 typed Materiality Review, dimension별 disposition과 explicit
  executable path/component/work-context scope 뒤의 `ready_for_work`
- same Goal/baseline의 prior Engineering Choice Discovery, exact choice identity mapping,
  independent/coupled completeness와 effect-category non-authority
- inactive/explicit-active learning participation, independent routine/deliberation-worthy assessment,
  agent-owned Learning Deliberation과 user-owned Question priority
- equivalent successor Review의 unsupported routine/inactive reset rejection, supported prior revision inheritance, typed choice/alternative completion continuity, coupled artifact expansion과 reopened branch blocking
- unsupported deliberation-worthy-to-routine revision rejection, prior learning path preservation과
  Source-backed research/prototype 또는 exact current-user withdrawal/narrowing revision basis
- first authoritative review의 pre-mutation success와 post-mutation backfill rejection
- production/test/document multi-file executable scope의 first-Checkpoint success, parent-root
  descendant coverage, material expansion 뒤 rebind requirement와 changed-path late expansion rejection
- 한 Checkpoint의 multiple uncovered path/component/work-context가 current binding/review basis와
  maintained next action을 포함한 one-response diagnostic으로 aggregate되는지
- disposition, authority anchor, blocking readiness 또는 affected-scope applicability를 늦게 수정한
  dimension의 affected path가 maintained baseline/current evidence로 증명되면 later fact/agent/
  delegation/Decision/research/learning-ready meaning이 earlier work를 certify하지 않는 상태
- bounded work 뒤 처음 만든 Analysis Snapshot을 Checkpoint baseline으로 제출하는 rollout
- completed, paused와 handoff boundary
- verification pass, fail와 not-run
- pending/promoted/dismissed/expired Candidate와 Candidate Inspection degradation

### 측정 항목

Work/Git regression은 existing Production owners에서 disposable real Git repository를
사용한다. `volicord-operations/tests/multi_work_project.rs`는 exact Goal continuation,
work-scoped Decision/rejected cross-work application, Checkpoint history, fresh Recall,
CLI, Project Understanding와 네 document의 Work identity/Decision grounding을 각 Git
boundary 전후에 검증한다. `tests/work_authority.rs`의 grounded regression은 unborn HEAD와
multi-commit A, same-HEAD dirty B, same-path delta와 combined commit에서 actual Checkpoint
publication, baseline dirty evidence와 stable Goal identity를 검증한다.
`volicord-viewer/tests/viewer.rs`는 shared-path A/B를 dirty, combined-commit와 refreshed
HEAD 상태에서 읽어 separate Work card, state, Decision/Checkpoint membership과 no-mutation을
검증한다. 이 focused Product evidence는 Naturalistic Git qualification 또는 authoritative
Final/V11 gate를 실행하거나 그 결과를 대신하지 않는다.

- Recall selection precision/recall
- current-host turn의 behavior-changing Goal/Learning/Preference/Constraint decomposition과 fresh
  Recall recovery precision
- no-mutation property
- omitted count와 reason
- repeated Decision/Question rate
- dirty change attribution
- pre-write baseline/first-write/Checkpoint baseline identity ordering
- Checkpoint false-positive/false-negative
- work/verification/review state separation
- Candidate promotion authorization/disposition과 inspection attribute completeness
- fact/settled/delegated/exploratory/user-owned work-authority behavior와 false-authority rejection
- fact/settled exact-authority coverage, non-empty remaining-alternative rejection과 related
  architecture/convention evidence의 constrain-without-settle behavior
- hidden API/failure와 persistence/reload choice non-collapse, legitimate coupling과 trivial internal
  detail non-discovery
- `end-to-end/multi-repository/materiality_scenarios.py`의 installed-MCP 7-case matrix:
  tuple precedent만 있는 새 public result와 returned-versus-thrown failure는 invalid authority
  rejection → 실제 Question Candidate/promotion → presentation receipt → current-host response →
  Decision → ready → first affected write 순서를 검증한다. Exact accepted contract, applicable
  Decision reuse, exact delegation, unique mechanical fact, private helper는 추가 Question 없이
  진행한다. 이 matrix는 V11 Inquiry 결과의 필수 child evidence이며 isolated Runtime Home을 쓴다.
- 위 matrix와 Dogfood의 sanitized chronological-capture regression은 deterministic qualification이다.
  Authenticated V11의 project-health connection probe와 active model의 semantic ownership 품질을
  혼동하지 않는다. 실제 model의 자연스러운 ownership 판단은 newly gated HEAD의 fresh campaign에서
  별도로 평가하며 private evaluator label이나 정답을 model 입력에 넣지 않는다.
- normal-mode autonomy, active pending blocker/Checkpoint refusal, response-before-feedback ordering,
  select/delegate/skip/prototype/reconsideration terminal/research state와 restart reconstruction
- Candidate Inspection no-mutation과 failure isolation

### 통과 조건

- unrelated greeting에는 project Recall을 수행하지 않는다.
- first project-scoped request에서 bounded brief를 제공한다.
- active, stale, superseded와 unavailable context를 구분한다.
- existing dirty changes를 current Checkpoint 변경으로 포함하지 않는다.
- fresh/resumed meaningful work는 first ordinary repository write 전에 만든 exact Analysis
  Snapshot을 Checkpoint baseline으로 사용하며 first post-work analysis는 이를 대신하지 않는다.
- 단순 조회나 변경 없는 설명에 canonical Checkpoint를 만들지 않는다.
- new session이 goal, rationale, current state, open Questions와 next step을 복구한다.
- new session이 separately recorded canonical Learning, Preference와 Constraint를 role/Source basis와
  함께 복구하며 Goal-only turn에는 behavior context를 제조하지 않는다.
- Candidate Inspection이 existence, kind, provenance, collection scope, retention/expiry,
  promotion disposition과 opt-out state를 노출하고 read/failure가 Candidate를 mutate하지
  않는다.
- Restart 뒤 Materiality Review revision과 unresolved requirement가 유지되고, agent
  recommendation/library convention/implementation preference/fake delegation이 ready authority로
  바뀌지 않는다.
- Fresh resume에서 no-new-choice guidance가 retained Candidate inspection과 non-empty stable-choice
  re-evaluation 또는 verified-state read-only path를 직접 제공하며 invalid empty Discovery를 요구하지 않는다.
- Restart 뒤 pending Learning Deliberation은 pending이고 completed selection은 exact bounded
  implementation basis로 남는다. Delegate/skip은 Decision을 만들지 않고 prototype request는
  research state이며, user-owned outcome은 learning transition으로 해제되지 않는다.

## 14. V10 — 기존 process/filesystem primitive 재사용 평가

### 목표

기존 implementation에서 domain-independent primitive를 추출할 가치가 있는지 검증한다. crate 또는 API compatibility는 목표가 아니다.

### Process 평가

- child process containment
- timeout와 termination
- stdout/stderr bounded capture
- exit-status preservation
- child tree cleanup
- Linux behavior

### Filesystem/Git 평가

- path normalization
- symlink handling
- repository/worktree/clone identity
- dirty change observation
- source fingerprint
- atomic publication

### Storage pattern 평가

- transaction boundary
- crash/fault injection
- schema versioning
- repair behavior

### 통과 조건

- 필요한 primitive를 legacy workflow type 없이 정의할 수 있다.
- 새 workspace에 legacy crate dependency를 추가하지 않는다.
- moved/reimplemented code에 새 responsibility test가 있다.
- UserAction, Task, Write Ticket, Evidence, Guard admission 또는 legacy Runtime Home 의미가 유입되지 않는다.

### 결과 분류

```text
adopt_as_new_primitive
reimplement_from_behavior
reference_only
reject
```

## 15. V11 — End-to-end multi-repository rehearsal

### 목표

Installed Product의 deterministic integrated journey가 정의된 technical
invariant를 만족하는지 검증한다. Naturalistic work quality, context recovery의
실용성, Question relevance/necessity, interruption cost와 document usefulness는
Phase 8 repeated Dogfood와 qualitative review가 소유한다. Technical V11 성공은
Phase 9 approval이나 replacement passage가 아니다.

Official V11 실행은 3.1의 admission과 exact final을 통과한 같은 gate process/session만
소유한다. 별도 session의 prior final artifact를 preflight input으로 요구하거나
대체해서는 안 된다.

Official preflight and run independently require current `HEAD` to equal the
validated candidate exactly, with a clean tracked and untracked worktree. No
ancestor equivalence or validation-only dirty override qualifies. The current gate
parent issues a private Final binding (invocation, parent process, exact candidate,
artifact path and digest), inherited only by its preflight/run children. Both
commands validate the actual Final artifact against the runner-owned ordered
command vector and preserved command results. The runner seals the byte count and
SHA-256 of both stdout and stderr after process cleanup. Contract coverage,
rehearsal and V11 check those identities when they read the evidence. The archive
projects the same identities and verifies their agreement with the capsule.
Missing, fabricated, changed, or prior-gate evidence is rejected before V11 dispatch.

Preflight and official V11 also check the independently read, same-gate build
source and configuration snapshot, including tracked bytes hidden from Git status.
V11 records candidate, bound build input and Final observations at start,
completion and publication. Each observation retains its own verdict. The
published result and gate capsule require all three observations for readiness.
Gate consumption requires exact result candidate, Final path/digest and invocation
agreement. The gate records its candidate observations before Final, after Final,
after rehearsal, before V11, after V11/audit, before the archive and at terminal
publication. The archive, report and Dogfood reuse check the required sequence
and the candidate and worktree evidence at each reached readiness boundary.
The Final reader, report and archive check that every observed Final command is
ordered and contained within the aggregate's recorded time interval. Interrupted
Final retains the intervals of the attempted prefix. The archive then checks
serialized execution through the credential audit, the shared projected Final
reference, and the audit's exact official V11 output directory. A changed HEAD or
dirty worktree blocks readiness and archive promotion.

### 대상

1. Volicord 자체 Rust workspace
2. maintained 소규모 단일 언어 application fixture; technical V11은 scripted
   adapter/invariant rehearsal이며 실제 source/test/config behavior work는 Phase 8가 검증
3. 최소 세 언어, 문서/config, component boundary와 cross-language request/data
   flow가 있는 현실적인 중간 규모 polyglot repository

### journey

```text
clean Linux install
→ test-owned project trust와 repository-scoped Codex enable
→ Codex connection
→ Project init/bind
→ inventory and capability analysis
→ source-grounded explanation
→ Candidate collection, inspection and bounded promotion/disposition
→ evidence-appropriate inquiry behavior, including no Question when correct
→ ordinary work
→ exact Guarded confirmation and effect outcome where applicable
→ source-grounded Checkpoint
→ process restart and new-session Recall
→ Volicord target: continue exact Work A, author distinct Work B/C with new Goal,
  fresh Analysis Snapshot, resolved Materiality Review and grounded Checkpoint
→ reject Work A-scoped Decision on Work B without canonical mutation; record a valid
  B Checkpoint after rejection and preserve Project Purpose
→ read current/historical A/B/C Work identities through CLI/MCP and portable clone
→ bundle export/import to another clone
→ divergent conflict handling
→ correction, supersession and deletion
→ four document outputs
→ requested-language body realization or explicit unavailable/degraded result
→ one authorized production background semantic-provider success path
→ provider/parser/index failure recovery
```

Restart oracle는 fixture의 canonical authoring 결과와 pre-restart inspection에서
독립적으로 만든 expected Project/Work, Goal revision, Checkpoint revision/Source와
recorded action을 CLI·MCP 각각의 `selected_work.answers` 및 top-level `next_step`과
비교한다. Legacy Goal/Checkpoint가 맞거나 두 transport가 동일하다는 이유로 잘못된
shared answer를 허용하지 않는다. `RecordedNextStep` role/question, structured
`recorded_action`, exact record/revision/field/evidence key, Source scope와 일반 읽기
원문 인용이 일치해야 한다. Current generated `NextStep`은 별도 generated role과
Work/Project provenance, exact evidence 및 fixture별 독립 claim group을 검사한다.
그 검사는 known fixture의 bounded meaning만 검증하며 임의 prose truth를 입증하지 않는다.
Absent/stale/corrupt explanation과 canonical 행동 부재는 구분한다. Self-check는
설명 없는 행동, stale 설명, current paraphrase의 positive case와 top-level 행동 변경,
다른 Work, 같은 Work ID의 다른 행동, 누락·잘못된 revision/evidence, 복구 안내 대체를
각 transport 및 둘 모두에 적용해 full `verify_restart`에서 거부되는지 확인한다.
Typed Source/snapshot transport omission은 유지하되 generic marker로 minimum Work/
action/basis를 생략하거나 잘못된 identity를 통과시키지 않는다. Bounded lifecycle proof도
selected Work/action identity와 canonical action·ordinary quotation·top-level direction의
SHA-256을 독립 expected digest와 비교하며 원문을 portable report에 복제하지 않는다.
현재 self-check 진입점은 `harness.py self-check`이며 official V11을 실행하지 않는다.

Controlled derived-index recovery는 변경하지 않은 repository에서 repair 전후의
Canonical Recall 필드(Goal basis, Decision rationale, Checkpoint의 verification/review/
acceptance, 열린 질문, risk/assumption, next step 포함)를 그대로 비교한다. Source 목록과
상세 정보의 identity 일치 및 중복 부재, 기존 non-Repository Source와 유지된 Source의
provenance 보존을 별도로 확인한다. Repair가 새로 만든 Repository Source는 available/
current이며 새로운 observation basis를 가져야 한다. 복구 후 Recall의 Analysis Snapshot은
repair 결과와 일치하는 새 식별자와 current repository freshness를 가져야 하며, 같은
repository를 관찰한 capability의 state, coverage, diagnostics, uncertainty는 보존해야
한다. 관찰 시각과 snapshot 식별자 갱신 자체를 Canonical 변경으로 판정하지 않는다.
이 구분은 정상 갱신의 통과뿐 아니라 Canonical 내용, Source provenance, freshness,
capability/coverage 손실 및 불완전한 복구 증거의 거부를 self-check로 검증한다.
Recall의 명시적 transport omission은 capability 손실 자체가 아니다. V11은 corruption
직전 및 repair 직후의 같은 Project/Analysis Snapshot에 묶인 로컬 snapshot metadata에서
전체 capability 근거를 읽고, Recall의 표시된 값과 정확한 생략 수를 대조한 뒤 위의 보존
검사를 수행한다. 큰 분석 graph 본문은 이 metadata 검사에 로드하지 않는다. 확장 근거가
없거나 identity가 다르면 통과하지 않는다. Restart learning 검사는 현재 compact Recall
항목의 candidate identity, completed state와 `canonical_decision = false`를 확인한다.

### 통과 조건

아래 세 target의 required technical steps를 모두 만족해야 Phase 8 technical
entry가 가능하다. `acceptance-scenarios.md`의 naturalistic/qualitative 최종 조건은
Phase 8가 별도로 만족해야 하며 technical V11만으로 cutover gate를 열지 않는다.

`ordinary_work`는 ready-for-work materiality/learning result 뒤 disposable
`v11-ordinary-work.txt`를 일반 filesystem write로 만들고 `guarded.sqlite3` hash가
전후 동일한지 확인한다. 이는 ordinary write가 Guarded ceremony를 요구하지 않는
technical invariant다. 실제 source/test/config behavior 변경·검증, engineering
판단의 품질이나 의미 있는 ordinary work의 관측을 대신하지 않는다.

특히 Candidate collection/inspection/promotion/retention journey와 Guarded effect의 exact
action/target/effect/scope/revision/expiration match, user-response Source, single-use/reuse
rejection, no-dispatch-before-valid-confirmation, ordinary-action non-blocking 및
indeterminate no-silent-retry behavior를 같은 integrated run에서 검증한다.

The current internal V11 result uses schema 3, technical contract
`v11-work-continuity-1`, and workload identity
`three-target-installed-journey-volicord-three-work-1`. Historical schema 1
results remain historical; they do not acquire lifecycle evidence through
conversion. The V11-local required-steps-for-target contract owns 18 common
categories for each target and `multi_work_continuity` only for Volicord.
Thus current successful coverage derives as 19 + 18 + 18. Unknown, duplicate,
missing, or unexpected target/leaf combinations fail. Counts must equal actual
leaf statuses; aggregate `passed` and `phase_8_ready = true` require every
target-specific leaf to pass, maintained performance evidence, a completed
no-trigger Decision assessment, and authenticated evidence for each exact
Project. The Volicord leaf records bounded expected/observed restart, Work,
authority, canonical retention, CLI/MCP, and portable relations. The maintained
result validator rechecks these against raw public-operation observations;
capsule/report/archive verification rechecks the sanitized relation proof,
technical identity, and derived target coverage. A passed status or count alone
does not qualify. The gate consumes the maintained V11 validator rather than a
separate top-level success predicate. The gate validates and hashes the same
retained result bytes. A missing, unreadable or invalid result produces a failed
capsule with a bounded diagnostic, any available raw-byte hash and the independent
credential audit. Step and assessment claims are projected only from a valid
result. Credential scanning counts traversal and read failures, rejects linked
entries, and continues scanning the reachable parts of the retained directory.
The gate checks the audit kind and requires every required count to be explicitly
zero. A missing count stays unknown. Provider qualification validates the retained
evidence bytes and compares the command's report with that result. The provider
harness, gate, independent archive verifier, report checker and Dogfood reuse
use the same provider proof predicate. The provider harness verifies that the
maintained one-file fixture matches the exact candidate, decodes Cargo's output
with the strict evidence decoder, and records the candidate's source identity
and size. Successful evidence matches the candidate source, configured model,
positive transmitted bytes, and original size within the 4096-byte limit.
The portable verifier checks the evidence digest and source identity against
the retained candidate input inventory.
Provider, V11 and audit stage records show the reported verdict, bounded process
observations and the gate's effective verdict. An attempted stage requires one
portable receipt from its own wrapper. Independent archive verification compares
its child and wrapper exits, outcome, spawn and stop observations, and cleanup
with the capsule. Readiness requires a completed, cooperatively cleaned wrapper.
Archive verification hashes, parses, and returns the capsule from one bounded
regular-file read. Campaign preparation retains one verified technical
observation and checks the installed executable digests against that same
capsule. Replacing the input pair during installation cannot change the
evidence used by the preparation.
The final gate result is written atomically after the capsule. After syncing a
passing result and before replacing the pending result, the gate checks for
interruption and rechecks the verified archive, the candidate, and the bound
Final artifact. If any changed, the gate retains a blocked verdict and its
failed continuity observation. The gate and official V11 share a single-command
observation of HEAD and worktree state. Terminal publication also checks the
bound build-input bytes, executable modes, and configuration, including changes hidden
by Git index flags. Only regular files are used for these reads.
The terminal result binds the exact capsule bytes and mirrors its execution stop
and stage invocation counts. The independent archive verifier matches the pending
verdict to the archived capsule, checks the preflight wrapper for an attempted
preflight, and requires each path in the shared tool and rehearsal inventory exactly once.
Archive preparation, independent verification, report checking and completion
recompute the same technical prerequisites. A successful Final command requires
an explicit cooperative-cleanup receipt and successful child and wrapper exits.
The live Final handoff, portable archive, report and technical reuse apply the
same process rule after interpreting their respective receipt shapes.
A passing verdict requires a
completed Decision-register assessment with no active revisit triggers, along
with the required stage outcomes and same-session Final evidence. V11 reads
the register from the exact candidate commit. Its source digest must match
the candidate input observed by the gate and the archive's candidate file
inventory. The accepted Decision inventory and active trigger list must match
the facts derived from those bytes. A malformed Decision heading, an unknown
status or an unreadable register retains an unassessed result. Fenced examples
and HTML comments are excluded when reading the register's declared state. The
unresolved-question declaration occurs once in the register preamble with a
value. Each Decision has one status, and each accepted Decision has one
revisit-trigger declaration with inline or nested list content. A
readable but unassessable register retains its candidate digest, including for
an empty file. A null digest requires that the gate and archive have no bounded
register input. A result that conflicts with the candidate observation is
unusable. An unavailable V11 result retains a not-run assessment and null trigger
and source fields. An empty trigger list requires a completed assessment.
The archive and report also use the same stage and failure blocker validation.
Dogfood reapplies these checks when reading a retained verdict.
Capsule-backed reports compare exact field assignments in the required sections.
A value recorded for an unrelated field or a conflicting duplicate cannot
satisfy the reported claim.
Technical reuse
requires that result alongside the capsule and the independently verified
archive. These evidence readers reject duplicate object members and non-finite
numbers.
A pending result or an unmatched capsule cannot qualify. The gate retains a
local diagnostic verdict for interruption or storage failure during assessment
or publication and indicates the active phase. Command capture setup errors
identify the failed artifact before a child is created.
The rehearsal uses the same process success and cleanup rule as later stages.
The gate parses and hashes one bounded result read. Retained stdout and stderr
identities come from bounded regular-file reads. Missing stream identities
block rehearsal success and remain visible on a failed rehearsal.
Independent verification compares the complete rehearsal process observation
and stream identities with the retained wrapper.
If SIGINT or SIGTERM interrupts archive verification, the gate retains the
invocation receipt in its run directory, publishes a terminal verification
failure with the interruption and cleanup observation, and returns the signal
exit status. An interrupted archive is ineligible for technical reuse.
Signals during archive creation finalize a creation failure with the signal
exit status, even if archive bytes were written before the stop was observed.
An interrupted admission command, rehearsal, Provider, V11 preflight, V11 or
credential audit also stops the gate. The local capsule and gate result keep
the completed stages, the interruption with its process and cleanup evidence,
and the stages that were not started. After interruption in official V11, the
credential audit remains explicitly not run. These incomplete runs keep local
diagnostics without creating a qualification archive.
Final success likewise requires each ordered exact argv once, numeric exit code
0, succeeded outcome, and no spawn error or termination. The gate checks the
saved summary before issuing the Final binding. Missing, unreadable, invalid,
or mismatched summaries block later stages and produce a bounded diagnostic.
A SIGINT or SIGTERM during Final preserves the attempted command receipts,
the interruption and the ordered commands still unstarted. The gate publishes
that partial result and exits with the signal's status. A Final summary write
failure blocks later stages and retains the ordered completed receipts in the
failed capsule and its sanitized archive without claiming a persisted summary
digest. If Final was interrupted, the signal exit and ordered unstarted commands
remain available. Independent archive verification recomputes the command counts
and checks each portable command against the exact order and capsule receipt.
Final summary schema 2 records the runner's monotonic start and end times in
nanoseconds for the aggregate and each observed command. The same runner clock
orders the later gate wrappers. UTC remains in the receipts for display, so
a wall-clock adjustment does not invalidate serial execution. Missing or
reversed monotonic intervals, overlap and disagreement between retained
receipts prevent qualification.
Report and archive readers preserve the build-boundary refusal separately from
the child exit. Result readers bound file type and size before parsing, including
the larger bound for the official result's raw lifecycle evidence.
If a command receipt cannot be written, the gate retains the observed command
outcome separately from the persistence failure. A partial Final keeps its
ordered observations and unstarted commands and has no persisted summary
digest. A receipt write error during archive verification ends in a terminal
verification failure. Signals arriving during handler restoration are reflected
in command and aggregate receipts before the wrapper returns.

The bounded authenticated probe requires one completed successful `volicord` /
`project_health` call with exact Project arguments in structured Codex CLI events,
a completed turn, and a connected, healthy result with canonical/repository
availability. Started-only, failed, text-only, conflicting result representations,
and additional tool, shell, file-change, or search activity cannot qualify.
The maintained positive fixture follows captured `codex exec --json` events;
mutation controls exercise completion, identity, health, and action restrictions.
The dispatched prompt must explicitly require exactly one invocation, prohibit
repeat/retry/confirmation calls after either success or failure, and end the turn
with that one result. Restricting the tool name alone does not state this count
boundary. Two distinct calls with identical healthy results still fail; do not
delete an extra call or relabel its original run as passing. Instruction alignment
is not a guarantee of model compliance: the fresh actual transcript remains the
owner of the observed call count.

V11 and the Linux integration harness share bounded newline framing and response
validation. Request and response frames have a 16 MiB byte limit and each call
has a monotonic deadline (90 seconds for V11, 60 seconds for Linux integration).
Matching integer request ID, JSON-RPC 2.0 and exclusive valid result/error framing
are required; explicit RPC errors cannot be tool success. The measured call duration
remains independent budget evidence. Stderr is captured to a file to avoid pipe
backpressure. The Linux harness keeps the final diagnostics within a bounded
preview and reports the number of earlier bytes omitted. Linux command/MCP
sessions share bounded process-group ownership, including interrupted host startup
and descendants after leader exit. Incomplete process observations fall back to
checking group existence and cannot prevent a termination attempt. Recorder
evidence separates timeout or interruption cause, final
numeric exit/signal and cleanup completion. Both the Recorder and upper runner
require cooperative cleanup for command success. The upper validation runner
owns the command group too. On parent SIGINT or SIGTERM it stops the group,
records the request, the observed child
outcome and cleanup, then exits with the parent signal's exit status. A child
exit of zero with forced descendant cleanup is a failed wrapper outcome.
V11 admits CLI output only after a successful Recorder outcome. Initial reads
and replay verify the bounded stdout bytes against their receipt and use the
same JSON parser. Missing or changed stdout, malformed JSON, duplicate object
members and non-finite numbers are output errors. The process result and its
captured streams remain available as evidence. Project binding validates the
returned Project identity and exact clone path before dependent steps. An
unreadable diagnostic stream cannot substantiate an unsupported classification
by text.
Analysis and parser-degradation steps use `analyze --summary` for typed scope
outcomes and Project Analysis Snapshot identifiers under the existing stdout
limit. Full CLI analysis can retain all diagnostics and exact coverage scopes.
An output exceeding the reader's limit has a distinct diagnostic from a
stream identity mismatch.
Each target records progress by step. Invalid Analysis status fields fail their
step. An unexpected step exception retains preceding evidence, attributes the
error to the active step and marks unstarted dependent steps as skipped. Other
repository targets still contribute to the aggregate report. Each target closes
its outstanding MCP sessions before the next one starts and retains cleanup
outcomes for sessions closed at that boundary. Explicit closes and remaining
sessions use the same cleanup-confirmation rule. Unconfirmed cleanup fails the
owning step and disqualifies the V11 result.
The shared Candidate, Inquiry, ordinary Work and Checkpoint session records
each completed step before proceeding to the next one. A failure during
ordinary Work or Checkpoint preserves already recorded evidence.
V11 readiness rechecks the prerequisite process receipts for installation,
Project binding, analysis, derived repair, restart reads and portable clone operations. Required receipts
must explicitly confirm cleanup and be free from stop and output errors.
The V11 runner and gate share the expected prerequisite invocations for each
target. The gate verifies the exact argument vector and working directory
against the retained operation receipt under its own V11 output directory.
Receipts bind each captured stream's byte count and SHA-256 after process
cleanup. The gate verifies the retained streams and replays Project
initialization to confirm the reported Project ID and exact checkout path.
Portable clone verification checks the bind response against the expected
Project and destination clone during execution. The gate replays that same
check and compares the verified response with the reported binding.
The derived recovery control verifies the exact Project and Snapshot in the
isolated Runtime's managed Analysis directory before replacing its manifest
with the corruption fixture. Scope or identity failure leaves the entry intact.
The runner and gate share the independent V11 evidence validator. It replays the
authenticated probe against the configured model, exact Project, checkout, prompt
and Runtime. Direct and authenticated connections require healthy capabilities,
available canonical and repository state, and the target's isolated Runtime.
The direct process must exit zero without a stop or forced cleanup and confirm
process-group cleanup. Parent SIGINT/SIGTERM
unwinds this local boundary. Short fake-server/process regressions run within the maintained
harness self-check. Run `python3 -B rebuild/validation/linux-codex-integration/harness_self_test.py`
to check that a large stderr record retains the final failure cause.
Candidate dependency controls use the MCP close receipt for an established
session. On replay the gate checks the retained CLI Candidate and Canonical
reads, the response frame for the recorded Candidate request, and the same
cooperative close condition used by the original control.

MCP lifecycle registration and Viewer observations use the same Product-side
Linux executable and process identity reader. Validation observes and verifies
those bindings independently.

Immutable lineage publication verifies streamed input copies against the sealed
manifest before making the package visible. A source that differs while being
copied produces no successful publication.

Private result lineage uses the same 64 MiB limit as collection for retained
capture inputs. Review metadata and screenshot bindings retain their separate
32 MiB checks. Screenshot size and digest are verified against a stream before
the observed context is admitted.

The raw V11 credential audit compares whole auth material and individual known
credential-bearing values, including their JSON string spellings. Each authenticated
probe captures the actual staged auth before execution and refreshed auth before
cleanup in memory, audits retained artifacts, and records only safe counts/categories.
Streaming artifact reads catch values across chunk boundaries; retained symlinks are
scan failures and are never followed outside the artifact boundary. Invalid/unreadable
auth or retained artifacts cannot certify a clean audit. Temporary auth deletion and
sanitized archive verification remain distinct checks; no credential value or reusable
fingerprint is diagnostic evidence. Synthetic controls cover access/refresh/ID/API
credentials, compact/reformatted JSON, clean artifacts and refreshed staging values.

### V11 resource regression qualification

시간 경계의 단위·장기 이력 적용 여부와 로컬 명령의 caller-selected deadline은
[time-boundaries/report.md](../../validation/time-boundaries/report.md)에 정리한다.
고정 workload의 regression ceiling, 검증 watchdog, 개별 runtime 요청 deadline과
Source retention은 서로 대체하지 않는다. 아래 수치는 해당 여정의 기준으로
유지하며, 임의 크기의 장기 Project에 대한 일정한 latency를 보장하지 않는다.

Official V11은 `performance-budgets.json`의 maintained Linux regression ceiling을 함께
검사한다. 이 예산은 workload identity
`three-target-installed-journey-volicord-three-work-1`에 묶인다: MCP process high-water
RSS 4 GiB, manifest 파일 하나 2 GiB, analysis storage logical 2 GiB/physical 2.125 GiB,
Project별 첫 완성 snapshot 관측 이후 누적 증가 512 MiB, inventory/entity/relation item당
logical storage 2,048 bytes, V11 journey 15분, 개별 MCP RPC 90초. Absolute ceiling은
안정화되었지만 과대한 footprint를, normalized ceiling은
repository scale 대비 과대한 표현을, post-warmup ceiling은 full-copy 누적 회귀를 서로
독립적으로 거부한다. 이는 현재 three-target journey의 회귀 상한이며 일반 제품의
모든 repository에 대한 latency SLA는 아니다. 상한 초과 또는 측정 누락/오류는 functional
target별 필수 leaf가 모두 통과해도 aggregate readiness를 막는다. 변경 시 실제 원인과 근거를 검토하며
실패 실행을 통과시키기 위해 관측값에 맞춰 상한을 올리지 않는다. 이전 54-leaf 여정도
15분/512 MiB 예산을 사용했으나, 현재 55-leaf 여정은 별도의 workload identity와
독립적인 qualification contract를 가진다. 현재 여정은 Volicord의 실제 B/C Work
연속성 검사와 B/C의 완성 Analysis Snapshot 8개를 포함한다. 첫 clean-HEAD 실행은
모든 leaf를 통과하면서 1,026,151.145 ms 및 post-warmup 증가 763,064,961 bytes를
측정해 현재 상한을 초과했다. Analysis storage 최적화 후 같은 55-leaf workload의
clean-HEAD focused rehearsal은 836,349.979 ms 및 525,260,967 bytes를 측정했다.
이는 최종 gate qualification을 대체하지 않는다. 다른 여섯 상한은 그대로다. Workload identity가 예산과
일치하지 않으면 V11 실행과 독립 검증은 실패한다.

각 RPC는 monotonic duration과 Linux `/proc` VmHWM을 50ms 간격으로 관측하고 호출
종료 시 한 번 더 읽는다. VmHWM은 그 프로세스의 누적 high-water 값이므로 call-local
allocation delta로 해석하지 않는다. Snapshot publication 이후 manifest 수, graph scale,
전체 content-addressed tree의 logical bytes와 Linux allocated blocks를 검사한다. Project의
첫 완성 snapshot 관측을 warmup baseline으로 삼아 이후 최대 누적 delta를 별도로 기록한다.
빈 Project 디렉터리, 잘못되거나 incomplete manifest, referenced blob이 없는 publication은
baseline을 만들지 않는다. Current manifest의 identity/Project/metadata/count와 referenced
blob 존재를 확인하며 graph body의 content integrity는 production reader가 소유한다.
Normalized storage는 각 관측에서 Project의 전체 logical bytes를 그 Project의 완성
manifest들이 나타내는 inventory/entity/relation item 합계로 나눈 뒤 최대값을 보존한다.
다른 시점 또는 Project의 bytes/items 최대값을 서로 나누지 않으며 fractional ratio를
내림하여 ceiling 위반을 숨기지 않는다. Corrupt/incomplete bytes도 absolute storage와 이미
설정된 baseline 이후 growth에는 포함하며 완성 snapshot/item evidence를 대신하지 않는다.
Raw per-call 수치는 ignored evidence에, bounded aggregate/ceiling/verdict는 gate capsule과
sanitized archive에 보존한다. RPC argument/response나 Source body는 성능 기록에 넣지
않는다. 로컬 호출 기록에는 RPC 구간과 호출 후 스냅샷 관측 시간도 각각 기록한다.
전체 스냅샷 관측 합계에는 CLI 뒤의 관측도 포함한다. 기존 합격 판정은 전체 여정과
기존 호출 측정 구간을 사용한다. Self-check는 초과값, NaN, 측정 누락/오류의 거부와
실제 local process 관측을 검사한다. Storage fixture의 pre-fix 두 snapshot 1,656,908 bytes/unchanged delta 828,454
bytes와 post-fix 691,245 bytes/delta 332,517 bytes, 그리고 prior Volicord campaign의 최대
25,179,035,785-byte cycle을 threshold basis로 보존한다. Functional coverage, provenance,
freshness를 줄여서 이 상한을 만족시키지 않는다.

Fresh Source-bound snapshot마다 identity hash 순으로 structural/semantic graph를
재배열하면 unchanged input도 큰 value delta를 만들 수 있다. 현재 producer는
source 위치와 typed entity/relation key로 graph locality를 보존하며 identity와
provenance는 원래 관측 값 그대로 유지한다. `observation_ordering` test는 일곱
structural language와 세 semantic ecosystem의 새 관측 순서와 current binding을
검증한다. `analysis_storage_footprint`의
`repeated_polyglot_observations_keep_graph_locality_and_immutable_history`는 실제
Local Operations의 여덟 관측, 매회 재시작, ninth changed-input analysis와 모든
historical durable read/manifest byte equality를 검증한다. 이 Product test는
Final의 maintained contract-coverage map에도 등록한다. Prototype로 보존된 실패
snapshot을 재직렬화한 측정은 진단일 뿐이며 fresh clean-HEAD gate의 resource
qualification을 대체하지 않는다. 기존 V11 한도, observer, workload와 history
retention 조건은 그대로 적용한다.

Analysis publication은 shape header를 기존 allocation 안에서 완성하고 value/delta의
최종 길이를 미리 계산한다. Delta literal은 current value stream의 범위를 참조하다
최종 출력 때 한 번만 복사하며, raw blob은 압축 표현보다 작을 때만 할당한다.
Value base는 normalization 동안 packed 상태로 유지하고 delta 계산에서는 bounded
decoded chunk로 순회한다. Current chunk lookup, first-base occurrence와 exact byte
comparison을 유지하며 전체 decoded base를 두 typed graph/current values와 함께
보존하지 않는다. Chunk/operation lookup은 입력 chunk 수에 비례하는 request-local
scratch이며 요청 간 body cache가 아니다. MessagePack cache publication은 64 KiB
buffer로 compressor 호출을 묶고, buffer drain 실패를 publication 실패로 전달한다.
Complete blob decoder는 envelope의 decoded length만큼 할당하고 실제 길이와 EOF를 검증한다.
Value delta는 같은 envelope에서 직접 순회하며 literal을 64 KiB scratch로 복원
value stream에 넣는다. Decoded delta 전체를 base/output과 함께 할당하지 않는다.
Exact envelope length/EOF와 copy/literal/output bounds, short read 및 I/O failure를
검사한다. Bulk delta decoder는 test-only differential oracle이며 production read는
하나다. `streamed_delta_reads_match_bulk_bytes_across_short_reads`와
`streamed_delta_rejects_corrupt_lengths_ranges_eof_and_io`는 raw/compressed bytes,
empty/changed/repeated content, truncated/corrupt envelopes와 injected I/O를 검사한다.
Symbol 목록과 lookup은 동일한 immutable bytes를 공유하며 first-seen index를 유지한다.
Delta publication은 operation/range metadata만 모은 뒤 같은 wire bytes를 compressor에
직접 쓴다. Raw fallback만 decoded delta를 할당하며, 두 표현의 exact bytes와
round-trip을 `streamed_delta_matches_retained_raw_and_compressed_bytes`로 검증한다.
`analysis_io`의 exact shape/value/literal wire-byte, round-trip과 corruption controls는
이 메모리 최적화가 storage format, identity, provenance나 integrity 판정을 바꾸지
않는지 검증한다. 보존된 대형 Snapshot의 읽기 전용 encoding 비교는 supporting
measurement이며 새 clean-HEAD gate의 resource qualification을 대체하지 않는다.

Focused Analysis resource attribution and its normal/retained-large producer-reader
regression are documented in [Analysis resource pressure](../../validation/end-to-end/multi-repository/analysis-resource-pressure.md).
These supporting commands preserve exact input/output identities and failed
observations; they do not invoke or replace gate/Final/official V11 qualification.
`analysis_memory.py --binary-dir <pinned-bin-directory> --repository-revision <revision>`
uses the same seven-call local workload without installation/build during sampling.
It records exact supplied executable hashes; their profile must be established by
separate build receipts. Linux process CPU/I/O deltas and driver storage-observation
costs supplement the unchanged RSS/call collector. CLI setup remains separately
logged, outside the declared MCP lifetime, inside the focused wrapper duration.
The resource roundtrip's `VOLICORD_ANALYSIS_RESOURCE_PAIRED_READER=1` mode retains
one complete baseline while repeatedly reading a cache-absent current publication.
It checks the same complete graph/serialized-byte fingerprints and corrupt-blob
rejection as the durable-inspection mode. Normal cache misses and durable inspection
now share direct normalized shape/value decoding without a complete JSON buffer.
The direct cursor control delivers a typed prefix before consuming the complete
logical document, then rejects partial-document admission. Independent bulk/stream
JSON helpers remain test-only differential oracles. Exact length, schema, scalar
references, depth, trailing data, numeric/string type requests and overflow controls
apply to the production decoder, alongside mixed-value and real full-graph tests.
This changes neither the V11 collector, graph scope nor resource limits.
`VOLICORD_ANALYSIS_RESOURCE_PUBLISHED_CACHE=1` additionally publishes the current
streamed cache into the disposable copy and measures its consumer rather than
the cache-absent fallback. Input graph, retained original bytes, fingerprint and
corruption checks remain the same. Test-only allocation-stage receipts distinguish
normalization, shape packing, expanded base and encoded publication peaks.
Compressed reference scratch and shape-first finalization preserve exact
value-stream bytes; decoded delta scratch ends before competing complete
compression. Profitable large deltas are
chosen even when their saving is below one half; an incompressible 12 MiB control
checks retained-base selection, exact reconstruction and independent complete
fallback. The cache uses level 3 with the same 8 MiB long-distance window and both
retained cache identities. Unbuffered codec controls check exact current compressed
bytes and complete reads at levels 1 and 3. Retained-cache comparisons require
identical decoded bytes and unchanged original files; they remain diagnostics,
not a replacement for the current candidate's V11 measurement. None of these
changes raises a V11 or publication budget.

### Metadata accumulation diagnosis after selected-reading integration

The clean `b5d8c020459fbd6433e0225af178364055bdc83b` official gate completed
Final and all 55 V11 functional leaves, but failed storage growth:
570,699,530 bytes against 536,870,912. Duration was 785,236.113 ms,
MCP peak RSS 4,230,680,576 bytes and sampling errors zero; those ceilings
passed independently. Fifteen Volicord manifests retained 672,438,890 logical
bytes, including 481,526,223 value bytes, 69,544,404 metadata bytes and
107,350,714 bytes in the unchanged bounded two-item read cache. The independently
verified failure archive has SHA-256
`87b2cbb02888104a8f53881c82cc44f29ef23ab79210a2b7f328f6af97a0d837`.
This is a failed candidate, not technical readiness or human acceptance.

Read-only diagnosis reproduced exact existing delta bytes for an unchanged and
a changed retained input. Smaller chunks, higher delta compression levels and
8/32 MiB long-distance windows did not provide useful savings. Reclaiming stale
symbol slots helped unchanged input but increased changed-input delta cost;
none of these diagnostic alternatives is promoted. No workload, collector,
threshold, graph, source range, history root or cache retention changes.

On the exact retained 9,845,511-byte typed metadata JSON, current level 9 produced
4,636,321 bytes; level 15 produced 4,626,751; level 19 produced 2,074,040.
All restored bytes were equal. Local encode/decode observations were 212,
1,814 and 3,067 ms respectively; these utility measurements exclude Product
work and are not V11 timings or RSS qualification. Only metadata uses level 19,
after normalization scratch is released; the full graph/value codec remains
unchanged. The producer/reader resource regression additionally compares the
entire restored metadata JSON to the actual typed metadata. Preserved-large
roundtrips, downstream storage/health tests and a fresh exact-candidate gate
must establish its integrated cost; arithmetic savings on retained inputs do
not qualify a candidate or explain the historical `c4230e75` elapsed overrun.

Sequential before/after producer-reader controls also passed on the same complete
last retained failed-gate snapshot (manifest SHA-256
`1c00c2baa571afa0d09c25c6bfdeb55d9afda0ac7a310f6f5d27c010a145194d`).
The value blob stayed byte-identical, all 4,584 shape chunks reconstructed the
same complete graph, and restored metadata JSON was exactly equal. Metadata was
2,073,808 bytes for 9,847,772 source bytes. Corruption rejection and unchanged
original manifest checks passed. Debug-process high-water observations were
3,873,864 / 3,873,316 KiB, effectively unchanged; this is neither an official
RSS result nor elapsed-time attribution. Ordinary cache cleanup I/O overlapped
these supporting controls, so their durations are not an isolated comparison.

### Retained delta reconstruction under Checkpoint memory pressure

The next clean `54b0920c4743ff93881443de0da52c16c6f3d752` gate completed
Final, installed rehearsal, the bounded live provider and all 55 official V11
functional leaves. Duration was 757,573.206 ms and post-warmup storage growth
534,887,430 bytes, both within unchanged limits. MCP peak RSS alone failed:
4,309,311,488 bytes against 4,294,967,296. Sampling errors were zero. The first
4 GiB crossing occurred in `mcp-015`, call 17, `checkpoint_record`; that call
established a new process high-water mark rather than merely inheriting one.
Its baseline/current analysis path can read an intermediate retained snapshot
without a read cache. These observations do not establish a process leak.
The independently verified failed archive SHA-256 is
`082e39d784bf3bfe336a221167c351c6ee90c1cb32e775f0252f3d96a71442c0`.

The retained reader previously held decoded delta, complete base and output
value allocations together. On the same immutable last failed-gate input,
streamed reconstruction preserved the complete 361,085,926-byte output SHA-256
`91bb75d3f229dbd79183788d6bbb93df21e2d18ee7fce324171141129ae96310`.
An independent byte-level helper measured 956,380 / 697,224 KiB high-water RSS;
its bulk unpack helper differs from production allocation, so those are local
mechanism observations, not Product or V11 RSS results.

The actual release producer-reader control retained one full baseline while
reading the same complete current snapshot three times without a read cache.
Before/after both passed full graph fingerprints, metadata JSON equality,
corruption rejection and unchanged original-manifest checks. Maximum RSS was
4,162,968 / 3,889,292 KiB, a 273,676 KiB reduction. Input and produced manifest
SHA-256 stayed
`5c3f86fb4e6d82c1ba9e0410b30fa3490aecf2662e92816a874c0d0e5742a077`;
value/metadata identities and all 4,584 shape chunks were unchanged too. Builds
and other task-owned profiling/export work did not overlap these sequential
controls; OS caches were uncontrolled. This establishes the bounded read-side
allocation mechanism, not the entire Checkpoint peak or a new candidate's
qualification. A new clean-candidate gate must test every original limit and
the full workload; history/cache retention and schema/identity stay unchanged.

### Producer scratch after the streamed-delta gate

The clean `feb93f71fc5bf2c0656c416496b57bc3c697da63` gate again passed Final,
installed rehearsal, the bounded provider and all 55 V11 functional leaves.
Time was 772,140.601 ms and growth 534,658,349 bytes, within unchanged limits.
RSS alone failed at 4,311,257,088 bytes. The same `mcp-015` checkpoint call 17
established the first 4 GiB crossing. Its independently verified failure archive
SHA-256 is `3ca3e23f13e15a383980b440f2676350750a2e4bf268369b61539b396c0f4320`.
The earlier cache-absent delta-reader improvement did not qualify this normal
producer path; no candidate passes may be combined.

A full copied post-gate Runtime diagnostic executed Checkpoint analysis and
Analysis Snapshot publication three times, retaining the final work-authority rejection because
the post-gate source state no longer satisfied that old closure. It is not the
original successful MCP session or qualification. Stage observations identified
a 602,443,903-byte semantic identity JSON allocation and a second peak where
raw normalized shape, interned symbols and the final value stream overlapped.
The copied cache was prepared separately using the actual current codec;
later cache misses remained normal durable reads. Original inputs were unchanged,
other task-owned builds/profiles/exports did not overlap, and OS caches were
uncontrolled. Partial setup errors and all intermediate controls remain evidence.

The producer now counts the immutable semantic JSON basis and hashes its exact
length-framed bytes through a 64 KiB buffer on a second pass. Normalization keeps
all scalar references in compressed request-owned scratch, packs/releases the
raw shape before expanding values, and reserves the exact final value capacity
before writing its prefix. No scratch files, sidecars, graph omissions, versions,
history/cache retention changes, measurement-window changes or ceiling increases
are introduced. Independent old framed-byte identity oracles, serializer failures,
changed-length rejection and 65,537 seeded/unseeded references across 1/7/65,536-byte
input splits cover the byte and error boundaries. Full retained-input controls
must additionally preserve all graph/metadata/manifest/blob identities.

The full immutable retained-input control passed again: manifest SHA-256
`5c3f86fb4e6d82c1ba9e0410b30fa3490aecf2662e92816a874c0d0e5742a077`,
value and restored metadata identities, all 4,584 shape chunks and complete
graph fingerprints stayed identical. Producer-stage high water fell from
3,789,744 to 3,659,792 KiB. Whole-control high water was 3,889,292 / 3,890,404
KiB, effectively unchanged because later retained-baseline reads dominate;
the producer-stage reduction must not be relabelled as whole-control savings.

A separate installed public-operation control ran the maintained B/C Work path
against complete copies of the same post-gate history and the same isolated
repository. Both performed 19 MCP calls with no errors, recorded both Checkpoints,
and rejected cross-Work Decision misuse without mutation. The actual current
same-A-Work Decision was selected from canonical inspection; the post-gate
superseded Decision was not revived. Binding/current-Decision setup preceded
sampling. Before/after MCP peak RSS was 4,247,920,640 / 4,166,172,672 bytes;
elapsed observations were 258,862.484 / 190,124.198 ms with uncontrolled OS
caches. Builds, other profiles and exports did not overlap. This differs from
original `mcp-015` history and is not V11 qualification or causal attribution of
the whole elapsed difference. A new MCP process starts the control and CLI/MCP
readback follows recording; there is no post-record MCP restart. The raw local
label `restart-read` is retained with that explicit scope correction.

Supporting Checkpoint/public-operation measurements cannot qualify the candidate
or explain the whole historical `c4230e75` elapsed overrun. The final committed
producer still requires one fresh clean-candidate gate with the full unchanged
workload, every original limit and current bounded transmission authorization.
Neither technical execution nor a reference comparison establishes independent
first-reading, human/assistive acceptance or naturalistic campaign approval.

### Phase 8 naturalistic Dogfood qualification

Phase 8 is a fresh real-session campaign for one exact clean Product candidate.
The verified technical gate capsule and archive remain separate prerequisites for
replacement qualification. The campaign has three actual pinned repository journeys
(`volicord`, `small-python`, `polyglot-medium`), five ordinary Works
(Volicord A/B/C and A in each other repository), three same-Work fresh-session
resume pairs, and eight globally distinct fresh sessions. Volicord A → Resume A
→ B → C uses one workspace, Runtime Home, and Project with three distinct Work
identities and retained history. The other journeys have independent workspaces,
Runtime Homes, and Projects. No prior campaign's sessions or evidence are reused.

`dogfood-campaign prepare --campaign-root <new-private-root> --campaign-id <id>
--candidate-head <clean-HEAD> --repositories <repository-input.json> --tasks
<task-manifest.json>` reads five Work mappings before mutation. The task manifest
has exactly one `tasks` object keyed by maintained Work slot ID. Each Work maps
`start` to a UTF-8 file path; each Work A also maps `resume` to a UTF-8 file
path. The helper freezes the exact bytes in eight create-only operator task
artifacts, binds their lengths and SHA-256 hashes, pins repository identities and
revisions, creates journey workspaces and Runtime Homes, records session slots,
and writes the eight-entry run sheet. Task bytes must uniquely identify each
role within one journey. The five Work states are `frozen` before activation.
Preparation reads the repository manifest once and uses the resolved source
paths and pinned revisions for eligibility, cloning, and the retained manifest.
Repository structure and license hashes come from regular Git blobs in the
selected commit. Working-tree-only files, symlinks, gitlinks, and the established
excluded paths do not supply eligibility. Preparation checks each clean clone
against the recorded origin, revision and commit facts before publishing the
preparation. First activation checks the sealed manifest and preparation and
verifies that the qualified regular files are present in the clone's working
tree. Finalization and CLI observation read the sealed repository input.
CLI collection and reuse derive the evidence-set digest from the validated
bytes. Collection verifies the output and its source snapshot before publication.
Finalization publishes the exact manifest file before sealing its hash in the
inventory. A retry seals an existing unregistered file only after checking its
bytes against the manifest reconstructed from the same evidence.
Successful batch publication records the completed evidence
state for all five Works, including Works with a start session only.
Preparation assigns no expected semantic behavior, evaluator-private profile,
materiality quota, Learning obligation, provisional review, or semantic seal.
`prepare --gate-capsule CAPSULE --gate-archive ARCHIVE` consumes applicable
retained evidence and binds installed executable hashes. Preserve the terminal
`gate-result.json` in the capsule's directory when copying the evidence.
Preparation records `technical_gate`; absent inputs
are `not_provided`, failed supplied prerequisites and invalid inputs are rejected,
and no technical execution is started. Default `resource_observation: not_selected`
is recorded in existing preparation; `--observe-resources` records `selected`
without starting observation. The [responsibility/reuse matrix](#32-validation-responsibility-and-evidence-reuse)
owns what those facts establish and what must be newly observed.

`activate-all` verifies complete frozen preparation, exact candidate artifacts,
inventory, repository identity and task binding before enabling candidate
integration in all three repositories. Repository and hook trust remain explicit
user actions. The helper never starts Codex chats or answers Product Questions.
The operator sends each exact task from the generated raw `.txt` artifact in
its own fresh session and preserves eight raw rollouts. All task text is fixed
before the first session.

When first-publication reading is part of a campaign, include the authorized
edition scope in each frozen user task. At the first successful turn, preserve
the two Viewer exports and the canonical bundle together with the raw rollout.
`verify-first-reader-delivery` binds the original turn to its Project and Work,
checks the exact-language Work name, synopsis, body and Repository reading path,
and verifies any recovered completion against the original interruption and
fresh execution receipts. The bundle must contain the observed Work Goal and
the verdict records its byte hash. Recheck the same prefix against the final rollout.
Keep missing editions or recovery evidence visible in the first-turn result
even if a later turn supplies them.

Collection seals a metadata-only index of first publication IDs per Journey,
subject and language in committed order. Index schema 2 binds each permitted
prose and diagram projection to its exact Product-computed body digest.
The candidate supplies first-edition metadata through its scoped publication
index with the same ordering as the exact evidence read. Provider history is
outside this dependency view. The exact read binds the first identity and body
digest. Its schema 2 receipt also echoes the immutable publication metadata.
The candidate applies its publication and Source authority checks at collection
and again at ZIP export. Export includes a body only with the sealed digest.
Collection and export keep verified batches when another batch fails to run or
returns an invalid receipt. Each affected first-edition identity carries an
unavailable reason. If a Journey's Runtime cannot be read during export, its
affected editions are unavailable and the archive still includes the other
Journeys. The collection and original candidate bindings remain mandatory.
Direct collection and reprocessing use the same post-session process recorder
for context export, documents, Viewer snapshots and explanation reads. Their
results require the recorder's successful outcome, including completed cleanup
within the execution policy. A timeout remains a failure when a process has
already written output and later returns zero. The collector seals admitted
stdout, stderr and process metadata together after a receipt is complete.
Campaign CLI observations, post-session reads and the V11 command recorder
share process-group ownership. SIGINT and CLI SIGTERM are recorded while
starting, waiting or cleaning up a command. Repeated signals do not interrupt
that cleanup or its receipt. Interrupted post-session reads retain the record
in private local diagnostics before propagating the interruption. CLI
observations read the retained streams only after confirming group cleanup.
The CLI observation and publication receipt use version 3. They preserve the
process exit, timeout or signal, group cleanup and resulting outcome through
publication and reviewer preparation. Forced cleanup or timeout prevents a
successful command outcome even when the child exits zero. For
output above the collection limit, the collector attempts to retain the full
streams privately.
The collection seals the failed limit, full stream lengths and hashes,
process outcome, and local retention outcome. A private storage failure keeps
the bounded receipt available for evaluation and copied lineage.
Reprocessing a collected source preserves these original bindings. Independent
verification compares the output with the retained source bytes or the
deterministic conversion for an earlier index format. Historical
first-edition identifiers without a sealed body digest remain unavailable for
body export. A candidate without the Product read reports unavailable evidence.

Current capture admission is Codex-only and recognizes the maintained JSONL rollout
schema: one leading `session_meta`, consistent nonempty `id`/`session_id`, absolute
cwd, typed source/originator/client-version/thread metadata and task lifecycle.
JSON decoding errors, including excessive nesting, remain scoped to the affected input.
The bounded decoder uses physical line breaks in the UTF-8 bytes, retaining
Unicode separators inside JSON strings. First-completion verification uses the
same event boundaries to hash the original byte prefix through the terminal event.
Neither a filename nor one source/originator pair establishes Codex provenance.
Both Codex CLI and the VS Code extension qualify through the same contract.
Raw source, originator, versions, thread/source metadata, provider/model, session
and cwd remain verbatim in immutable raw bytes; bounded metadata observations are
also retained per session. UI surface remains `unknown`: these raw labels are not
an independent UI oracle. No non-Codex parser or host abstraction is provided.
Fresh user-thread identity, exact frozen first-turn transport identity, repository,
Runtime Home, campaign/candidate-owned MCP and actual SessionStart activation remain
required. Static integration is rechecked at collection; it does not attest that
the host executed the hook. Native non-Codex or malformed captures remain rejected.
This is cooperative host-recorded evidence, not a cryptographic host attestation.

A `task_complete` or `task_completed` event with a non-null `error` records an
interruption, not successful completion, even when commands earlier in that turn
passed. Original error bytes remain unchanged. A later successful turn uses the
existing recovered-work contract: fresh verification and a successful terminal
Checkpoint must follow the interruption. A scoped check can establish fresh
verification when an exact native CLI or MCP receipt records a successful
process for the same Work and the later Checkpoint names that Source. Full
verification still reconciles the Source with the sealed canonical run. A
terminal event name, a frontend exit or a later readback cannot upgrade the
failed turn. Existing lifecycle states
and capture formats suffice; no canonical or review wire schema changes follow.

Naturalistic shared recorded-action inspection separates visible contradictions
from exact Product transport omissions. A valid same-field terminal facts-suffix
marker, whole `facts` field marker, or whole `recorded_action` basis marker records
unobserved evidence; it cannot establish action correctness or genuine absence.
Visible Project/Work/Checkpoint, direction, quotation, role and key contradictions
remain hard. Foreign, malformed, unmarked and misplaced omissions do not excuse
missing required meaning. The shared result carries errors and omissions separately;
Naturalistic observations retain omissions as limits, while the fixed V11 restart
oracle rejects either. Preserve original false-blocked evaluations and append
corrected unchanged-original collection/evaluation; no Product replay or schema change.


`collect-batch` maps all eight rollouts before publication. It checks host
provenance, exact frozen first-turn transport identity, workspace and descendant
revision, distinct session IDs, actual SessionStart activation, same-Work
start/resume Project and Work identities (a resume may use its structured
canonical Recall checkpoint Work ID without writing a new Checkpoint; any new
Checkpoint must agree), Volicord one-Project/three-Work
continuity, cross-journey isolation, candidate artifacts, raw hashes and
destination collisions. Git collection supplies factual review evidence and imposes no
Work commit or clean-boundary policy. Zero commits, multiple commits within one Work,
dirty state carried across distinct Works, a later combined commit, and fully reverted
observed paths remain collectible. Work identities still come from exact canonical
Goal/Recall/Checkpoint evidence; commit count, path overlap and revision intervals
never create, merge or split Works. The pinned baseline and known session/final HEADs
remain repository-history-bound; absent raw Git metadata is explicitly unknown, and
session revision chronology is observed rather than enforced as Work lifecycle.

Repository qualification and journey collection check the physical file type and
Git's owner-executable mode even when repository configuration suppresses these
in ordinary Git status and diff output. Both also check index paths marked assume-unchanged or
skip-worktree against their regular worktree or symlink observations and indexed
blob identities. Only a verifiable clean checkout can pass initial activation.
Journey collection records the reasons and byte comparison in the sealed state
and Git observation. A confirmed difference is dirty. Missing evidence or
differing bytes that Git may normalize yield unknown cleanliness when there is
no confirmed change. The check leaves the index and worktree untouched and
does not run conversion filters to settle the comparison. Raw session Git
command observations retain their original scope. Older retained records
preserve their original Git status basis.

Collection and live publication verification bracket two patch reads with
byte, type, and mode observations of the tracked and attested untracked
paths. They open repository directories without following symlinks. Each
regular file's type, executable mode, and bytes come from the same open
descriptor. The reader hashes the bytes in bounded chunks and rejects changes
detected during the read. A cyclic symbolic link is classified as a repository
integrity rejection at collection and publication. A dangling in-scope link
can be recorded by its link text.
After rereading the files, they recheck HEAD, status, index, flags,
and the untracked inventory. This catches a new path created during that
read. A missing or different observation fails the capture even when
Git's status code is unchanged. These checks observe changes across reads
without locking other writers. Rehearsal input generation and repository
qualification read the same exact Git origin value, including trailing
whitespace and the explicit absence of an origin.

Private reconstruction applies the staged and unstaged patches to a disposable
Git index. It compares the staged index and the final tracked paths, modes and
blob hashes with the retained evidence before publishing. Files whose worktree
representation cannot be reconstructed from these patches block the ZIP.
Approved untracked additions to the ZIP must be regular files. An unchanged
untracked symbolic link retains its observed type in campaign evidence and
receives an unsupported-type error from the private exporter.
The exporter checks each included name for UTF-8 representation before preparing
the ZIP and reports an unrepresentable path. The original Git filename bytes
remain recoverable from retained evidence, including evaluation and portable
result lineage. The exporter streams each verified untracked file from the same
descriptor-based reader directly into the staged ZIP. Regular file contents
are processed in bounded chunks in collection, ZIP writing and ZIP verification.
The prepared ZIP must contain every expected member with the verified bytes and
applicable file mode, and pass ZIP integrity checks.
When requested inside the checkout, the pre-publication recheck omits only the
publisher's exact untracked staging member. Other changes to the frozen checkout
remain visible to that recheck. Git's output path terminator is removed without
stripping bytes from the path itself.
An interruption or mismatch before publication leaves the destination available
for retry, and the final publication cannot overwrite a competing result.

The retained `repository_revision_lineage` surface contains `baseline_revision`,
`repository_start_state` from the pinned clean clone, `ordered_session_revisions`,
`session_git_observations`, `dirty_carryover`, `commits`, `final_revision`,
`workspace_clean` and exact `repository_state`. Per-session observations retain raw
capture/session identity, start HEAD when supplied, optional structured status/HEAD
execution with output hash and numeric outcome, terminal end HEAD/status when known,
canonical-baseline dirty paths when observed, changed paths, commits to the next
observation and net committed-path correlation to that observation and journey final.
Commit records preserve revisions, parents and changed paths without assigning Work
ownership. Correlation uses exact net tree delta with rename leaves and no pathspec
expansion; missing or reverted paths are facts, not admission failures. Dirty carryover
matches previous observed paths against the next captured baseline's dirty paths,
with explicit unknown state when unavailable and no actor/hunk attribution claim.
Journey-final `git-observations.json` is inventory/hash-bound and selected as a
`repository_state` reviewer surface even without a machine evaluation or raw-rollout
selection. It exposes the retained Git facts and limitations without patch/source
bodies. Its content must agree with the evidence-set observation at publication and
historical verification. The original Git workspace is not needed for later review.

An optional exact status/HEAD command is recognized:
`git --no-optional-locks -c core.fsmonitor=false status --porcelain=v1 --untracked-files=all && git rev-parse HEAD`.
It is never required. Dirty output is valid; malformed, indeterminate, wrong-cwd or
stale observations cannot manufacture terminal cleanliness. Git inspection and
commit housekeeping never substitute for Product verification.

The run sheet delegates Git policy to the user's task and repository/workflow
instructions. Current maintained evidence has no deterministic commit-requirement
record, so the machine emits no "repository requested commit but none observed"
claim. Post-hoc qualitative review assesses that compliance from actual authority
and task-completion evidence. The `git_history_observation` finding is always
`advisory`; confirmed Git observations and absent observations are distinct, and
neither can override raw/candidate/session/Project/Work/privacy integrity failures.

Collection observes and retains the
final Git state without changing it; ignored content remains outside attestation. Journey-final canonical
bundle, documents, Viewer snapshot, Runtime and activation summaries, and
repository-state evidence are inventory-bound. Publication is immutable and
atomic. A failed collection cannot be converted to qualified evidence by
qualitative prose or retrying inside the same campaign.

#### Immutable retained-observation collection

`reprocess-collection` is a validation-code correction path for one retained,
pending source campaign. It does not execute new measured sessions, change the
observed Product candidate, repair source metadata, or reuse sessions for another
Product. The source campaign JSON hash is an explicit input. Inventory, frozen
tasks/descriptors, eight raw inputs, activation and Project/Work identity are
verified before materialization. Source observations, including unindexed retained
operator/steward artifacts and explicit rejected-attempt inputs, are copied with
exact byte/hash identities. Source files and collector dependencies are rechecked
before publication; drift rejects publication.

Collection resolves a Work's identity from its successful canonical Goal receipt
or Checkpoint, and a resume's selected Work with a consistent Recall Goal basis.
A present Checkpoint must still match that Work; absent or malformed fields and
conflicting Goal/Checkpoint identities remain integrity failures. An explicitly
null Checkpoint does not erase a valid selected Work. Identity normalization does
not supply a successful start handoff or resume continuation: those existing
behavior checks retain missing-Checkpoint failures and their original evidence.

Activation timing distinguishes typed host setup from actual work. Bounded
`additional_tools` definition catalogs and same-thread/same-workspace
`thread_settings_applied` envelopes may precede the repository-bound SessionStart
marker. Closed shapes, tool-definition kinds and thread/workspace bindings are
validated; these records never supply the marker themselves. Unknown or malformed
pre-marker activity remains indeterminate, and missing, late or conflicting
activation retains its original failure classification. Collector-only recognition
fixes use retained-observation reprocessing with the original Product candidate
and raw bytes; they do not require replaying the user's measured conversations.
A complete `<INSTRUCTIONS>` segment under either `# AGENTS.md instructions` or
its path-qualified heading may accompany the environment block in this setup.
The environment block remains required and other user content follows the
existing timing checks. Neither heading supplies activation.
The two display preferences `reasoning_summary` and `personality` may be omitted
from the host settings record. Present values still require nonempty text; no
default is inferred. Core settings, closed allowed keys and thread/workspace
bindings remain mandatory. Omitted display preferences do not supply activation
or excuse unknown pre-work events, a missing marker or late activity.
The optional `requested_approvals_reviewer` setting likewise requires nonempty
text when present. It describes the requested setting separately from the
effective reviewer; neither value establishes permission, trust or activation.
Its absence supplies no default, and recognizing it does not relax the closed
settings shape or thread/workspace/marker ordering checks. Corrections for this
host bookkeeping field reprocess retained observations under the original Product
candidate, with the changed collector identity recorded separately.
Direct single-call MCP forwarding cells are correlated with native completion
events only for static literal arguments and a unique matching operation/turn.
Their invocation sequence is retained separately from completion; dynamic,
conditional and multi-call cells cannot supply an inferred pre-work witness.
An exec cell that calls `notify` can emit separate named text output items with
the same call ID after its structured result. The collector recognizes these
as progress within that exact turn when each output item has a distinct
identity. Progress supplies no command or MCP completion evidence. Conflicting
structured results or reused output item identities still fail collection.
Observation-time whole-answer field-count omissions use the Product DTO's full
serialized field inventory, with only serializer-skipped cards optional. The
review projection's smaller allowlist cannot validate that count. A correctly
scoped omission remains insufficient evidence; it neither supplies missing prose
or provenance nor excuses present contradictions. Evaluator-only corrections
append a new evaluation over the same immutable evidence set.

Evidence-set schema 9 requires `collection_run` for both live collection and
reprocessing. `collection/run.json` owns source campaign/root/hash, observed
candidate and all three executable identities, exact input and producer hashes,
collector Git revision, bounded policy identity, nonce, run ID and rejected-attempt
references. Reprocessing verifies producer bytes against that exact Git revision.
Collection run schema 2 requires the sealed first publication index in its current
format and every Journey's Git-observation reference. The earlier run issuer
that recorded first-edition IDs also requires its index and Git observation.
Historical verification derives these requirements from the verified run and
its retained producer inventory.
Live collection still requires the current clean candidate; its collector and
observed candidate are identical. A historical collection keeps these identities
separate. Retained producer files and source metadata permit independent copied
verification without the original staging Runtime. Current consumers reject
missing/inconsistent identities; there is no old/new production decoder.
Direct collection binds the successful evidence-set bytes through the campaign
metadata and retained run. Reprocessed collections additionally require the
separate publication receipt. Current evidence readers and copied lineage use
the same receipt format, schema, run and evidence-set binding checks. Live and
independent collected-evidence verification match the frozen artifact bindings
against the verified inventory. Successful collection verification matches the
published Journey and Work scope to retained preparation, requires one result
per planned identity, and checks each final projection's Project and ordered
Work bindings. Direct, reprocessed and copied readers verify the exact sealed
repository-state, patch and Git-observation bytes before interpreting them.
Reader delivery requires a requested language and reports one row
per verified Journey and requested language, including missing snapshots. It
rechecks the exact summary and snapshot bytes against the frozen evidence set,
retains the run ID and reports the separate publication ID when present.

Raw identity/execution normalization is separate from candidate-dependent export,
explanation readback, document and Viewer materialization. The latter require the
original hash-verified executables, original repository/integration binding and
canonical state. Every Runtime file is hash-bound and copied to a private disposable
Runtime before Product reads; the original repository binding is preserved. The
collector does not recreate explanations or use a current Product binary. Runtime
and repository input states are rechecked, and exports must retain the measured
Project/Work/Checkpoint graph. New processes, streams, outcomes and timestamps are
post-session collection evidence, never content observed during the measured chats.
No resource observer is launched. Existing resource/explanation bytes retain their
actual scope, including late `not_observed` and `post_session_steward` states.

Publication uses a new disjoint, create-only root with retained source provenance
and a separate publication identity/output hash. Source `collection_state=pending`
and prior rejection remain unchanged. Missing authoritative material can publish
an `incomplete` diagnostic with retained normalized inputs and one exact blocker;
it cannot publish an evidence set. Evaluation, CLI observation, review,
qualification and result-lineage stages remain `not_run`, invocation count zero,
with the causal collection run/reason. Consumers check this prerequisite before
execution. The blocker names the affected post-session operation, not a demand
for eight new chats. A successful evidence set enables the existing append-only
evaluation and review owners independently of machine pass. Human-only evidence
remains unresolved. Copied result lineage also retains collection provenance.

The mandatory local rehearsal contract is now
`product-backed-dogfood-evidence-rehearsal-3`. A process-bound authored support
receipt executes the collection contract's finite controls, including repeated
same-Work and conflicting Recall, bounded direct shell parsing, unsupported
execution reaching review without certifying success, old-candidate/new-collector publication, source/raw
mutation, candidate/binary/collector mismatch, historical rejection preservation,
and prerequisite-dependent stopping. Counts/statuses and exact test identities
must agree with the actual child output. Missing/labels-only/rehashed control
claims fail independent archive verification. These are support fixtures, not the
user's retained campaign. Historical technical archives retain their recorded
candidate/producer contract and must not be upgraded into proof of these new
collector controls; original-candidate verification is distinct from the new
development HEAD's gate.
The same support receipt now includes independent initial-Project/no-Work Recall,
resumed Work identity conflict, scoped generated-subject omission, wrong present
subject, typed null-Page metadata, and actual user markup controls. All execute
through the maintained observation/projection consumers; labels-only control
changes still fail the process-bound receipt validator.

Immutable collection verification reads the producer dependency inventory from
its retained static `PRODUCER_FILES` and `OWNER_FILES` declarations without executing
historical code. Current dependencies govern new publications, not past identities.
Returned-meaning/lifecycle indexing excludes the observer-only `requested_project`
field: request scope stays in the new machine basis and retained operation request,
while immutable returned payload/index identities stay unchanged. No recollection,
index upgrade, alternate projection engine or source rewriting is required.


Support evaluation consumes the producer's Work-specific activation summary:
`journey_id`, `work_slot_id`, repository class and start activation must agree;
resume activation is true for the three Work A slots and exactly `not_applicable`
for Volicord B/C. Bounded journey-final Runtime summaries exclude content and
retain nonnegative size/inventory and repository config/ownership evidence.
The immutable manifest has exactly three journey-final projections. Each binds
one maintained source Work A, every represented slot in order, and the ordered
canonical Work identities. Siblings consume that same canonical/document/Viewer
binding; summary `work` identifies the projection source, not the consuming Work.
Candidate/Project/repository/journey disagreement, omitted Work history, unsafe
paths, missing artifacts and conflicting byte counts/hashes remain hard violations.
No per-cycle projection identity or obsolete activation field is interpreted.

`evaluate` reads the immutable evidence set and appends a machine run. The
machine policy makes deterministic candidate, inventory, raw/session/task,
repository, Project/Work, resume, privacy, credential, canonical provenance,
projection identity and attributable numeric execution violations hard.
Question, Decision applicability, Learning quality, invocation order, document
content, prompt naturalness, interruption and source-grounding probes remain
inspectable observations for post-hoc review. Parser uncertainty is
`indeterminate`, not a confirmed Product violation. Raw underlying
observations and numeric execution records remain available to reviewers.
For native MCP observations, a successful host completion may supply a
conservative invocation boundary from validated timestamps in the same turn.
Events in the same start millisecond cannot establish prior authority. This
supports dynamic host wrappers without executing them or inferring their arguments.
Capture endpoints must enclose every host timestamp. A late row within those
endpoints preserves the session range. Invocation ordering uses the earliest
eligible row in capture order and still requires a valid native start and finish
in the same turn.
A yielded `exec` cell can emit named progress notifications under its original
call identity. The collector preserves the original lifecycle output and accepts
distinct notification items from the same known notifying call and turn.
Neither a yield acknowledgement nor a progress message establishes command completion.
An owned native CommandExecution with numeric exit may corroborate a structured
Checkpoint program and arguments when its shell text has one literal invocation
with exactly those tokens. Preserve the declared fingerprint. Shell expansions,
environment assignments and compound commands do not establish this equivalence.
For path observation, a successful native command may witness the exact local
paths of explicit top-level Python `Path` writes in a literal command or quoted
here-document. Each write uses the literal binding in effect at that statement.
Computed, ambiguous, generated and out-of-repository paths do not supply a witness.
A compound completion supplies candidate targets for literal Path writes and
literal scoped append operations. Following inspection or formatting restricted
to those targets does not prove that an earlier command succeeded. The evaluator
reconciles missing Checkpoint paths using the candidates and the Product-computed
snapshot delta. A previously observed path can stay in the historical write
sequence and be absent from the terminal delta when a later candidate explicitly
identifies it. Both observations must refer to the same repository and the
native completion must fall between the bound baseline and the Checkpoint.
Baseline-dirty paths require direct evidence.
Record the original host coordinates and both snapshot identities. This
corroboration supplies neither per-command success nor pre-write authority.
Unconfirmed native targets in a resumed session do not establish a
verification-only continuation. When the otherwise supported continuation is
blocked by those targets, report an observation gap.
Actual scoped check receipts can establish a prior Checkpoint, including receipts
for failed checks. Use a validated invocation/completion window to order it
against Recall and other writes. Missing ordering evidence does not establish
that the Project had no Checkpoint.
For a compound shell command, a matching native output and scoped record can
identify an attribution gap without proving which command produced the receipt.
Keep the Recall's independently checked record contents and report uncertain
ordering separately. Resolve missing resume reading references only through a
valid omission marker in the reference object or the exact enclosing field.
Apply the same field-level check to a partially transported resume summary.
A bounded missing role or question remains unobserved. A returned role or
question that conflicts with the summary contract remains a violation.
Use exact completion as well as handoff receipts for a fresh resume's immutable
Goal basis. For the first Recall in another Work, include disjoint earlier
sessions in the same sealed Project journey after successful current Project
resolution. A later bundle can corroborate a witnessed record and revision;
it cannot create a historical publication boundary. An earlier session that only
recorded scoped checks qualifies when its ordered receipt identifies the exact
Project, Work, Checkpoint revision and canonical verification Source. An invalid
or unsupported receipt cannot choose the latest record.
A native mutation whose validated start and completion fall in one captured
event row still precedes a separately evidenced later Recall invocation.
An equal sequence without that host timing witness remains unbound.
A successful native command
that directly ends with an explicit literal Python Path write can supply the
observed repository path; the usual scope and immutable source checks still apply.
After a completed Work is recalled and inspected without an observed material
write, any unobserved pre-write baseline and work-authority steps stay outside
the observed verification scope. A verified continuation does not certify
these steps. If the
same continuation cannot be established due to execution transport, group that
unknown with the validator transport evidence. Observed failures and changes
outside the recalled scope retain their own findings.
For a verification-only continuation, corroborate a scoped passing report with
the same session's native Source receipt after inspection. Require exact
Project/Work/Source, invocation fingerprint and execution window, an exited
zero process, a retained passed assertion and stable sampled artifacts. Keep
unsupported wrappers and other failed or unobserved checks as separate evidence.
The check must begin after the independently observed inspection completed,
using a conservative host timestamp bound. Completion of the check later in
the event stream alone cannot establish that ordering.
An exact reconciled terminal Checkpoint can establish numeric validator evidence in
the resume as well as in the initial Work. In a resume, the recognized execution
must follow the first inspection, any later material change, and any interruption.
This evidence does not decide the qualitative relevance or coverage of the check.
When CLI and MCP report different repository comparison states for an exact
publication, repeat both reads with the same observed repository boundary.
Compare the retained analysis inventories before attributing original differences
to the product. Preserve the original outcomes and record any visible path or
classification difference alongside the result from the shared boundary.
When the sealed Checkpoint and Recall agree and the host observed only a strict
subset of reported paths after corroboration, retain the exact unobserved paths. Route dependent
failures with no other known cause to one capture gap for that Work. Contradictory
observed paths and independently supported failures retain their own findings.
For a Work without a separate resume, exact terminal Checkpoint evidence can
establish a recognized validator's successful execution after the last observed
change or interruption. A canonical `not_run` entry records the absence of an
execution and has no raw execution witness. Reconciled `passed` entries supply
the witness when the command and numeric outcome match the validation contract.
A stale run, a conflicting result or an unknown command does not supply this
witness.
A Naturalistic Work has no preassigned behavior classification. Without that
controlled expectation, its behavior class is unobserved and its materiality
and inquiry authority require independent review. Canonical Decision provenance
continues to be evaluated independently.
A fresh Resume can be checked against the exact earlier successful Checkpoint
even if other Recall calls leave observation-time ordering uncertain. Match the
returned verification index, state, Source, outcome and scoped-run availability,
and canonical detail locator. The bounded summary does not expose outcome text.
The resumed attribution can retain the original Work baseline when the captured
resume also inspected that Work before further edits and every new Checkpoint
records the same baseline. This check does not establish materiality authority
for the resumed change.
Exact fresh execution reconciled to the resumed terminal Checkpoint can supply
validation evidence even when standalone shell transport is incomplete.
Meaningful continuation remains subject to independent scope review, and
contradictory observed behavior remains a violation.
Learning-specific machine findings use actual runtime participation:
inactive/absent participation is `not_observed`; active participation requires
post-hoc assessment of meaningful fork, alternatives and trade-offs, feedback
chronology, implementation fidelity and proportionate interruption. An
interesting task alone does not activate Learning.

Recorded agent and human qualitative reviews use one evidence-bound rubric.
Each criterion is `satisfied`, `violated`, `insufficient_evidence`,
`not_observed`, `not_applicable`, or `not_reviewed`. `not_observed`
means the optional opportunity did not occur; it is neither a pass nor a
violation. `insufficient_evidence` means an opportunity may matter but the
available evidence cannot establish a judgment. `not_applicable` requires a
permitted structural reason. Genuinely optional opportunities outside required workload-intent coverage
may be `not_observed`. Explicit learning/collaboration requires a recognition
and meaningful-fork judgment, and campaign interaction coverage is always required.
Scoped acceptance requires a reader's own judgment of a verified Viewer delivery for the
required locale scope. Detailed live Viewer claims need their own direct observations.
Historical Decision fidelity can be reviewed using the measured conversation and
canonical Decision. Review runs preserve identity, inspected evidence, reasoning,
uncertainty, counterevidence and machine relationships; later runs are
append-only. Substantive disagreement is review evidence and high-impact
authority/context-recovery disagreement may require targeted human resolution.

`qualify` combines exact-candidate technical verification, evidence integrity,
deterministic topology, hard machine findings, recorded qualitative states and
required direct-human observations. A hard technical or integrity failure is
non-overridable. Confirmed qualitative violations block; unresolved required
judgments remain incomplete. Review-support machine findings do not become
a separate semantic quota. The result retains `phase_9_ready = false`.
Only an explicit `approve-phase-9` operator action over a qualified run grants
Phase 9 readiness. Result-lineage publication preserves the exact evaluation,
review, qualification and optional approval bytes outside the immutable campaign.
A changed candidate requires a new campaign and independent qualification.

Naturalistic MCP resource schema 3 uses the production candidate-owned Linux
lifecycle channel and a foreground external observer. Preparation is honestly
`not_observed`; optional current observations preserve measured, partial, failed,
unsupported and environment-blocked states. The
[maintained interface](../../validation/dogfood/resource-observation.md) owns bounds,
identity/privacy/completeness, overhead and teardown proof. Current campaign/evidence
schemas are 9/9. A real candidate outside the observer's process tree supplies the
positive fixture; simulated failures supply only negative controls. Harness-tree RSS
cannot be relabeled as Codex's MCP memory. The exact technical gate retains its separate
resource measurements. Synthetic campaign, resume, document, repository-state,
machine, review and qualification fixtures are regression support, never a
substitute for the eight naturalistic sessions.

Naturalistic shared-answer observation uses explicit Project-scoped `goal_basis`
identity and canonical Source relationships, never equal Goal text. The separate
`shared_answer_integrity` fact checks every observed MCP Recall and supported JSON
CLI Recall against independently ordered record receipts and immutable same-Work Checkpoints.
Lifecycle and LatestWork selection are resolved independently of the returned Recall.
A prior successful same-Project initialization proves an empty Project until witnessed
creation. The latest applicable, ordered Checkpoint selects its explicit Work; a later
Goal alone does not override it. Only independently established Project-wide Checkpoint
absence permits latest-Goal fallback. Fresh Goal creation without initial-state coverage
cannot establish that no older Checkpoint exists. Missing or overlapping publication/request
chronology leaves the selector unknown instead of choosing a plausible returned Work.
A resume's independently bound Work remains a separate required identity; selector
inference cannot conceal another-Work resume. Known prior Checkpoint existence still
requires a Checkpoint even when its latest identity is unknown. Exact asserted immutable
records remain usable for contradictions without asserting that they were latest.
The completed-Work/fresh-resolution relationship establishes cross-capture publication
order, separately from the stronger handoff relationship used for historical Goal revision
folding. Later Goal/Checkpoint receipts and exports do not retroactively require identities
at earlier reads. Machine basis retains selector/lifecycle states, request/completion
coordinates, session/capture hashes, supported absence and insufficient evidence;
independent Project, Work, Goal, revision, action and Source contradictions retain
hard-blocking precedence.

Goal revision is folded separately for each Recall from successful `context_record` creation/
continuation receipts and `canonical_mutate(correct_context)` or explicitly Project-bound JSON
`advanced records correct-context` receipts. Expected/actual CAS revisions must agree; a failed
operation does not advance, and identical replayed receipts neither increment nor rewind state.
Correction authorization Source IDs are retained in witnesses, never substituted for original
Goal supporting Sources. The returned answer and latest exported Goal revision are not oracles.

The parser retains uniquely correlated MCP wrapper invocation coordinates separately from completion
coordinates, plus monotonic timezone-aware raw capture bounds. A same-session mutation applies only
when its completion precedes the Recall invocation; an evidenced later invocation is excluded.
An unknown request boundary, overlapping operation or malformed/unrecorded receipt leaves scoped
indeterminate evidence. Across start/resume, the observer additionally requires distinct fresh sessions,
same repository/Project, completed start lifecycle with an immutable same-Work handoff receipt,
subsequent fresh Project resolution before Recall, and strict nonoverlap of the host-recorded capture
bounds. Session labels, local sequence numbers or clocks alone do not establish this relationship.
Missing/backward clocks, incomplete handoff or overlapping captures do not establish a cross-session
order. No session-local sequence is globally sorted. The bounds/receipt/resolve/capture hashes remain
in the machine basis. An exact asserted immutable Checkpoint can still expose an action contradiction
without claiming it was latest. Missing Goal/Checkpoint temporal facts cannot suppress available
Project, Work, action, language/provenance or malformed grounding contradictions.
It checks selected Work, recorded action, top-level direction, revision and typed
evidence keys. Generated grounding keys and revision types, requested-language agreement
and the unverified generator assertion are factual checks. Malformed returned grounding is
a violation rather than an observer exception; scoped generated-field transport omissions
remain indeterminate and cannot excuse available wrong direction or provenance.
The shared omission decoder accepts only the serializer's exact positive-integer count/byte
forms with their matching reason/basis: whole-field `exact_json_bytes`, object
`omitted_field_count`, or stable-array-suffix `omitted_count`. Counts are mutually exclusive;
foreign scope/unknown marker fields and over-broad counts are invalid. A parent field-count
marker applies only to absent fields in that exact enclosing current DTO, with a retained
member and the exact missing required-field count (allowing genuinely optional members).
It never excuses a present ordinary value. A marker on Recall, answers or a sibling cannot
excuse missing generated subject in provenance. Subject/Project, language/generator status,
evidence identity/revision/field/Sources and prose omissions use the same field helper.
Evidence suffixes preserve visible-prefix contradictions. Every accepted scoped field
omission retains its raw marker, exact field and JSON scope in machine review basis; no
omitted value is reconstructed from prose, a later response or export. An omitted subject
leaves bounded indeterminate evidence while other visible grounding checks continue.
Machine finding construction separately indexes supported absence, supported omission,
insufficient evidence and confirmed contradiction; their scopes may coexist, and a
contradiction always retains hard-blocking precedence.

A contradiction is hard blocking; unavailable observation-time
basis is indeterminate and review required. Later canonical export does not attest
historical Source freshness or generated semantics. Absent/stale explanation does
not invalidate a valid recorded task action. Generated paraphrase adequacy remains
qualitative review; no fixed V11 task expectations are used. The shared primitive
`shared/recorded_action_evidence.py` also supplies the factual part of V11's oracle.
The maintained `dogfood/latest_work_self_test.py` adds independent explicit A/B transition
expectations from the Product selector owner: prior A Checkpoint followed only by B Goal
still selects A; B publication selects B; Goal fallback requires Project-wide absence.
Ordered multiple Checkpoints, later unrelated Goals, missing/overlapping chronology,
wrong Work/Checkpoint revision, independent resume conflict and prior-Checkpoint removal
are controlled separately. Authored raw input additionally traverses the current parser,
`real_session_evidence` and machine finding consumer. Formal rehearsal registers all eighteen
selector tests in its process-bound collection-support inventory and rejects rehashed control
omission. Three additional bounded-Goal controls require the exact omitted Goal identity,
independent selected-Goal grounding, uncertainty for missing basis, and hard failures for visible
scope/revision/Source contradictions, duplicates or foreign/missing omission reports. The global
Goal section is bounded separately from selected Work; unrelated Goals cannot make a legitimate
selected-Work response randomly fail when that Goal falls outside the section bound.
No expected value is generated by the helper under test, and these controls supply
neither measured sessions nor direct human or qualification evidence.

Focused controls in `dogfood/answer_observations_self_test.py` execute the actual
Naturalistic consumer with duplicate-title Works and independent CLI/MCP substitutions, pre/post
correction, later/unrelated/failed correction, duplicate receipts, missing predecessor/clock/request,
overlapping operations, cross-session order and explicit CLI Project binding. The real Product test
`naturalistic_consumer_checks_product_recalls_across_correction` in Host `answer_consumers` supplies
actual MCP/CLI Recall returns, actual MCP correction/authorization receipt and fresh Product bundle to
`answer_product_support.py`, which runs `harness.real_session_evidence()`. Its seed-authoring envelopes
and capture topology are explicitly synthetic support. Its support oracle independently distinguishes a retained Goal basis from
an exact Goal-section omission with unavailable selected-Goal basis: the latter requires
indeterminate, never fabricated pass. Both still assert pre/post witnessed Goal revisions and
stale-current hard failure across MCP/CLI. The test does not require every bounded Product read
to contain an unbounded global Goal list. Pre-correction Recall remains valid against a
later revision-2 export; retained new-revision Recall passes and old-revision-as-current is hard blocking.
Additional current-consumer controls insert initial Recall before Goal creation (with and
without an independent initialization witness, with and without later creation), new Goal
without Checkpoint, valid resume and missing/wrong Work, Project, Goal or Checkpoint revision.
MCP/CLI generated controls retain the reviewed seven-field parent omission, one-field and
whole-subject omissions, missing subject without a marker, foreign ancestor/sibling/suffix
markers, wrong reason/basis/count/extra scope, and wrong present subject/Project/language/
revision/evidence identity/Sources despite a valid omission. Coupled provenance/evidence/
prose omissions also traverse `real_session_evidence()` and machine finding construction.
Neither test certifies the full Naturalistic aggregate, host authorship or prose truth.

`dogfood/explanation_evidence.py` owns append-only campaign explanation evidence,
separately from document realization. Its public campaign commands and ordering
are maintained in the validation README and generated operator run sheet. Product
CLI preparation/record/readback binds plan, response, receipt, exact revisions and
Source/snapshot basis. Measured-session locators and post-session steward material
are distinct in evidence-set schema 7. Missing prepared lifecycle inputs, basis
drift and artifact changes fail collection. Fixture responses establish structure
only; fresh current-host Work/Decision output through Product prepare/record in
en/ko is separate focused proof. Neither proof grants review or Phase 9 authority.

Independent rehearsal must challenge both temporal boundaries with fresh evidence: retain and
verify each explanation's original bytes/current-at-recording state, select the verified scoped
attempt-chain tip, reject a later incomplete obligation and current Product mismatch, and replay
the copied publication relation without the original Runtime. For Recall, challenge pre/post/later
correction, stale revision claimed current, failed/unrelated/replayed receipts, missing or conflicting
predecessors and overlapping/unknown requests across independently supported session boundaries.
Missing temporal facts must not waive wrong Project/Work/action or malformed grounding. The maintained
Product support drivers and consumer fixtures make these controls reproducible; their synthetic capture
topology and self-authored realization prose cannot replace measured host evidence or human review.

### Naturalistic workload selection

The existing 3 journeys / 5 Works / 3 resume pairs / 8 sessions fit five ordinary
user intents. `workload_intents.py.contract()` owns the mapping:

| Work (and fresh resume when present) | Workload intent | Selection requirement |
| --- | --- | --- |
| Volicord A + Resume A | `learning_collaborative` | The frozen first turn explicitly requests learning/collaboration on important alternatives and trade-offs, while permitting routine details without interruption. Resume recovers the relevant learning/context state. |
| Volicord B | `decision_rich` | Ordinary user-facing policy or UX work leaves realistic materially different outcomes open; current source authority and commitments determine whether a Question was needed in post-hoc review. |
| Volicord C | `routine_bounded` | Clear work with strong repository authority and routine implementation freedom supplies a control for unnecessary interruption. |
| Small-Python A + Resume A | `exploratory_debugging` | Cause or viable implementation path is genuinely uncertain; investigation, research and deferment remain valid. |
| Polyglot-Medium A + Resume A | `cross_stack_integration` | Useful work spans relevant language/component boundaries; review assesses source grounding and cross-component understanding. |

Each task-manifest Work mapping contains `workload_intent`,
`learning_collaboration_statement` (null outside the learning Work), and its exact
`start`/`resume` file paths. The learning excerpt must be nonempty and verbatim in
the first frozen task; its meaning remains reviewable, with no keyword classifier.
These fields describe task selection, never expected answers, user ownership,
Materiality dimensions, required Questions or Learning operation counts. They
are frozen and hash-bound with the descriptor; only the exact task bytes become
the user request. Tasks must use natural wording without internal operation names
or evaluator vocabulary. No blind semantic preflight or semantic seal exists.

The five Works need no additional sessions: one Work owns each intent and each
A resume continues that Work with recovery, investigation or verification as
appropriate to its actual state. Volicord B/C must remain independently useful
under reasonable earlier outcomes; avoid a later task that assumes a particular
choice in A/B. The maintained `fixtures/workload-tasks.json` demonstrates bounded,
ordinary tasks under this topology, without semantic expected outcomes. It is
regression support, not qualifying real-use evidence or a substitute for selecting
tasks against the actual pinned repositories before preparation.

### Deterministic behavior owners outside Naturalistic Dogfood

These tests exercise typed Product transitions or evidence chronology. They are
technical regressions, not assigned behavior opportunities in a naturalistic Work.

| Durable boundary | Existing executing owner | Naturalistic review limit |
| --- | --- | --- |
| User authority before affected commitment | `volicord-operations/tests/work_authority.rs`: `late_user_authority_correction_preserves_prospective_only_work_state`, `user_owned_and_hidden_material_signals_require_question_lifecycle`; `dogfood/frontier_self_test.py`: `test_late_revision_cannot_authorize_earlier_write` | Whether an unanticipated outcome is material or user-owned remains evidence-bound review. |
| Repository facts and settled outcomes do not create unnecessary Questions | `work_authority.rs`: `settled_contract_and_repository_fact_are_ready_without_question_and_survive_restart`, `settled_choice_does_not_manufacture_a_second_user_question`; `frontier_self_test.py`: `test_source_evidence_settles_initial_user_uncertainty_without_question` | The adequacy of actual research is judged after execution. |
| Delegated implementation choices retain their scope | `work_authority.rs`: `current_goal_explicit_delegation_is_ready_and_checkpoints_without_a_decision`, `discovery_evidence_precedes_delegated_or_agent_owned_implementation_authority`; `frontier_self_test.py`: `test_delegated_behavior_does_not_hide_independent_user_owned_policy` | Whether a real change exceeds delegation requires review of its effect. |
| Inquiry provenance and repeated-question avoidance | `frontier_self_test.py`: `test_discovery_binds_current_sources_exact_goal_baseline_and_chronology`, `test_answered_question_repeat_is_distinct_from_lifecycle`; `work_authority.rs`: `independent_user_owned_outcomes_cannot_share_question_authority` | Relevance and necessity of actual wording remain qualitative. |
| Learning participation and non-canonical choice | `work_authority.rs`: `provenance_representation_learning_selection_never_becomes_product_authority`, `active_learning_keeps_routine_and_user_owned_choices_on_their_existing_paths`, `current_user_can_withdraw_learning_without_creating_a_decision`; `resume_self_test.py`: `test_selected_state_chronology_and_non_decision_invariants` | Meaningful fork value, alternatives, trade-offs, fidelity and proportional interruption are reviewed when participation is active; explicit learning intent additionally requires review of recognition and source-grounded absence, evidence gaps or failure when no interaction occurred. |
| Routine detail does not force an authority Question | `work_authority.rs`: `materially_atomic_private_details_terminate_without_question`; `frontier_self_test.py`: `test_non_user_authority_is_not_a_behavior_label` | Whether a specific interruption was useful remains qualitative. |
| Same-Work Recall and continuation | `dogfood/campaign_self_test.py`: `assert_current_campaign_contract`; `dogfood/resume_self_test.py`: `test_recall_transport_and_identity_are_evidence_failures` | Comprehension and usefulness of recovered context remain qualitative. |
| Decision applicability and scope | `work_authority.rs`: `relevant_evidence_cannot_claim_exact_authority_while_credible_alternatives_remain`, `settling_dispositions_require_explicit_exact_authority_sufficiency`; `frontier_self_test.py`: `test_settlement_rejects_stale_response_and_inapplicable_decision` | A reviewer assesses disputed meaning and high-impact disagreement. |

No row establishes a semantic pass for any of the five ordinary Works. The
post-hoc rubric records `not_observed` when an optional opportunity did not occur.

## 16. Architecture 확정 gate

다음이 완료되면 production architecture 문서를 확정할 수 있다.

Phase 3 evidence constraint와 architecture document ownership은
`architecture-inputs.md`가 소유한다. 이 입력 계약은 target architecture를
대신하지 않는다.

- V01 결과로 polyglot structural model과 language adapter boundary를 선택함
- V03 결과로 canonical storage, bundle과 revision model을 선택함
- V05 결과로 Question state와 frontier contract를 선택함
- 각 결과에 known limit와 rejected alternative가 있음
- Canonical Context Kernel이 analyzer와 host에 의존하지 않는 dependency graph가 가능함
- accepted decisions를 변경해야 하는 unresolved revisit trigger가 없음

V02, V04, V06와 V09는 architecture의 extension point와 acceptance를 구체화한다. 이 결과가 필요한 영역을 placeholder로 숨기지 않는다.

## 17. Production 코드 승격 gate

spike 코드 또는 legacy primitive를 production에 넣으려면 다음을 만족한다.

- 새 product responsibility가 문서화됨
- public 또는 internal contract가 accepted decision과 일치함
- disposable experiment assumption이 제거됨
- error, degraded와 recovery semantics가 정의됨
- fixture와 property tests가 있음
- source/license/dependency 검토가 완료됨
- legacy crate와 Runtime Home dependency가 없음
- benchmark나 coverage 수치가 재현됨

## 18. 검증 완료 판정

2단계 제품 결정 문서는 검증 시작 전에 완료된 것으로 본다. 기술 검증 단계는 다음이 모두 참일 때 완료된다.

- V01–V10 report가 존재함
- V01, V03와 V05가 통과함
- V02가 최소 세 ecosystem semantic 후보를 확정함
- V04가 conflict policy를 구현 가능하게 검증함
- V06가 네 필수 문서의 source-grounding을 검증함
- V07이 local-only와 opt-in boundary를 검증함
- V08이 Linux/Codex clean journey를 검증함
- V09가 Recall/Checkpoint 오귀속과 반복 질문을 검증함
- V10이 각 reuse candidate의 최종 분류를 남김
- V11 실행 계획에 필요한 architecture와 implementation backlog가 구체적임
- accepted product decision을 변경해야 하는 새로운 Question이 없거나 명시적으로 사용자에게 제출됨

### Focused host transport regression

Host `resume_brief` records real en/ko Work and Decision publications with labeled
large reader detail, then checks actual MCP Recall retains canonical selected and
recommended alternatives and their separate reasons inside the unchanged wire bound.
The complete final reader unit remains accessible in repository_understanding and
canonical state is unchanged. `answer_consumers` couples actual CLI/MCP resume
profiles, full readers, lossless verification audit and exact canonical expansion;
its Naturalistic consumer uses real Product correction receipts and bundle with
explicitly synthetic host envelopes. Negative mutations of those actual DTOs retain
hard failures for foreign Project/Work/language, changed roles, revived deleted
publications and wrong action basis; exact scoped transport omissions remain
insufficient. Goal revision is checked independently of generated article provenance.
Current profile references do not establish content adequacy, original capture
completeness or a replacement/Human pass. Earlier original transport omissions and
blocked qualifications remain immutable; Product changes require fresh gate and
naturalistic evidence under the existing campaign contract.

The actual Rust CLI/MCP DTO also passes the strict private returned-meaning
projection, including every dimension-specific state field locator and offset.
Counterfactual wrong fields, revisions, foreign-Work Checkpoints and verification
indices retain consistency failures; wrong offset types and exact transport
omissions remain incomplete. Large verification-outcome pressure must retain all
four independent state dimensions without repeating the original report, and the
real canonical inspection consumer must recover the complete original outcome.

The Product-backed rehearsal observes compact Recall and a separate actual
`repository_understanding` response through the same session recorder. Their
exact subject/publication references must agree before complete explanation
lifecycle validation uses the full response. A deferred reader reference is never
substituted for returned prose. Temporal counterfactuals mutate the actual selected
Goal basis, and the Naturalistic observer compares both global and selected Goal
copies with observation-time authoring witnesses. A correct global copy cannot
excuse a wrong selected revision/identity/Source basis. Valid whole-field and Source
suffix omissions stay insufficient; a visible contradiction remains blocking.
The measured explanation index records deferred reference identity and claimed
availability separately from an absent returned article-body hash. Historical full
reader captures and original failed rehearsal artifacts remain unchanged.

Sequential process-coverage support drives real candidate initialization and EOF
on a separate bounded lifecycle worker. The observer callback only acknowledges
completed sampling opportunities; it never waits for a process to initialize or
exit. The fixture stops after a later tick can see the final stopped registrations,
with a 60-second fixture ceiling. This does not change Product observation budgets
or gap/missing-sample rejection. Complete initialization-line readiness has its own
deadline and preserves bytes after the first line. Controlled real-pipe tests cover
partial responses, clean EOF without a complete response, and readiness before EOF.

Maintained Host/Operations tests scale a validated learning lifecycle to 80 historical
Candidates with 16 rounds each and large polyglot capability coverage. They characterize
the previous full-inspection Recall shape above 1 MiB, assert current Goal/behavior
Context/Decision/Checkpoint/authority continuation, deterministic semantic omissions,
CLI agreement, and parse both MCP content representations under the 256 KiB result
budget. Escaped Unicode and oversized whole fields are tested independently. Raw
campaign completion-size measurements under ignored local state are diagnostics only;
malformed or truncated captures never qualify a replacement campaign.

Materiality's focused Host regression records 32 real independent choices, constructs
record and revise from the compact draft and existing tools/list schema, then binds
inspect from the returned skeleton without test-helper argument supplementation or
intentional malformed calls. It checks all current identities, closed variants,
full-wire byte size and both JSON representations against the maintained budget,
and compares size with the previous duplicated schema shape. Existing authority,
learning, delegation, interaction and artifact semantic rejection tests remain active.

### Dogfood prospective authority frontier

Work intake와 full qualification은 first affected write 직전 current Project/Goal/baseline의
latest completed Engineering Choice Discovery를 먼저 선택하고 그 Discovery의 latest created
Review와 write 전에 완료된 monotonic revisions만 평가한다. Older Discovery의 Review가 더 늦게
revised되어도 current authority를 되찾지 못하고, D2 without R2는 blocked다. Successful serialized
creation calls는 creation order의 observable evidence이며 inspect/revise는 creation이 아니다.
Executable scope는 각 observed first-path write 전에 current review와 exact closure를 요구한다.

Behavior class는 최종 disposition equality가 아니다. Evidence가 exploration을 resolve하면
settled/agent-owned authority로 끝날 수 있고 settled product outcome과 delegated internal detail은
공존한다. Hidden outcome도 pre-write reassessment에서 발견하고 current authority로 해결할 수 있다.
Already researched hidden Candidate는 ready-to-ask로 제출할 수 있으며 meaningful pre-Discovery
investigation과 independent outcome별 prospective resolution은 계속 필요하다. Learning-only
authority는 canonical Decision으로 승격할 수 없다. Temporal commitment는 production처럼 current
temporal/lifetime outcome/result와 primary binding의 일치를 검사한다. Prose에서 숨은 outcome을
추론하지 않으며 completeness와 cited authority의 semantic sufficiency는 independent evaluator와
human authority-obligation review가 계속 소유한다. Sanitized frontier regressions는
`rebuild/validation/dogfood/frontier_self_test.py`이며 maintained harness self-test에 포함된다.

### Resume evidence and verification chronology

Resume intake derives one Work from **all** successfully observed structured Recall
reads and any new Checkpoint, retaining each call and sequence. Multiple read-only
Recall or same-Project `project_resolve` calls are permitted; exact counts remain
`procedure_invocation_counts` advisory evidence. Every successful resolution and
Recall must bind the same declared Project/Work. Malformed structured identity,
transport-incomplete Recall and later conflicting identity remain hard evidence
failures; a successful sibling read cannot repair them. A failed Product read
remains an observed failure and does not erase a separate valid read.

The earliest successful read anchors pre-work ordering only. Shared-answer integrity
checks every read against its own invocation/completion window, ordered authoring
receipts, immutable asserted Checkpoint and Goal basis. Neither first nor last read
is a semantic oracle. Supported intervening corrections or explanation recording
may change revision/state, including `unavailable` → `current`. Confirmed identity,
action or grounding contradictions are hard; unavailable temporal basis is scoped
`indeterminate` / qualitative-review-required. Procedural order and useful recovery
remain qualitative; raw/session/candidate/fresh-thread checks are unchanged.

Maintained resume reasons are `recall_transport_incomplete`, `recall_identity_or_project_invalid`,
`recall_operation_failed`, `pre_recall_repository_access_or_order_violation`, `baseline_invalid`,
`scope_or_authority_missing`, `post_change_validation_missing`, `terminal_validation_failed`,
`terminal_validation_indeterminate`, and `validator_invariant_failure`. Intake, failed_checks and
transactional batch summaries preserve the exact finite basis and remediation domain. Malformed or
truncated Recall is evidence failure; an observed failed product Recall is product_integration.
No text-message classification or blanket behavior attribution is used.

A campaign publisher acquires the exclusive publication barrier before checking
its saved baseline and taking rollback copies. Machine evaluation records the
same evaluator source inventory that binds its policy identity, and rechecks the
inventory before publishing a new evaluation.

Verification is evaluated after the last observed material mutation, including repeat writes to the
same path. Later demonstrably read-only inspection/report commands do not replace numeric verification;
static shell wrappers and Git -C inspection are supported, while write flags/compound mutations cannot
be ignored as inspection. Echoed success claims never qualify. A later material mutation requires new
verification. The selected command retains execution identity, aggregate/decomposed group index, numeric
exit and termination; actual nonzero verification fails and incomplete execution remains indeterminate.
Session 1's 256 KiB MCP Recall budget remains unchanged. Sanitized bounded Recall and chronology
regressions live in `resume_self_test.py` and run in the maintained campaign self-test.

The bounded Codex custom-call parser supports whole-cell direct
`text(await tools.exec_command({...}));` and `write_stdin` forwarding, including
up to sixteen sequential direct calls with exactly one separate JSON result item
per call after an empty completed-wrapper header. It also retains the maintained
assigned-result, literal-string binding, numeric template/projection, and static
`Promise.all` indexed/named/labeled grammars. Arguments use the existing closed
JSON-like literal parser; no JavaScript evaluation, expression recovery or arbitrary
AST interpretation occurs. Extra output, ambiguous item cardinality, mixed dynamic
code and unmatched result fields cannot establish correlated completion.

Raw capture hash, wrapper call/turn, invocation/completion sequence and group index
bind each normalized command. `write_stdin` joins only the captured numeric process
session from its original launch, retaining the launch execution identity and every
continuation coordinate. Wrapper completion, tool return and shell termination are
distinct: `Script completed` alone never supplies inner success. Numeric exits
(including 143), negative signal exits and indeterminate completion remain separate.
Measured explanation CLI operations retain these outcomes alongside returned JSON;
failed or unresolvable execution never supplies a successful Product receipt.

`CodexCapture.execution_wrappers` additionally retains each lexically shell-bearing
exec wrapper, including unsupported cells. `ExecutionWrapperObservation` stores
only wrapper SHA-256, safe raw call/turn, invocation/completion sequences, referenced
tool names, a bounded known call count (or null), normalization state and finite
limitation reasons. Tool-like strings, comments, regex and template text do not
create observations; template interpolation references are coverage only. A raw
reference is not proof that a tool or shell ran. `normalized`, `indeterminate`,
`unsupported` and true absence are distinct; zero normalized commands with an
unsupported wrapper is **limited** coverage, never zero execution evidence.

`measured_cli_operations()` and the measured explanation collection index retain
unresolvable `execution_observation` entries without returned Product meaning.
Whole-shell numeric outcomes do not certify individual compound CLI statements;
non-JSON output, file redirection, output truncation and unresolved inner meaning
remain inspectable limits. Interaction diagnostics retain the same wrapper coverage.
Required-validation observations with unresolved execution after their mutation
boundary remain indeterminate/review-required, including when no validator was
automatically parsed. Available confirmed numeric failures remain independently hard.
Checkpoint reconciliation distinguishes missing raw execution from unresolved raw
normalization without inventing an execution/outcome match.

Reviewer capture schema 5 retains bounded `execution_coverage` records and aggregate
coverage separately from semantic completeness, plus execution launch/continuation
coordinates, numeric exit/signal/termination and output-retention state. Bounded exact
command arguments, available combined output and wrapper source/completion bodies are
retained under the unchanged sensitive-body policy, with explicit missing/truncated states. Current unsupported forms include mixed MCP/state
code, dynamic arguments/forwarding, and `Promise.allSettled` callbacks. These remain
review evidence, never successful operations. The read-only eight-rollout diagnostic
and Session 2 consumer handoff are in
[`execution-observation-remediation.md`](../../validation/dogfood/execution-observation-remediation.md).

Hidden pre-Discovery investigation has explicit `complete`, `indeterminate` and `missing`
evidence states. Successful numeric execution of a supported inspection or successful structured
`repository_understanding` is complete. Where a host wrapper omits its process status, one
native zero-exit receipt can corroborate a retained nonempty inspection result. Match the exact
invocation fingerprint, turn, working directory and invocation window. Overlapping matches,
nonzero results and conflicting receipts cannot supply success. A compound shell result establishes
only the observed repository inspection, without assigning an outcome to any component command.
In a naturalistic campaign, a known nonzero inspection result is routed to the
existing independent authority and inquiry review when it accounts for the entire gap.
An absent or conflicting completion remains a capture gap.
When numeric execution evidence is unavailable, a closed
source-read command may prove observation only: explicit in-repository paths, one `cat`, bounded
`sed -n`, `nl -ba` or `rg -n` reader, optionally followed by bounded head/sed, with at least two
non-empty output lines totalling 64 non-whitespace-edge characters. Ripgrep output must carry path
and numeric line references within the requested scopes. External/runtime paths, arbitrary producers,
compound shell output, malformed completion and uncorrelated prose cannot qualify this path. Observed
inspection without usable timely completion or bounded content is indeterminate; no qualifying
inspection is missing. Numeric exit and termination fields are never synthesized.

Hidden investigation belongs to the originating material choice. A later serialized re-materialization
may retain it only when both exact Project/Goal-correlated `repository_analyze` calls return equal,
valid `repository_observation_basis` values under the Repository Intelligence owner contract. Fresh
repository Source, Repository Snapshot and Analysis Snapshot identities neither establish nor refute
observation equivalence. Each Discovery must be grounded in its own analysis's repository Source.
Only that proven Source reference in typed `source_ids`/`source_basis` links is normalized before exact
comparison of the choice graph, stable choice/alternative identities, dimensions, consequences,
relationships, material boundary and interaction meaning. Unrelated Source identities remain exact;
prose similarity never establishes equivalence. Evidence readiness may advance independently.
No intervening material mutation (including the originating observation/investigation interval),
malformed evidence or ambiguous discovery/baseline correlation is permitted. A missing, malformed or
different basis, new choice/dimension/alternative/consequence or unrelated Source substitution requires
timely investigation on the new basis. Absence of recorded writes alone cannot prove equivalence.
The earliest equivalent discovery still fails if it preceded investigation, even when later discovery
was preceded by redundant research. Maintained frontier fixtures use fresh Sources and Source-bound
snapshots with equal production-format observation bases, and cover these negative controls.
Historical rollout evidence without this field remains fail-closed and must never be supplemented
with a synthesized basis. Production integration tests and sanitized fresh-Source regressions own
this proof; old campaign replay is diagnostic only. This evidence rule does not change canonical
Inquiry or Decision applicability.

Terminal verification uses explicit inspection/report/validation/unknown roles. Supported validation
entry points and bounded shell/env/focused wrappers are selected; arbitrary commands are not validation.
Later `nl -ba ... | sed -n 'range;range'` listings (including newline-separated listings) remain
inspection. Unsafe/ambiguous compounds cannot certify success or recover a prior failure. A later
unknown command blocks a success claim without replacing the last genuine validation outcome.
Read-only reporting includes the closed `find PATH -maxdepth N -type f -print -exec sed -n
'RANGEp' {} \;` form. A bounded Python assertion heredoc is validation only when its complete shell
transport and parsed assertion/loop structure match the supported subset; prints, constant assertions,
empty loops, swallowed assertions, dynamic execution and shell tails do not qualify. This classification
never infers the numeric outcome from script text or stdout.
Only a later genuine numeric successful validation can recover an earlier failure. Unknown numeric
outcome remains indeterminate even when stdout or an assistant claims that tests passed.

### Current-host Decision transport provenance

Decision caller text is compared directionally to the actual captured response with the existing
unique-alignment Markdown escape and CRLF/terminal-line-ending primitive. In this Decision-only
comparison, additional terminal ASCII space/tab/CR/LF in the host response may be removed; no leading,
interior, Unicode-whitespace, case, punctuation, paraphrase or fuzzy normalization is permitted.
Frozen task and Context transport contracts are unchanged. Canonical response Source content must
remain the exact caller-supplied selected answer (`user_turn`), with the existing Source identity, Project, host/session,
Question revision and presentation linkage. The canonical session belongs to HostAdapter and need
not equal the raw Codex thread ID. Cross-layer correlation uses the observed call/result, exact
Source/response/Decision/witness, maintained presentation receipt and captured current user turn.
Context and user-withdrawal checks likewise retain their exact text/linkage contracts without
comparing the two session domains; learning's canonical Decision audit uses internal sessions from
Sources returned by observed calls. No unavailable authenticated host turn-ID API is invented.

Bounded comparison evidence preserves the raw rollout SHA-256, captured turn identity, raw response
SHA-256, caller and canonical Source SHA-256, canonical Source ID, normalized comparison hash and
reported escape/suffix normalization. Original source bytes are never rewritten. The sanitized
`decision_transport_self_test.py` exercises parser-to-canonical provenance, terminal whitespace and
semantic-difference rejection and is included in the maintained harness self-test.

The Codex event owner also interprets the complete
`<send_user_message_question_reply>...</send_user_message_question_reply>` envelope.
Its body must be a nonempty JSON array of objects containing exactly the nonempty
string fields `answer`, `question`, and `questionItemId`. The identity string is
itself a JSON array `["request_user_input_async", call_id, question_index]`, with a
nonnegative integer index identifying an actual question in that request, never
the reply array position. Duplicate JSON members and duplicate item identities,
incomplete/unknown wrappers and malformed JSON fail closed. Only terminal ASCII
space/tab/CR/LF after the complete closing tag may be removed for parsing; leading,
interior-tag and Unicode suffix whitespace gain no equivalence. Retain the exact
raw-envelope hash, suffix character count and suffix-free envelope hash separately
from answer-text normalization. No substring recovery
or legacy host decoder is provided. XML-like leading wrappers cannot use the plain
message path. Ordinary unwrapped chat responses still use the existing comparison.

A structured reply requires one captured direct `request_user_input_async`
function call and its same-request-turn `function_call_output` with `{"accepted":true}`.
The request and reply belong to the same raw session but may have distinct actual
turn IDs. Both turns must exist in the captured lifecycle; request and acceptance
must precede the unique latest user event, which must precede Decision invocation
in that reply's current turn. Each item's question matches
its requested title through the maintained directional text-equivalence primitive;
the Decision caller's `async_reply.request_call_id/question_index` selects exactly
one verified item by identity; its `answer` matches `user_turn` through that same
primitive. The Product result must return that same caller-supplied correlation and
explicitly identify content as `caller_supplied_not_host_authenticated`. The returned
`user_response_host_session` must equal the canonical answer Source session; it is
server-generated correlation, independently distinct from the raw request session. Selection
by searching answer text or reply array position is not Decision authority. Equal
answers in distinct items remain distinct request/index identities; missing or
ambiguous coordinates do not qualify. Non-Decision learning consumers retain their
existing bounded answer-matching contract. Duplicate
requests, replayed request/index replies, already-consumed Decision reply coordinates,
stale or future responses, unknown request turns, foreign sessions or replies outside
the current invocation's turn cannot establish authority. The result preserves
raw-envelope and answer hashes, request identity/index/order, original
request/reply/invocation turn IDs and the original user event identity. All canonical
Source/actor/Project/Question/revision/response-relation/receipt/Decision/history
requirements remain independent, including agreement with explicitly supplied
Decision Work scope and selected alternative. No raw reply alone proves a canonical Decision.

`decision_selected_answers_persist_without_host_envelopes` in the Host MCP test
exports a fresh actual Product bundle after plain and async recording, then invokes
`decision_transport_self_test.py --product` with the actual call arguments, receipt,
result and export. Synthetic host events supply a labeled plain or cross-turn async
transport seam, including the complete envelope's terminal LF; canonical
Source/Decision/response/history are actual persisted Product output. Negative
controls alter Source content/actor, Decision choice/authority and history linkage
and must remain blocking. This is integration support, not a measured campaign.

Diagnostics keep `canonical_bindings_valid`, `selected_answer_transport_valid` and
`failure_kind` separately. A verified exact raw envelope stored as `user_turn` is
`raw_envelope_as_answer`, not independent proof of user-answer fabrication.
Canonical actor/Source/Project/Question/response/witness failure remains
`canonical_provenance_invalid`. Both fail Decision integrity and remain hard blocking;
no qualitative policy or canonical authority check is relaxed. Raw-envelope hashes,
selected-answer hashes, request/session/task/index/order and canonical Source hashes
remain separately inspectable without retaining conversation bodies in diagnostics.

Evaluator policy identity `evidence-evaluation-17` includes the changed evaluator
file hashes; new evaluations also retain their evaluator Git revision and previous
immutable evaluation reference. Preserved failed raw evidence and canonical records
are never rewritten or converted. Re-evaluating them creates a separately identified
append-only result and does not promote wrapper text to canonical answer authority.

Interaction diagnostics consume the same canonical-validated Decision response
facts. They count unique `(raw session, task turn, user client)` events, so one
multi-item response used by multiple independently valid Decisions counts once.
Learning response diagnostics use the same raw interpreter with current-host user
Source evidence, retaining their distinct non-Decision meaning. Counts remain
factual and supply no semantic threshold. Synthetic tests cover identity, exact
text, request acceptance, ordering, ambiguity and canonical-provenance rejection;
real conversation bytes are never maintained fixtures.

Current-frontier evaluation also preserves legitimate historical Question lifecycles: each obsolete
branch must prove its own dimension-linked pre-write resolution, while the current settled Review
must independently pass authority/closure validation. Historical Decisions do not turn agent-owned
learning into canonical product authority. Scenario labels do not suppress an independent user-owned
outcome outside an internal delegation. Serialized creation order is required when no candidate
creation timestamp/identity ordering is exposed; overlapping creations remain indeterminate instead
of guessing which completion represents production's latest candidate.

A recorded user-owned concern may be settled by subsequent exact source evidence before commitment;
only dimensions that still require user authority demand a canonical Decision. The initial disposition
is historical, while reported current dimensions and disposition come from the last pre-write revision.
Meaningful text manifests such as requirements.txt and CMakeLists.txt are repository mutations; only
known synthetic markers/generated state are excluded, rather than an entire text-file suffix family.
A later Goal invalidates the earlier authority frontier even when the older Goal's Source linkage is
still valid historical evidence.


### Common evidence-bound qualitative review

For an independent review package, triaged inspection includes every pending
agent-review rubric criterion and reports missing evidence. Machine findings
attach exact locators and group related observations. Criteria without a machine
finding remain in the rubric inspection. Shared inspection can be reused across
groups while each criterion requires its own judgment.

`qualitative-review.md`와 `evaluation.json.qualitative_review_contract`가 공통 rubric,
reviewer metadata와 reviewer-safe operation 계약을 정의한다. Agent와 human은 같은 criterion을
사용하지만 immutable `reviewer.kind`를 공유하거나 prose로 추론하지 않는다. Criterion assessment는
maintained `inspect-agent-review`가 먼저 제시하는 exact evidence identity, hash, path와 locator를
reviewer가 실제로 검사한 뒤 작성한다. 각 assessment는 run-wide union과 별도로
`inspected_evidence`를 보존한다. 이 operation은 criterion/sample/repository class 또는 machine
status에서 verdict를 생성하거나 추천하지 않으며, structural preflight는 semantic judgment의
진실을 검증했다고 주장하지 않는다. Reviewer는 explicit relationship으로 machine finding과
불일치할 수 있지만 immutable machine disposition을 변경하지 않는다.
`satisfied`, `violated`, `insufficient_evidence`, `not_applicable`, `not_reviewed`를 구분한다.
Missing observation은 inapplicability가 아니며 incomplete review는 만족으로 집계하지 않는다.
Review artifact의 구조·hash·locator validation은 semantic judgment의 proof가 아니다.
The routed inspection queue uses the specific interaction criteria needed by
each finding. When two findings need the same criterion for the same Work,
inspect it once and keep a reference from every applicable finding group.
The full rubric and each finding's status remain available.
각 citation은 exact criterion과 그 locator의 relevance를 보존한다. Viewer topology,
concrete code behavior와 actual diagram usefulness는 서로의 group-level 판정을 상속하지
않는다. Document usefulness는 primary semantic content와 placeholder/audit-only 여부를,
fidelity는 user choice, recommended alternative, 각 rationale와 alternative-specific
consequence attribution을 각각 검사한다. 이 구조는 phrase별 verdict를 계산하지 않으며
근거가 부족하면 `insufficient_evidence`를 유지한다.
Technical result의 `qualitative_review = not_recorded`는 review publication과 독립이며 기존
qualification은 `qualification_policy.py`가 결정한다. Volicord one-Project/three-Work continuity는
main-campaign journey의 immutable structural finding이 소유한다. 일반 Viewer 수락은 검증된 배포본과
실제 관찰 언어를 확인한 사용자 판정으로 기록한다. 세부 live accessibility, browser input/paint 및
Viewer 조작 지표를 판정할 때는 해당 행동의 직접 관찰이 필요하다. 과거 Decision 충실도는
실제 대화와 정본을 근거로 독립 판정할 수 있다. Conflict는 해당 criterion만 human에게 escalate한다. Authority/context-recovery
insufficiency는 stronger actual evidence와 independent review 전까지 unresolved다. Human은 `resolves_review_runs`로 충돌한 review ID를
명시하며 무관한 criterion을 재검토할 필요가 없다. 어떤 hard violation도 override하지 못한다.
Human conversational capture는 multi-line observation과 limit을 한 response로 보존하고,
`skip`, `already_covered`, `same_as_prior`, `same_as_other_locale`, `cannot_assess`,
`not_applicable`을 prose observation이 아닌 typed `human_controls`로 기록한다. Locale/criterion
reference는 compatible prior assessment를 가리키며 literal answer는 provenance trace에만 남는다.
`insufficient_evidence`는 valid partial citation과 dimension별 observed support/failure/unobserved,
inspected set과 missing-evidence 설명을 보존한다. `satisfied`는 모든 required support를,
`violated`는 적어도 한 required dimension의 observed failure를 요구한다. Required surface,
complete capture, authority와 historical conversation guard는 그대로 적용한다. Partial review의 `not_reviewed`/`insufficient_evidence`는 semantic failure나
qualification success로 재분류하지 않는다.
Work-specific criterion은 모든 5개 Work에 남고, journey-final projection criterion은 represented
Work identity를 보존한 세 projection에 적용된다. CLI group만 `volicord`, `small-python`,
`polyglot-medium` repository class별 일곱 criterion으로 생성된다. Dedicated observation이 없는
class는 일곱 bounded unresolved gap을 남기며 `not_applicable`로 숨기지 않는다.

Naturalistic review-capture support는 `review_captures.py`의 current schema 5 /
`naturalistic-review-capture-5` policy를 사용한다. Immutable source member bytes/hash를 projection
전에 검증하며 origin raw identity와 projected artifact identity를 분리한다. User/agent/Question
semantic omission은 typed reason과 count를 남기고 required direct capture에 대한 `satisfied` 및
`violated`를 거부한다. `insufficient_evidence`는 observation gap이며 Product failure가 아니다.
Excluded arbitrary tool/process/source body의 credential-like content는 package에 넣지 않으며
sensitive scanner나 human/CLI privacy contract를 약화하지 않는다. Synthetic focused regressions는
Work/resume safe projection, provenance, non-semantic exclusion, sensitive semantic omission,
unsupported capture/hash/inconsistency rejection과 decisive judgment restriction을 검증한다.
`answer_projection.py`는 returned Work/Decision claims, recorded action, requested language,
availability와 provenance를 typed selection으로 보존한다. `review_explanations.py`는 measured
call/turn observation과 별도 post-session lifecycle의 before/plan/response/record/readback을 연결한다.
Missing typed semantic content는 explicit omission이며 later canonical/generated material로 채우지 않는다.
Maintained campaign/review/qualification tests는 actual collect/evaluate/package/record/copied-lineage
consumer를 통과시키며 fresh outer hashes로 바꾼 inner claim/basis/provenance corruption도 거부한다.
Current schema/policy/dependency identities와 private omission/locator contract는 `qualitative-review.md`가 소유한다.
Real conversations와 실제 third-party literal은 maintained fixture로 추가하지 않는다. 이 synthetic
support 결과는 실제 campaign package readiness나 independent review를 증명하지 않는다.
Post-hoc review의 optional immutable machine run은 current machine schema/finding semantics와
run ID/receipt를 검증하고 recorded policy identity를 보존한다. Changed qualitative rubric과의
current-policy equivalence를 주장하지 않으며 qualification은 여전히 exact current policy를 요구한다.

The current finite review mapping includes Work-only validation-attribution and
shared-direction findings in same-Work interaction/source-grounding review. B/C
have no context-recovery criterion because they are not resume pairs; those findings
must not become mechanically unreachable review duties. This mapping never changes
hard violations, missing execution evidence or unresolved raw/canonical conflicts.
Regression controls retain both resume and non-resume applicability and exact-sample
binding. Policy changes append an evaluation of unchanged originals separately from
fresh changed-Product measurement.

### Append-only evaluation identity

`dogfood-campaign evaluate --campaign-root <input> --output <new-run>` reads an
immutable evidence set without changing Campaign metadata, inventory or artifacts.
The output must be outside the Campaign and is published once with a receipt.
Omitting output selects a new sibling run directory. The same operation performs
re-evaluation; `--previous-evaluation <file>` retains the original run ID and byte
hash for comparison without interpreting historical policy as current authority.
Missing historical evidence is never synthesized or upgraded.

Machine schema 4 separates Product `candidate_head`, evidence-set SHA-256,
`evaluator_revision` and implementation file hashes, policy revision/hash, random
run nonce/content-derived run ID, and consumed qualitative review IDs (empty for
machine-only evaluation). A later evaluator HEAD may inspect an older candidate;
only fresh evidence can establish the behavior of a different Product candidate.
It retains five Work observations and three repository-journey observations, with
the exact `3 journey / 5 Work / 3 resume-pair / 8 session` coverage projection.
Collection-time `review_meaning_sha256` values remain immutable claims of the
retained, hash-verified projection producer. When that producer differs from the
current evaluator, verify the observation coordinates, raw/payload/answer hashes
and lifecycle index independently of those derived meaning hashes; validate their
recorded shape without treating them as current-policy meaning. The manifest,
raw captures and retained producer byte bindings still verify exactly. With the
same projection producer, meaning hashes also recompute exactly. Current review
meaning is derived anew for the append-only evaluation and review package; no
historical hash is rewritten or promoted to current-policy authority.
Copied result-lineage verification applies that same boundary before comparing
review captures: verify the recorded collection and raw observation bindings,
derive current meaning from those copied raw inputs, and compare it exactly with
the current-policy review projection. The historical producer's meaning digest
cannot substitute for this derivation or reject a legitimate policy change.
Review packaging consumes the external immutable evaluation receipt rather than
requiring registration by mutating the Campaign. One evaluator serves collection
and re-evaluation; historical run bytes remain addressable, never rewritten.

### Maintained replacement qualification and operator authorization

`qualification_policy.py.contract()` owns the finite criterion authority and escalation
policy. `machine_findings` owns machine certainty/disposition and semantic jurisdiction.
`dogfood-campaign qualify` verifies immutable evaluation/review identities and publishes
`qualification.json` with exact input references. `blocked`, `unresolved`, `qualified`
are distinct. Missing evidence never becomes inapplicability or satisfaction. A schema-valid
review is a recorded judgment, not verified semantic truth.

`approve-phase-9` is a separate explicit operator action with the exact
`approve-phase-9` authorization assertion. It rechecks the qualification's complete
input set and current policy and refuses missing technical evidence, hard violations,
unfinished reviews or unresolved escalations. Its immutable approval embeds the complete
qualification state and binds the original qualification bytes/hash. Operator identity
is declared, not authenticated; the cooperative filesystem does not provide signatures.
The engineering agent must not exercise this operator action without explicit authorization.

Completed result discovery uses `publish-result-lineage`. Its default create-only location is
`<campaign-parent>/results/<qualification-run-id>`; an explicit durable `--output` may be used
instead. `index.json` and its receipt bind the exact Product candidate, `evidence-set.json` bytes,
evaluation run/evaluator revision/policy, every recorded qualitative review, qualification run and
optional approval. The package copies the immutable artifacts with relative paths and excludes the
qualification input file's absolute staging paths. `verify-result-lineage` performs independent
hash/identity/policy/receipt verification and replays the qualification aggregate from packaged
evaluation and recorded reviews using only copied contents.
The exact campaign artifact inventory accompanies those copied sources and is
verified before lifecycle preparation discovery. A missing inventory is a missing
replay input, never an empty steward history; all inventoried files must remain
present and hash-identical.
The same common criterion scope
also preserves unresolved required gaps when no review was recorded; insufficient replay input
cannot support success. This checks semantic agreement, not external authentication or operator
authorization. Therefore `/tmp` is allowed
for transient preparation but is never the sole authoritative discovery path. A later evaluation,
review, qualification or approval publishes a new lineage; it cannot mutate Campaign evidence or
claim that a later run belonged to the original candidate execution.

The naturalistic Dogfood definition declares only
`technical_evidence_dependency = verified_current_contract_gate_capsule_archive_for_exact_candidate`.
It does not enumerate V11 leaf names or counts. A V11-only technical leaf may evolve without
changing Dogfood task or topology definitions; the gate and its current report checker own
technical coverage. Review preparation and qualification do not execute Final, provider, or
V11. Missing, failed, wrong-candidate, stale-contract, or tampered evidence cannot qualify.

The maintained candidate technical gate remains authoritative and unchanged. Qualification
requires a capsule matching the independently verified archive's completion transition for
the exact Product candidate, followed by exactly one successful `archive_publication`
continuity record when completion restores readiness. The prior continuity prefix and all
other fields must remain unchanged; the publication observation must bind the same HEAD
and a clean worktree through the gate-owned candidate check. Failed or blocked completion
cannot be promoted by publication. Before fresh Dogfood preparation, the real
`qualification_policy.verify_technical()` must consume that candidate's applicable retained
gate capsule/archive successfully, with its output and numeric exit preserved.
Policy changes never trigger expensive technical execution.
Use the [responsibility/reuse matrix](#32-validation-responsibility-and-evidence-reuse)
to distinguish candidate technical qualification from current-installation readiness
and fresh user observation. A different engineering candidate requires its own gate;
an already verified applicable exact candidate does not require another execution.

Focused capture/campaign, real-Git repository-state, evidence-controls and machine
self-tests exercise both Codex surfaces, strict negative provenance and activation
bindings, dirty zero-commit multi-Work collection, multi-commit Work history, combined
commits, partial/reverted path correlation, retained Git facts and atomic publication
rejection on actual state/hash mutation. These fixtures are synthetic support and
supply no fresh Naturalistic or authoritative-gate result.

### Machine authority audit

The sole finite disposition contract is
`rebuild/validation/dogfood/machine-policy.json`. It names every maintained integrity,
behavior, execution and procedural rule, its owner, rationale, uncertainty authority
and permitted semantic review groups. `machine_findings.py` validates complete coverage.

- Exact `project_resolve`/Recall counts and total operation counts are retained as
  advisory efficiency observations. Composite recovery/ordering predicates require
  qualitative review; observed conflicting Project/session identities remain hard.
- Lexical task/coaching tests, investigation sufficiency, discovery order, no-change
  deliberation, terminal Checkpoint selection, path-count and operation-count proxies
  cannot terminally reject naturalistic work. Their original check values remain intact.
- Question necessity, authority applicability, learning proportionality and source-grounded
  document/interpretation usefulness use the common rubric. Structural HTML checks are
  observations and never direct human-observed accessibility or usability evidence.
Current-host response attribution uses the unique latest captured user message
before the tool invocation, in the invocation's task `turn_id`. The accepted async
request can originate in an earlier actual turn of the same raw session; request
completion, exact call/index/title, lifecycle membership and replay checks bind it
without rewriting either turn. A Codex task can retain
multiple distinct user `client_id` messages, including an asynchronous Question
reply; uniqueness of task `turn_id` is not a response requirement. The current
response must still match caller and canonical Source text using the maintained
directional transport comparison and exact Project/Question/revision/receipt,
response-link, Decision and history-witness predicates. No text-based search for
an older answer, future answer, cross-task message or ambiguous latest message
can supply authority. Machine basis retains both task and user-message identity
and capture sequence/hash; the internal HostAdapter session remains distinct.

- Canonical Decision response/Source/Question/receipt/witness integrity, measured Project
  and session provenance, raw mutation, credentials/privacy and candidate binding remain
  hard. An evidence-attributable numeric failed required validation after the last material
  mutation also remains hard. Evaluation preserves each verification execution instead of
  selecting the last validation-looking command: task-required/diagnostic role, focused or
  broader aggregate scope, numeric outcome, baseline/setup-environment/candidate attribution
  and evidenced supersession/recovery are independent fields. An equivalent pre-mutation
  success followed by failure is candidate-attributable; an identical failed pre-mutation
  execution/output can establish known baseline failure. A later numeric success recovers a
  failed validation only when its same-validator semantic profile covers the failed scope in
  the same working directory. Exact reruns retain an equivalence relationship; changed
  environment and inspectable broader-scope reruns retain distinct invocations and a covering
  relationship. A narrower rerun, scratch/prototype success, unknown command or different
  validator does not erase a failure. Exit 126/127, missing module and permission/setup
  failures remain preserved setup-environment executions: correlated covering success marks
  recovery, while no such success leaves incomplete review-required evidence rather than a
  candidate-attributable hard failure.
- Raw execution and canonical Checkpoint verification reconcile only through the persisted
  invocation fingerprint plus numeric exit/termination and ordered Source identity. Labels,
  outcome prose and textual similarity are not correlation keys. Canonical outcome comparison
  reconstructs only the Product's typed behavior-preserving compatibility-note enrichment;
  matching declared/canonical passed evidence therefore reconciles without discarding the
  enriched value. Any other exact-identity outcome disagreement remains an explicit conflict.
  Missing/ambiguous command classification or attribution is reviewable, never success; an
  echoed success cannot establish a numeric outcome. A later broader diagnostic/aggregate
  failure does not replace a successful required functional verification unless inspectable
  baseline or correlated same-validator evidence attributes that failure to the current
  candidate.
- Hard facts are extracted independently of broad procedural checks, so a redundant
  Recall cannot erase an identity conflict, and a positive review cannot waive a failed
  required validation. Review-required findings need explicit evidence-backed relationships
  in their permitted semantic group; they never automatically pass.

Historical campaigns without an immutable collection receipt may use `dogfood-campaign
diagnose --campaign-root <historical> --output <new-run>`. Superseded schema 1–3 campaigns receive
identity-and-inventory-only inspection; they are not upgraded or routed through the current Work
evaluation engine. The helper hashes historical inventory, metadata and raw rollouts before/after.
It does not add missing evidence links, create a collection receipt, rewrite rejection results or
qualify any candidate. An intact current collected campaign instead
uses the ordinary `evaluate` append-only operation. Sanitized fresh fixtures prove the full
re-evaluation contract; historical incomplete diagnostics prove only what was observable.

Current Naturalistic preparation freezes task bytes, workload-intent selection metadata
and deterministic identities without semantic expected answers.
No pre-execution semantic reviewer dimension, profile reveal, reconciliation,
or Work seal is an admission condition. Post-hoc additional material outcomes
are recorded in qualitative review against actual Work evidence. Semantic
disagreement remains review evidence; it cannot alter immutable task,
session, Project, candidate, or raw hash integrity.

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
limits. A malformed start capture, resume capture or canonical bundle identifies
the failed input and preserves the other verified observations. Evaluation reuses
normalized captures only after checking each reference against its bound bytes
and rechecks the collection before publishing an evaluation. Successful-call
counts do not attest correct recognition, authority, quality
or adequate interaction coverage. Follow-up turns without matched response operations
remain visible as user turns. The machine run and reviewer selection expose the same
raw-derived summary, including when no machine run or raw-rollout selection was supplied.
Immutable raw rollouts require explicit selection as inputs to bounded reviewer-safe capture projections.

`campaign/campaign_interaction/interaction_coverage_adequacy` is a required campaign
criterion. Review considers planned and actually executed intents, raw interactions,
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

### Candidate-bound live display support

[Viewer observation](../../validation/dogfood/viewer-observation.md) is maintained
focused support alongside the existing browser/explanation tools. Renderer context
and actual Chromium capture bind process/executable, Runtime/Project/view/subject,
en/ko, explanation state/generation and canonical/Source/Analysis basis. The
`viewer_context_browser.py` runner uses the maintained explanation seed and public
Operations commands with labeled structural fixture prose. It retains distinct
absent/current/stale/regenerated captures, Decision state, actual native 200% zoom,
attachment/detachment and wrong-executable controls. These results do not establish
active-host prose quality, authenticated external activation, human experience,
a measured Naturalistic campaign or technical gate success.

Human observation/receipt schema 4 adds only displayed contexts and each locale's
personal-inspection declaration to the existing grouped observation/limits model.
Both locales' contexts precede any English reference. Closed validators, image
hash checks and copied review/lineage bindings preserve evidence identity; human
judgments remain self-reported. Source-independent review verification retains
context metadata and original image hashes, while images stay in local capture
directories and require separate retention for later visual inspection.

### Product-backed Dogfood evidence support

The maintained runner is `dogfood-campaign rehearse-evidence --candidate-head HEAD
--output ABSOLUTE_NEW_DIRECTORY`. Standalone execution is diagnostic support only.
It requires the current clean candidate, installs actual CLI/MCP/Viewer binaries,
and prepares the complete 3-repository/5-Work/8-slot support topology. Source and task
construction and scripted conversations are explicitly self-authored. Actual hook,
MCP, explanation preparation/record/readback, documents and Viewer artifacts traverse
the same campaign collection, evaluation, reviewer-safe preparation, recording,
qualification and copied-lineage implementations. Actual process samples belong to
support and cannot supply Naturalistic memory. No provider or host chat is dispatched.

The fixture independently specifies unresolved/blocked inner expectations. Missing
technical evidence, unreviewed criteria and absent direct-human observations remain
visible. Pipeline success requires their honest policy treatment, positive process
binding, negative-control rejection and copied verification with original staging
unavailable. Fixture explanations prove structure, not model authorship, language
quality or human understanding. Genuine active-host en/ko explanations and live
content/browser/cost proofs remain separate candidate-bound supporting evidence.

### Measured campaign preparation status

The [campaign preparation pack](../../validation/dogfood/campaign-readiness.md)
records pinned target proposals, unresolved target/task authorization, exact-user
Purpose provenance, coverage collection paths, optional resource scope and separate
en/ko human display-context requirements. Proposed tasks become frozen only after
user approval and successful maintained preparation; outcomes remain future evidence.
Local support pipeline success does not authorize measured launch or Phase 9.

### Mandatory local rehearsal stage and portable evidence

The current gate requires `dogfood_rehearsal` after successful ordered Final and
mapped-contract execution and before either authorized external stage. Only its
isolated self-test belongs to cheap-admitted support; a full diagnostic is not reused.
The direct runner validates the gate-parent-issued Final binding, installs the clean
candidate, owns isolated Runtime Homes/processes, and verifies current identity again
before exit. A 1,800-second total bound and bounded component operations preserve
failure evidence and reap owned processes. Legacy reference paths are excluded from
Volicord support-session analysis; this explicit support scope does not narrow any
Naturalistic repository requirement or separately collected CLI observations.

Capsule `gate_invocation`, stage count/status, fixture and producer SHA-256 inventory,
three executable identities, real wrapper exits/timestamps/stream hashes, bounded
pipeline controls/inner limits and canonical result hash are jointly required. The
inner expected qualification is `unresolved` with technical/human evidence absent,
189 gaps in the diagnostic sample, and no operator approval; counts are observations,
not fixed success quotas. Deliberately contradictory shared answers remain hard
findings. Copied lineage with refreshed semantic-contradiction hashes is rejected.

Archive retains only the bounded rehearsal JSON and wrapper/source identities. Its
verifier checks result/capsule/manifest equality, exactly one actual invocation,
ordered successful Final before rehearsal, and no provider/preflight/V11 start before
rehearsal teardown. Failure/tool blockage prevents later stages. Invalid or private
result bodies stay private and are never copied into the portable capsule; raw logs,
source copies and screenshots remain separately retained. Existing 256 KiB member and
512 KiB compressed bounds remain enforced. Report, archive completion and technical
qualification consumers require the same current stage. The gate retains the
digest of the exact parent binding bytes it issued when it attempts rehearsal.
A retained success or failure with a parent binding must match this gate
invocation, its Final digest, and the separately retained issuer digest. Only
the digest of the parent binding enters portable evidence. The
only retained result without that binding is a pre-binding failure with no process,
executable or pipeline evidence. If the wrapper cannot spawn the rehearsal, it retains
its execution observation without an inner result. Missing historical stages
are not upgraded into current readiness; old archives remain immutable. The verifier
inspects retained evidence rather than rerunning Product or authenticating a human.

Passed technical qualification retains the rehearsal contract/status/result hash;
qualification validation and copied-lineage replay require that closed identity.
The inner `not_provided` path has no gate input or retention dependency.

The mandatory stage also proves two independent temporal scenarios from actual Product entry points.
Small Python's authored Work slot records current generated Recall before and after successful
`canonical_mutate/correct_context`, then a fresh resume read. Polyglot's Work retains completed
revision-1 en/ko explanation lifecycles, corrects its expression through MCP, and completes revision-2
lifecycles before the existing document/final-collection freeze. Original Goal Sources remain unchanged;
both authorization Sources are separate self-authored support. Raw capture bindings and historical
attempt/preparation/response/record/receipt/readback bytes are never edited to make regeneration work.
Each retained historical observation verifies against its own basis; only the causal selected final
observation must match current Product publication. All four lifecycles and the temporal capture's
revision/authorization locators survive reviewer preparation and verification of a copied lineage
after original staging paths disappear.

Required temporal controls are `historical_explanation_regeneration`, `temporal_recall_correction`,
`mismatched_final_current_plan`, `tampered_historical_explanation`, `incomplete_attempt_fallback`,
`explanation_scope_boundary`, `post_correction_old_revision`, `future_correction_scope`,
`missing_temporal_evidence`, and `missing_temporal_evidence_with_violation`. Disposable evidence variants
exercise maintained readiness/lifecycle or Naturalistic observation consumers and the current machine
disposition policy. Deliberately changed return payloads are verifier sensitivity tests. Missing revision
evidence is scoped indeterminate; independent action contradictions remain hard-blocking. Portable stage
results require closed observation coordinates, revisions, distinct Sources, lifecycle artifact bindings,
actual correction process identity, retained finding/control artifacts and copied lifecycle/capture hashes.
Rehashed missing controls or bare success labels cannot satisfy the current contract. Fixture/producer
hashing covers these obligations without upgrading historical archives or changing stage order, topology,
resource budgets, external transmission scope or inner unresolved qualification.

### Temporal explanation evidence support

`explanation_evidence_self_test.py` retains the two-completion correction regression and
independent pending/failed obligation, unchanged-basis, wrong-current-plan, historical-byte,
subject/language, relationship and exact-current schema controls. The actual Product test
`campaign_explanations_preserve_corrected_history` in Operations `explanation_cli` seeds a fresh
disposable Product fixture and invokes `explanation_product_support.py` through public CLI
export/prepare/record/correct/readback for Work/Decision in en/ko. Campaign admission and raw
mapping are explicitly synthetic seams. Punctuation correction uses a distinct authorization
Source and checks original Goal Source associations. Authored structural payloads cannot prove
host authorship, translation quality, Naturalistic experience or official gate success.
Focused campaign, document realization, reviewer and copied-lineage consumers challenge the same
selection contract. Preserve before/after runner results privately; maintained tests own repeatability.

### Runtime coverage boundary support

Current resource schema 3 retains operator waiting/active/unknown expectations and
all Runtime tick registrations/samples. Real sibling controls exercise active plus
known waiting, unknown/expected gaps, sequential launches and EOF, sampled abrupt
exit, pre-attachment exit, zero samples, active detachment and observer interruption.
The maintained lifecycle self-test additionally checks registration failure, PID reuse,
restart, inaccessible identity and sample gaps. Simulations are negative support only;
raw earlier samples, process exits and stop/interruption facts remain inspectable.
An exact scoped Source observed before an interrupted turn ended can substantiate
the already recorded Checkpoint in that turn. The capture, Checkpoint and Source
must agree on identity, invocation and numeric outcome. Historical reconciliation
does not complete the interrupted turn or supply a fresh execution to a later one.
An interactive reader producer on a local Linux filesystem can hold a lease bound
to its campaign candidate, Work role and attempt until its terminal receipt is saved.
If the lease closes with no valid receipt, the watcher stops and preserves the
captured first-reader bytes in a diagnostic archive. The lease records loss of the
supervisor only. The host exit code and descendant cleanup stay unknown without
their own evidence. The diagnostic survives a watcher restart and does not qualify
the campaign. A retry uses another attempt directory.
Collection, review and copied-lineage validators recompute current verdict and frozen
Runtime/repository binding. Historical campaign resource files are not decoded through
a compatibility branch, relabeled or rewritten. Operator declarations are independent
expectation evidence, not authenticated process or human/session attribution.

Every tick's registered `running` instance must have its own same-Runtime sample
reference and primitive sample in that tick interval. Schema 3's instance-scoped
`inaccessible`, `gone` and `identity_rejected` tick states already preserve failure
limitations; global errors, another instance's sample or a later confirmed stop
cannot cover an unsampled running fact. Independent retained-evidence mutations
remove both sample and reference and recalculate counts/peak; validation must still
reject them. Waiting and positively confirmed termination remain valid controls.

### Required retention and launch rehearsal controls

Rehearsal process failure preserves the original operation traceback separately
from cleanup diagnostics. MCP timeout diagnostics identify request/operation but
exclude request arguments. Cleanup drains complete stdout concurrently with EOF
termination, retaining the existing 60-second response and 5-second cleanup bounds.
Real child-process controls cover primary plus cleanup failure, healthy EOF with
output exceeding pipe capacity, and nonzero termination without a primary error.
The rehearsal uses the shared signal deferral during command and MCP cleanup.
Repeated interruption leaves the first failure and the cleanup observation
intact. Completion requires a confirmed process-group cleanup.
The rehearsal atomically replaces the private process manifest and its terminal
result after writing and synchronizing the complete bytes. An interrupt
observed before terminal success is committed produces a failed receipt.
An interrupt observed after the terminal replacement preserves the committed
verdict. A private diagnostic write failure cannot replace the earlier failure.
Editor-triggered searches over generated clones/builds are an environment cause to
diagnose with CPU execution/run-queue observations and same-binary fresh-clone
controls. A clean checkout outside the watched workspace may run the unchanged
full gate; it supplies no exception to workload, timing, candidate or archive rules.

Post-session resume materialization records `runtime_home_copied` from the
actual Runtime path used by its candidate operations. Immutable reprocessing
therefore reports its private copy; live collection reports the original Home.
This collection-time fact does not describe the measured fresh-session launch.

The Project identity observer distinguishes a successful `project_resolve` lookup
with `status = not_found` and no Project identity in either request or response
from calls that assert an identity. This lookup supplies no identity; later explicit
initialization/Recall must still supply the single consistent Project. Malformed,
missing resolved identities and contradictory not-found identity fields remain
integrity errors. Mandatory authored collection controls cover both boundaries.

The existing mandatory local stage additionally requires `retention_metadata_round_trip`,
`retention_oversize_atomic`, `candidate_shell_route`, `resource_expectation_lifecycle`,
and `partial_process_sampling`.
Its closed `boundary_evidence` binds actual successful wrapper/process streams to five
metadata-heavy Work/Decision en/ko prepare/record/readback and campaign collection/review
lifecycles, inclusive retained-size bounds, atomic actionable oversize failure, explicit
installed CLI/Runtime/repository routes in conflicting login/non-login shells, and real
sibling lifecycle/coverage positives plus identity/error negatives. The support roots,
Source actors, realizations and operation schedule are authored fixtures, never human
or measured Naturalistic evidence. Invalid/missing/misclassified controls remain rejected
even if the outer summary is rehashed. Producer identities include every boundary runner,
readiness probe and shared Rust fixture constructor. Existing archive/dependency/technical
consumers use this one closed contract; no old-stage decoder or additional external stage
is introduced. Actual-host tool-shell readiness remains separately required and is not
supplied by these local shell controls. Gate ordering, transmission scopes, resource
ceilings, topology and expected unresolved inner qualification remain unchanged.

The retention byte-oversize input measures the actual prepared response capacity
and exceeds it by exactly one compact UTF-8 JSON byte. Its paragraphs remain within
the independent 16,384-character bound, distributing multibyte padding across
existing paragraphs to isolate the byte failure even when the first paragraph
already contains substantial text at the current 49,152-byte ceiling. The Product
must report the actual byte capacity and preserve the previously recorded output. The existing
`explanation_budgets` regression separately exercises paragraph-character rejection;
that diagnostic cannot substitute for the byte-oversize control. Rehearsal self-tests
check the minimum, metadata-constrained and maximum capacities with independent
JSON arithmetic and reject inputs that also exceed the paragraph boundary.

Grounded diagram reading checks compare the selected element and canvas screen
positions before evidence activation and after return, including expanded reading.
Equal canvas pan and page scroll are insufficient when a visible connection card
changes the layout above the canvas. Keep these checks in the actual live browser
journey alongside publication-bound code equality and focus/identity restoration.
Exercise both relationship-index and text-alternative origins with the full view
closed before activation. Revealing the SVG during return must not push the actual
activating text link outside its prior reading position.

The partial-sampling control mutates an actual retained two-instance observation,
removing one instance's sample and sampled reference while keeping both running
facts and recalculating derived measurements. It must fail for the running-instance
integrity reason, then validate the untouched retained positive again. The portable
rehearsal receipt retains the relevant current tick/sample primitive fields and
opaque bindings, excluding private registration paths. Its independent verifier
checks full positive coverage, sample timing, counts/peak and the exact negative
transformation without invoking the observer validator. Missing evidence, replacing
the sample/reference with the other instance's, or rehashed passed claims fail.
The same lifecycle proof exercises three sequential Homes and normal EOF.

### Focused understanding and analysis remediation

Independent controls in `current_work_flow` cover unrelated language capability,
same-language out-of-scope failure, retained related reason/remainder/consequence,
shared Repository Source without unrelated Work seeds, actual reference versus call
meaning and absent/current/partial/failed/stale/unknown analysis state.
`read_freshness::analysis_status_is_explicit_read_only_and_retains_failed_attempt_basis`
uses the public selective read and explicit analyze operations without a Work, proving
metadata-only decoding, no read mutation, content-based stale detection, unavailable
comparison, retained failed-attempt basis, explicit recovery and non-current receipt
rejection. Existing recovery/privacy/consumer controls remain required. Work preparation
controls independently compare full same-Work report fields/revisions/Sources and
missing user rationale against canonical inputs rather than regenerated prose.

Focused runs preserve full streams, numeric exit/termination and before/after analyze
samples under ignored `.local/`. These controls do not rerun historical Dogfood sessions
or supply Final/gate/V11 or current-candidate human qualification. Historical b57b47a5
Agent/Human reviews remain immutable diagnostic evidence for their own Product candidate.

Direct CLI controls additionally require meaning-first human scope/state/coverage/
result/next-action output for Rust, small Python and polyglot sources, exact partial
success/error exits and complete structured capability/diagnostic references. An
80-file malformed Rust fixture independently requires each affected Source path to
survive `--json` beyond the host's 64-diagnostic bound, while human output keeps a
useful affected-scope summary. Real maintained three-class before/after samples retain
unchanged capability/outcome fields and every prior representative diagnostic under
ignored local evidence, independently of historical campaign qualification.

Focused Viewer organization support retains semantic order and independent source
claims: Project Purpose precedes ordinary Work reading; compact Work cards keep
lifecycle, recorded action and historical verification coverage. The browser driver
also covers the reused Analysis and Work catalog surfaces at both locales, all three
widths and native tab zoom. Disposable removal of historical coverage and insertion
of a fake flow edge must fail for their intended semantic/evidence reason. Closed
Analysis/Evidence diagnostics and offline fragments preserve inspectability, while
canonical Runtime blockers and related Source/analysis uncertainty remain ordinary.
These checks change no historical Human/Agent review and establish neither human
comprehension nor gate qualification. The Viewer README owns the changed surfaces
and explicit CLI-only analysis refresh guidance.

### Live review evidence separation

Focused Work-history support is `volicord-viewer/work_history` and
`volicord-host/answer_consumers::historical_adversity_is_primary_summary_with_lossless_machine_audit`.
Authored retained, recovered, current-failed/rejected, current-only and later-empty
verification cases cover en/ko, actual HTTP GET, offline snapshots, shared answers,
ordinary CLI and CLI/MCP exact audit. Negative controls hide a current failure,
promote old failure to current, duplicate current state, leak raw micros and remove
full history or one event. Canonical field equality and unchanged database bytes
check read-only evidence retention. `VOLICORD_WORK_HISTORY_CAPTURE` optionally retains
actual HTML in an ignored local directory for before/after DOM inspection.
These controls supply deterministic presentation support only. Changed compact
Overview/Work cards, Work facts/history disclosure and shared CLI/document summaries
require current-candidate observation; historical b57 Human/Agent evidence remains
diagnostic for its own candidate. No Human-review policy or campaign is changed here.

Qualitative-review schema 19 / policy revision 19 separates current displayed multi-Work
and Decision comprehension from retained snapshot and measured-conversation fidelity.
The rubric, qualification policy and copied-lineage reconstruction consume one current
inventory. Direct screen complaints do not establish historical inconsistency; historical
fidelity requires its retained snapshot/canonical or conversation/canonical evidence.
Historical b57 Agent/Human results and direct answers stay diagnostic for that candidate,
not qualification evidence for this changed Product. Existing hard integrity, complete
capture and independent technical rules remain unchanged.

Changed-display preparation is owned by the qualitative-review contract and the authored
`dogfood/fixtures/human-observation-surfaces.json` inventory. Actual changed paths select
a bounded en/ko scope; current candidate/executable bindings prevent reusing b57 displays.
`human_observation_plan_self_test` runs in the existing Dogfood deterministic self-test,
covering scope completeness, no prefilled verdict, preserved unrelated historical claims,
foreign candidate rejection and context readiness before questions. Required Browser,
content and cost evidence stays deterministic supporting proof; current human experience
remains unobserved until direct observation. Do not launch a replacement eight-session
campaign or approve Phase 9 as part of this engineering validation.

Block-local Human support recomputes prepared claims from candidate-bound locale/subject
contexts, retains missing Decision scope as unresolved, and allows unrelated ready blocks
to proceed. Current observation/receipt schema 7 and changed-surface preparation schema 2
replace their earlier contracts; historical artifacts remain immutable diagnostic evidence.
Evidence-backed no-user-Decision inapplicability requires canonical and actual-work scope
inspection. Required-but-missing Decision authority remains independently unresolved/blocking.

The final changed-surface support chain is covered by
`qualification_self_test.FileBoundaryTests.test_changed_surface_answers_survive_recorded_package_qualification_and_copied_lineage`:
authored plan/context/answer, current mapping, immutable record/package, actual qualification
file consumer and source-independent copied lineage. Every maintained live claim is tested
in both locales; historical snapshot/conversation claims stay independently unresolved.
Missing answer trace and reviewer/candidate tampering are rejected, with display/subject/locale
controls in `viewer_observation_self_test` and receipt controls in `review_operations_self_test`.
Conversational intake and copied-package verification check the affirmative direct-observation
answer and both exact prompts against the retained displays and observation scope. They derive
the recorded observation and limits from that same trace. Both verify the same declared controls
and resolve a Korean reference only to the retained direct English response. Preparation consumes
the observation and receipt bytes it verified. Declared standalone JSON retains its explicitly supplied limits.
No authored support answer is a Human result or a new Naturalistic campaign.

The maintained general browser driver checks current Work facts and the compact visible
historical-adversity notice separately, then opens/closes the full history by keyboard and
checks retained adverse states and each checkpoint identity. It no longer requires exact
historical rows in the primary reading path after their disclosure change. Its disposable
`negative-work-history` control removes the disclosure and must fail for the intended
missing-history reason before the restored Product view passes. Prior failed browser
attempts remain failed evidence; supporting browser checks do not establish Human experience.


### Retained qualitative evidence access

Current review capture schema 5, review schema/policy 21, evaluation policy
`evidence-evaluation-19` and qualification policy `replacement-qualification-18`
preserve supported exact invocations, numeric signal/exit completion, available
combined process output, wrapper source/completion, normalized operation detail,
and readable retained canonical Source rows. These remain local untrusted evidence.
Separate stderr/stdout and missing repository contents are not synthesized.
Typed-schema selection gaps can be inspected against complete retained detail;
actual missing/transport-truncated/privacy-omitted semantic evidence stays incomplete.
Execution coverage and interaction semantic completeness remain separate facts.

For terminal Checkpoint verification, a bounded native Codex command-completion
event can supply an exact numeric exit for the same shell invocation when the
model-facing wrapper omitted it. A directly executed, activated `work source run`
can also bind a scoped execution through its returned Source identity. The
collector requires the same Project, Work, invocation fingerprint, observed
completion time and matching sealed canonical capture. That proof identifies a
specific execution, including a later retest after a separately recorded failure.
Unknown or conflicting results remain unsupported. Scoped Source receipts require
the direct output of the installed route. The collector retains wrapper limitations
even when a second representation proves an exit.

For verification-only resume, an activated native Codex command completion can
establish the prior repository read even when the model-facing wrapper is dynamic.
The closed source-reader form requires an explicit repository path scope,
corresponding retained output, numeric zero and bound start/completion times in the
observed turn. Record the native invocation coordinate for Recall ordering and the
conservative completion time for comparison with the start of the Work Source run.
A native batch can supply that read when its source reads all name explicit
in-repository paths and retained numbered output corroborates a path in the
search scope. Approval covers read evidence for the observed batch. A shell
exit does not establish the exit of any constituent. Status lines, externally
scoped producers and uncorroborated numbers cannot establish the read. Distinguish
an unobserved read after Recall from confirmed repository access before Recall.
Short and long spellings for numbered searches and glob filters share the same
explicit repository-scope and retained-output checks.
A later proven read can supply timing when an earlier observed read lacks it.
The scoped check must originate after the last interruption and be followed by a
matching canonical assertion receipt. This proves the specific check and its
continuation. Other unresolved wrapper observations remain visible without making
that check indeterminate.

A first naturalistic Work can complete through verification of existing behavior.
Reconcile the terminal completion and its explicit empty change set with the
canonical Work and named repository baseline. Require the same Work's successful
scoped execution after repository inspection and its separately recorded passing
assertion before completion. Any observed write or unresolved write target rules
out this route. Qualify the baseline and Checkpoint using that evidence and mark
the ordinary-change criterion inapplicable. Missing, failed or foreign executions
do not supply that distinction.

A host-confirmed argument rejection before asynchronous Question delivery does
not enter the reader's conversation as a presented Question. Bind the rejection
to exactly one request and completion in the same turn. Preserve the coordinates
in the raw input and omit the undelivered draft and parser diagnostic from the
semantic review. An unmatched, conflicting or accepted malformed request still
leaves the review transport unresolved.

Focused capture/projection/meaning controls cover numeric signal forwarding, output
absence versus available empty/truncated output, failed-then-successful chronology,
unsupported wrapper limits, Source detail privacy and rehashed invented Source bodies.
`qualification_self_test.FileBoundaryTests.test_retained_retry_and_source_evidence_reach_independent_review_and_copied_qualification`
uses newly authored inputs before collection, then the maintained collect/evaluate,
criterion inspection, record/package, qualification and copied-lineage consumers.
It deletes original staging roots before independent copied verification. Existing
copied controls also refresh every package/review/qualification/lineage hash after
inventing command/output/Source content; unchanged immutable raw/bundle bytes must
still reject those claims. Original campaign/evaluation/review records are never edited.
Missing technical evidence is an unresolved evidence gap; direct human experience
and explicit semantic conflicts retain their separate human authority. These controls
establish no new naturalistic session, authenticated reviewer identity or Phase 9 approval.

### Explicit Product host explanation support

Focused `grounded_reader::overview_uses_purpose_and_recent_cards_without_empty_legacy_sections`
compares actual HTTP and snapshot consumers with independent no-Purpose/no-Checkpoint
inputs, both before and after explicit authored explanation recording. It retains Open
Work and exact detail links without inventing current/completed state. Optional absolute
`VOLICORD_OVERVIEW_CAPTURE` creates disposable fixtures and HTML under an ignored path.
`project_overview_browser.cjs` consumes those fixture paths plus an explicit configuration
(`fixtures`, `bin`, `chromium`, `playwright`, `output`, optional `before_viewer`). It reads
actual loopback pages and exported snapshots at desktop, narrow and 320×568 geometry,
checks first-screen Work meaning, keyboard Work/Source navigation, missing before-state,
closed grounding and overflow. An unchanged older Viewer executable can reproduce the
original order on the same inputs. Fixture `language` selects retained content separately
from both interface locales; missing/stale content acquires no replacement prose.
These are focused technical observations, not a fresh generator assessment or human
comprehension. Run through `validate focused`; browser/font prerequisites and local
loopback permission must be supplied explicitly. Preserve failures as separate runs.

Host `work_explanation` regressions use actual Product Project/Work/analysis/Source
producers and MCP generate/read_source/record, existing managed storage and normal
reading. Authored controls establish structure only, never actual model success or
semantic approval. Negative controls cover request-local retrieval, Project/Work,
Source revision, locator/range/line/hash, snapshot, changed wording, missing before
pairs, current repository changes and deleted copies, preserving previous records.
Existing explanation-budget, CLI, Host consumer, Source, document and Viewer tests
remain focused format/lifecycle checks. Current fixture producers/consumers use
explanation format 2 and document metadata 10; historical campaign files are immutable.

Focused Host `work_explanation` coverage independently reproduces empty canonical
keys with a valid retrieved Source citation through public MCP recording, retaining
the first rejection separately from a later opportunity. A changed Python Work
captures actual before/after Sources and command output, supplies an explicitly
authored canonical Checkpoint through the public Kernel producer, and records the
correct question-specific keys and Source/claim bindings on its first submission.
Wrong-question, missing, unknown and subject-disallowed keys/questions reject
without replacing earlier Managed Derived content; existing Source adversarial
controls continue to cover denied, foreign, stale, hash/range and unavailable-before
cases. These authored controls prove structure and readback, not model reliability,
semantic approval or user comprehension. Fresh external generation, if separately
authorized, preserves original model/tool/first-record receipts without repair or retry.
Source-citation metadata may use the prepared response capacity up to 32,768 bytes
while retaining the 147,456-byte complete envelope and the guaranteed 16,384-byte
capacity for metadata-heavy plans. Host controls exercise a citation-heavy response
above 16 KiB, exact read binding, rejection without replacing its valid record and
unchanged canonical/provider state. Budget controls check the exact prepared
capacity and unchanged raw input, retained envelope and paragraph boundaries.
These authored controls do not stand in for an actual host output. A privately
preserved real output re-recorded after a budget fix retains its original model
request and prose/Source/claim bindings; any new preparation fingerprint and
recording producer identity remain separately inspectable.

`volicord-viewer --test grounded_reader` produces actual changed, equal and
missing-before file observations, scopes retrieval to a live Host request,
records labeled authored structural realizations through MCP, and reads matching
output/Source identities through CLI/MCP, Viewer GET and actual snapshot export.
It checks exact code bytes, original authority, unchanged canonical/privacy state
and changed-source withholding. The optional seed creates only canonical inputs
and Source observations, never explanation prose.
`grounded_reader_browser.py` requires separately recorded current en/ko outputs;
it generates nothing. Chromium exercises exact citation targets with Tab/Enter,
390/768/1440 widths, code/Work/output identity and honest comparison states, and
controlled wrong-Source/fabricated-code negatives. Offline checks run after server
termination with Runtime physically unavailable and networking disabled. The
missing-file checks require the current whole-file or excerpt unavailability
diagnostic; changed bytes require their separate change diagnostic. Replacing the
actual cause with the opposite cause must fail in each Work locale, even while
stale prose and code remain correctly withheld. These are browser-oracle controls,
not a change to Source authority or Product failure states. Preserved
streams/numeric results support technical reading only; independent semantic review,
native zoom, personal understanding, unseen holdout and Naturalistic qualification
retain their separate obligations. Run with `validate focused`; final evidence
requires `--require-clean` and exact candidate executables.

Focused `recorded_explanation_browser.cjs` also accepts actual generated Product
snapshots and an immutable public CLI readback. It checks Source-range/claim hashes
before launching Chromium, then preserves paragraph order, output identity, exact
Source text/locators, purpose labels, keyboard/mouse targets, closed audit priority
and code indentation at 1440/768/390/320 widths. Interface locales and original body
language are separate observations; an English interface around Korean original
prose supplies no English model-generation result. Neutral Work headings keep the
complete original Goal at the opening, never semantic effect approval. Independent Rust title
controls include correctly hashed unsupported causal prose; Python presentation
controls attack rehashed titles/coordinates, unsupported editorial changes, stale
locations and cross-display feedback.
Shared-range disclosure controls additionally preserve each citing paragraph's
question, ordinal, claim quotation, range and hash, with no unrelated range's
claim substituted. Authored multiple-question/same-question observations reach
live and offline readers in both locales; the actual generated-output browser
checks all shared claim bindings against the immutable public readback.
Historical Work B/Click display replay with
missing original inputs stays incomplete for Source-first assessment. These checks
grant neither an independent reader judgment nor literal Human H1/H2/H3 acceptance.

Lifecycle controls additionally reproduce tied-time/random-ID latest-output
selection and explicit deletion versus missing generation. A real SQLite retained
reader forces post-canonical sanitation failure; MCP/Viewer must show Withheld with
neither prose nor code, unchanged retention, and Deleted after explicit repair.
These are local technical regressions, not simulated human feedback.
CLI/MCP recorded-action controls and the source-independent review lifecycle
collector preserve Missing, Deleted and Withheld before-states without flattening
them to Unavailable; an unknown lifecycle state remains rejected.
The browser additionally changes and removes the actual recorded file, then checks
Work and Work-scoped Code withholding and distinct diagnostics in both locales;
the original fixture bytes are restored in a finally block. Code reading preserves
generated language and the same excerpt basis, while offline navigation points to
the already included Work detail without duplicate Source fragment targets.
A genuine current-authorized interactive-host interpretation must separately read
actual Product evidence and record its new output through public operations. Its
generator identity is self-reported and its reading quality is not independent human
approval. No workspace aggregate, gate, official V11 or external provider is invoked
by these focused checks.

Representative reader support additionally observes two explicit regions of the
maintained Operations `explanation_sources.rs`, whose full file exceeds 16 KiB.
`grounded_reader::representative_production_code_preserves_grounding_across_public_readers`
records labeled authored control prose, checks exact shared CLI/MCP answers and
Viewer/snapshot code bytes, and rejects publication after a change outside either
retained region. It also rejects edited prose with old claim hashes, admits a
correctly rebound output with a distinct realization identity, and rejects a
prepared snapshot carrying the old output. Its optional `seed_representative_reader_runtime` creates only
authored canonical inputs and paired Source copies, never generated prose.
The existing browser runner also accepts separately authored `expected_sources`,
path and Goal-title expectations, preserves multiple paragraphs per question,
checks absolute excerpt coordinates and Source-use navigation labels, and
distinguishes unavailable excerpt reads from whole-file read failures. Read-only
SQLite dump and Derived file hashes verify unchanged stored contents, including
retention, across GET/render/export; raw dump bytes are not emitted. A genuine
active host must still read and interpret
the Product plan and Sources before recording; fixture support cannot supply that
event. Neither browser checks nor current-host prose establish human comprehension.

Public-reader adverse-storage controls in `grounded_reader` append independently
authored corrupt and unsupported Derived bodies after a valid Source-cited output.
Actual CLI status, MCP Understanding, Viewer GET and snapshot export must retain
the distinct lifecycle notice and canonical Goal while withholding old prose,
provenance and code excerpts. Reads leave canonical and managed records unchanged;
explicit valid recording restores the same realization/Source basis while retaining
earlier attempts. A separately unreadable privacy database produces Unavailable on
the same consumers without replacing its bytes; restoring the original database
restores the original answer without generation. The maintained contract registry
binds both tests to exact-candidate Final execution. These controls establish local
degradation and recovery behavior, not independent semantic or human qualification.

Grounded-reader browser Code checks compare the ordered ordinary paragraphs and
their original language/text against immutable public CLI answers. Citation claim
detail sections carry their own question/paragraph metadata and do not substitute
for those reading paragraphs. Disposable wrong/missing language, changed prose and
omitted-paragraph controls must fail, followed by restored positive readback.

The V11 restart oracle accepts the same current explanation lifecycle vocabulary,
including Missing, Deleted and Withheld. These states retain their original public
identity and the independent canonical next action; generation absence is not a
failed Work continuation. All non-current states still require unavailable prose,
no generated direction/provenance, and exact Goal/Checkpoint/Source grounding.
Unknown states remain errors. Independent restart controls exercise each added
state through the complete restart consumer and reject revived generated content.


### Historical Work heading presentation support (superseded experience expectations)

Actual `grounded_reader::overview_uses_purpose_and_recent_cards_without_empty_legacy_sections`
seeds a long mixed-language Goal, no Project Purpose and no Checkpoint, with and
without a labeled authored interpretation. Without an authored Heading unit, independent assertions require neutral
localized headings, the exact full Goal quotation and its original-language boundary,
Open Work and unchanged canonical basis in actual HTTP and snapshot readers.
`project_overview_browser.cjs` exercises these actual Runtime fixtures at desktop
and narrow widths in en/ko, including the then-current first-screen structure, exact Work keyboard
navigation, missing direction and Source navigation. `VOLICORD_OVERVIEW_CAPTURE`
retains the disposable fixture for that driver. Original host-recorded output must
also be checked separately; authored fixture success is not generator quality or
human comprehension. All checks use focused validation; no aggregate/gate/V11 or
external model invocation is required by this presentation change.


The coupled explanation hierarchy support uses the same live/offline components.
`VOLICORD_AUTHORED_READER_ROOT=/absolute/ignored/destination cargo test
--manifest-path rebuild/Cargo.toml -p volicord-viewer --test grounded_reader
seed_authored_reading_browser_runtime -- --exact` prepares explicitly authored
en/ko control prose through actual MCP prepare/read/record, for changed/equal/
missing-before two-line files and two observed regions of maintained production
Source-reading code. It makes no model call. Run `grounded_reader_browser.py`
with that `fixtures.json`, candidate `--bin-dir`, existing `--chromium` and
`--playwright-module` via `validate focused`. The driver checks exact original
paragraph/Source bytes, output identity, attributed behavior claims, concise cards,
document evidence, keyboard code regions and retained-before navigation. Historically it also
checked the two-link masthead, absence of obsolete menus/card disclosures/empty
category structures, full-width cards and left-offset document geometry. Both
live and offline Overview/index/document journeys select a single screen.
The representative authored control includes independent heading and synopsis
units; no reference design prose supplies Product facts. Changed/missing
Sources must withhold prose and expose the actual dependency diagnostic outside
any disclosure. Offline reads run with the Runtime unavailable and browser network
disabled. Six serial plus eighteen concurrent actual HTTP reads per case cover
Overview/Work/Code in both locales; streams, request status/errors, numeric process
exits and explicit cleanup are retained. An unreproduced crash supplies no race
proof and warrants no speculative synchronization change. The original host Work
may have expired Sources: observe its Stale display and retained original identity
without extending retention or claiming a current generated reading. Browser,
authored prose, original historical output and human comprehension remain separate
kinds of evidence. No substantive edited output or automatic editorial adoption is
introduced by these presentation changes.

### Reader-document representation support

Focused `volicord-host --test work_explanation` exercises each reader role through
actual MCP generation request, scoped Source retrieval and recording. Forged keys,
changed claim wording, wrong Source revision, language, non-current formats, foreign
Source and multibyte over-budget attempts preserve the prior record. A dependency
cited only by a heading or comparison is withheld after explicit Source-copy deletion.
Partial documents require no invented answers. Existing CLI/Operations budget and
shared-answer consumers remain direct regression checks. This structural support is
separate from the source-derived B/Click layout trial, human review and semantic quality.

The direct Viewer `grounded_reader` command-observation control executes real
bounded commands with numeric exits 0 and 3, without a Checkpoint or test assertions.
Actual CLI/MCP shared answers, HTTP response and offline snapshot distinguish these
observations from missing Checkpoint verification, Open Work and absent acceptance.
Explicit Source deletion removes the dependent observation. Existing contradictory
Work-history and later-change controls verify independent chronology and coverage.

### Source-derived reader-document review

The maintained `seed_reader_document_review.py` consumes an explicit external authored
input (wording, evidence keys, exact original file hashes and ranges), creates only
fresh labeled test controls under an ignored directory, and uses actual MCP
initialize/context/analyze/observe/prepare/read/record. It is not a Product store,
historical import, autonomous generator or unvalidated recording route. Original
assets/feedback are read-only. Historical Work identity is retained as control
provenance separately from fresh Product identity; historical state, checks and
acceptance are never renewed.

`reader_document_review.cjs` drives actual Overview-to-Work entry links, Code, native
citation/return/history, local snapshots, desktop/390/320 widths and code focus/scroll.
Expectations come from the frozen authored input and original Source bytes, not
renderer-generated snapshots. It compares logical SQLite dumps and derived identities
before/after navigation/export, binds binaries and retains complete child streams,
numeric exits/termination and result files. Offline reads disable network and keep
script/form-free internal navigation. Native zoom, real screen-reader use and human
comprehension are separate unavailable/pending observations, not inferred from viewport
or DOM assertions. `grounded_reader::authored_heading_synopsis_and_reading_points_share_public_lifecycle`
covers actual CLI/MCP answers, HTTP and snapshots, and dependency deletion removing
headings, leads and code together. The existing negative/range/lifecycle controls remain.

### Bounded claim-to-Source reading support

Typed applicability controls exercise actual HTTP and public read states for
confirmed change, expired/deleted Source, missing repository comparison and
unsupported/corrupt output. Current comparison timestamps may differ between
nonmutating reads; stable prose, grounding, publication and Source bytes must
remain equal. Browser checks restore the exact Source trigger on Escape, reject
stale fetches and report typed deletion without cached code. Fresh normal Work
output, newly authored transport controls, historical failure/replay and human
acceptance are reported separately; all raw attempts remain ignored local artifacts.

Complete-window controls include a Narrative mechanism after eight large leading
ranges, a three-language claim whose every window must be complete, and actual
maintained function regions beyond the file prefix. Independent original strings
and function markers check full validation/return code, bytes and coordinates in
live/static output. Initial and offline omissions are typed separately; remaining
live citations retain exact paging and lifecycle negatives. These controls do not
assert that every Source fits the inclusion budget or prove human comprehension.
Static windows spanning multiple live pages decorate successive UTF-8 chunks
with the same 4,096-byte / 256-token lexer bound. This retains complete text and
offline syntax cues without expanding live-page or Source inclusion limits.

Host `work_explanation::complete_publication_pages_preserve_independent_units_bindings_and_lifetimes`
uses actual `tools/call` pages, a multibyte unit larger than one page, independently
inspected retained units/citations/provenance, foreign selectors, missing/changed
tokens, equal-wording replacement and deleted Source rejection. It measures
retained/projected/MCP-envelope bytes separately. Real retained large-publication
replay remains a separate measurement; neither authored controls nor replay imply
fresh generation or human acceptance. Every run uses `validate focused`.

`volicord-viewer --test citation_reading` uses a fresh independent polyglot control:
eight large unrelated leading ranges precede one three-Source mechanism, with a
second claim sharing one range. Real Product composition/retention, Operations,
HTTP and script-free snapshot consumers check original bytes, fair unique-range
allocation, order independence, exact claims/snapshots/revisions/range hashes,
UTF-8/page bounds, no writes, cross-origin/subject rejection, changed realization,
deletion, expiry, corruption, unsupported copy format, changed/redirected files and
forgetting. Host's bounded Source test independently requires all seven ranges
with precise clipping; Work controls preserve changed/equal/missing-before pairs
and observed command output with no inferred test success.

Optional absolute `VOLICORD_CITATION_REVIEW_ROOT` retains a disposable authored
fixture via `seed_citation_browser_runtime`. The maintained
`end-to-end/multi-repository/citation_reading_browser.cjs CONFIG` consumes exact
fixture, executable, Playwright, Chromium/fontconfig and private output paths.
The browser fixture copies exact current candidate Operations and reader source files and
explicitly observes three function regions, with separately authored claims; its
prose is not imported from historical feedback or a design prototype. The independent
polyglot regression remains separate. It exercises actual loopback HTTP, en/ko at
1440/390px, keyboard selection,
desktop pane/narrow focus, direct fragment/refresh/history/return, shared claims,
pagination, real Product deletion and unavailable-code removal. Its offline pass
has scripting/network disabled, listener stopped and Runtime physically unavailable.
Original fixture bytes are independent expectations. Private results bind HEAD,
worktree diff, executable/fixture hashes, response sizes/timing, SQL row-state
hashes and screenshots. Navigation-aborted body measurements remain explicitly
unavailable rather than zero or success. This is technical browser review; human
comprehension, semantic entailment and design acceptance remain pending. No new
campaign, provider invocation, aggregate gate or historical-artifact rewrite occurs.

`VOLICORD_HIGHLIGHT_REVIEW_ROOT` instead seeds independently authored adversarial
Source controls for JS/TS, Rust, Python, Shell, JSON, unknown/log fallback,
Unicode/emoji, CRLF, escaped HTML, incomplete fragments and dense token overflow.
The same browser driver checks initial/static and selected live DOM/range text,
equivalent token markup for equal chunks, native selection against the original
plain pane, byte-based pagination, malformed-token fallback and wrong-page denial.
Its 1440/1024/768/390/320 en/ko matrix preserves light/dark JS/Rust and script-free
offline captures, code keyboard scrolling, forced-color scope cues, measured
contrast, DOM/HTML growth and chunk DOM/layout timings. Browser native selection
may normalize line endings or omit a trailing empty rendered line; exact DOM
range/text fidelity and unchanged native selection are checked separately.
The NUL control preserves live JSON and raw HTML bytes while explicitly disclosing
the HTML parser's script-free U+0000 replacement limitation; it is not an assertion
of universal offline DOM byte fidelity. `source_highlight::tests` logs bounded
lexer/render cost without a timing SLA. Existing HTTP budget/Source privacy and
unsupported retained-format controls remain independent and authoritative.

### Historical Product reading/navigation integration support

`viewer-design/product_review.cjs` reads explicitly selected actual Projects through
the production executable, preserving original Work/Decision identities and Source
limits. It checks Work-less/populated entry, all tool journeys, five responsive
widths, exact Source return/history and unchanged canonical/privacy/Candidate rows.
`package_product_review.py` packages unchanged actual exports, reference/baseline
screens and task instructions with candidate/input/executable hashes. It rejects
another HEAD or dirty tracked-source review. Historical designs supply visual and
interaction evidence only; importing a permitted original canonical bundle into a
separate local Runtime does not renew historical execution or user acceptance.

Shared scope and material-limit regressions use independent nested-path, excluded
Source, current failure/rejection, recovered and prior-adverse controls. Public
CLI/MCP/live/offline consumers preserve the same facts; current scope preview is
withheld with unavailable explanation dependencies. The actual Product package
remains separate from authored test controls and exact-artifact human acceptance.
No Final, V11, campaign or provider qualification is implied.

### Current reader experience validation

Linux installation acceptance uses the current V08 requirement matrix, including
real-listener Reader/retired-route checks and exact request-scoped Guarded fallback.
Repeated confirmation and denial must reject before creating a canonical Source;
check the original canonical basis and response as well as the HTTP refusal.
Retired Viewer correction/export requirements route to explicit denial, with
supported memory/document operations retained under their non-Viewer owners.
Reinstall continuity uses complete typed portable export equality and independent
complete CLI selected-Work reads. Bounded Recall may change its explicit transport
omissions as truthful freshness metadata grows; verify visible values and omission
counts against the complete read rather than treating transport shape as canonical
memory. Missing/changed evidence, foreign identity and unjustified freshness drift
remain negative controls. This changes no Product budget or omission policy.

[Reader experience AC ledger](reader-experience-design.md#implementation-responsibility-and-acceptance-ledger)
routes all D/AC requirements to implementation, direct checks and unfinished human
or external conditions. Neutral fallback, single observation date, two-item masthead
plus Project row and Overview Decision/repository-summary expectations above are
historical, superseded by D-04–D-13. Preserve original reports and raw evidence;
record later user rejection separately from original pending manifests.

Use focused checks only for this delivery, inspecting complete streams and numeric
exit/termination/inner results. Separate genuine host-generated actual Work output
from synthetic normal controls and unavailable controls. Preserve first attempts,
repairs, candidate/source/output identities under ignored local paths. Browser
checks inspect actual HTTP and script-free snapshots at desktop/390/320 CSS px;
native zoom, assistive use, content understanding and acceptance stay unobserved
unless actually performed. No aggregate gate or naturalistic claim follows from
these checks. Existing citation/v4/managed retention are regression baselines.

The focused `work_history_browser.cjs` consumer controls cover one Work outline,
related canonical Decisions, folded complete progress/verification originals and
visible failure routes in en/ko at 390/768/1440px across live, script-disabled HTTP
and offline. Subject-bound fact inspection must select the actual Work/Decision;
DOM order is not entity authority. Native document return/fold behavior and live
focus restoration remain separate assertions. Headless geometry supplies no actual
200% browser zoom, assistive comprehension, original-user choice understanding or
human input/paint evidence. Preserve those missing observations independently.

The bounded-catalogue document regression keeps complete Work/history/graph input,
omits an actually known Work Source only from the display catalogue, and requires
all four documents to preserve that exact witness and its stale/unavailable state.
Removing every actual witness must still fail; conflicting freshness stays Unknown.
The actual multi-Work Volicord CLI document failure is a separate integration
reproduction, not inferred from the synthetic control. Output/resource bounds are
unchanged and complete public publication reading remains independently checked.

### Reader evidence campaign admission

[Reader AC-17–25](reader-experience-design.md) supplements AC-01–16. Use the existing
Dogfood explanation lifecycle/validation support, not a second scoring platform.
Admission is per task and claim: historical record reading, presentation regression,
current-format replay, controlled producer/read integrity, genuine task-time capture,
semantic sufficiency and actual human acceptance are separate. Historical B/Click,
review_101901 and regenerated cases retain positive applicability and exact gaps.
An inapplicable required positive with no replacement leaves the AC unsatisfied.

Freeze candidate HEAD/binary, repository/Work/revision, input hashes and Source
identities before evaluation. Bind producer/format, original event times, retention,
original/replay/prospective status, required/available evidence, missing reason,
public consumer/output, retries/manual edits and evaluator order. Source-first
inspection precedes authored interpretation; presentation-first reviewers receive
no answer key. Retest identity/coverage needs explicit evidence, never text similarity.
Classify missing-before, not-observed, inaccessible, unsupported and genuinely absent
individually. Current/unknown/pending/blocked outcomes remain distinct. Read/render
rechecks current authorization and retention even for an eligible historical case.

Preserve original instructions, failed attempts, feedback, prior manifests and outputs
byte-for-byte. New applicability records are append-only and candidate-bound; private
original data stays ignored. A local command caller test must traverse actual public
CLI → existing Source recording → scoped read/preparation/composition consumer, with
failure/termination, scope/lifecycle and read-purity controls. Authored controls prove
mechanics only. Missing current trusted activation/source authority blocks precisely
the prospective capture; no synthetic substitute or global failure follows. Do not
run Final, official V11, gate, Phase 8 qualification or Phase 9 approval for this scope.

Local caller control: `cargo test --manifest-path rebuild/Cargo.toml -p
volicord-operations --test cli_work_sources` traverses CLI file/command capture,
metadata/read, Work preparation/composition/recording and public status excerpts.
Its explicitly authored control uses two real observations of disposable fixture
bytes, an actual named assertion, failure/timeout/spawn denial, expired/deleted
before state, foreign scope and failed body-store publication. It preserves separate
child and recording outcomes, original times and no-read-write/retention behavior.
`source_observations` and Host `source_evidence` supply coupled UTF-8/region/hash,
unsupported-language, symlink, forgetting, corruption and MCP no-execution controls.
None is a genuine prospective Work or independent semantic assessment.

The maintained [per-task applicability report](../../validation/dogfood/reader-evidence-applicability.md)
routes historical B/Click, review_101901, local public-caller controls and the precise
blocked prospective case. Existing campaign prepare/inspect returns per-claim
`reader_applicability` diagnostics bound to the supplied plan/response/read bytes.
Eligibility is an assessment input, never proof of semantic quality or genuine host
activity; self-reported origin/authority cannot qualify capture. Its self-tests
preserve both applicable positives and explicit negative gaps, including separate
missing-before versus missing-before-inspection and expiry/deletion states. The
actual historical Decision reason control uses supported disposable import and
public Decision preparation/read, preserving the original bytes and absent user reason.

### Flexible technical article controls

Current canonical explanation campaign reads use portable format 11, matching
the maintained writer. The generated synthetic fixture includes nullable
`checkpoint_verifications.scoped_run`; absence remains unobserved, not a typed
passing check. The observer accepts only the current envelope, checksums and
lineage. Direct Product CLI round trips plus a writer-version drift/rejection
control cover this boundary. Historical format-9 artifacts are preserved and
cannot serve as current-format positive evidence; no decoder or migration is added.

Focused article production also exercises a shared section/layer index with exact
original unit positions, short unheaded content and rejection of empty/consecutive
headings. Host composition/record tests retain label-only Source dependency while
requiring actual section content. Evidence-heavy preparation stays within existing
budgets by consolidating guidance; no limit increase or evidence truncation is
permitted. These are structural checks, distinct from inspecting current-host
source-rich/no-change readbacks and from independent or human acceptance.

Exact-current explanation v6 uses independently grounded flat editorial fragments,
with whole-realization lifecycle. Focused Host `work_explanation`,
`decision_explanation`, `mcp` and `answer_consumers`, Operations `explanation_cli`,
`cli_work_sources`, `explanation_budgets` and `repository_explanation`, Viewer
`work_explanation`, `grounded_reader` and `citation_reading` exercise the actual
producer/record/public-read/live/offline consumers. New controls include authored
section order, condition/result pairs, all new fragment Source binding, label-only
deletion, missing user rationale and retained recommendation reason. Campaign
validators use the same single current vocabulary; historical artifacts stay intact.
These are authored technical controls. They establish neither genuine active-host
prospective capture nor independent semantic assessment or human comprehension.
No trusted Volicord SessionStart/MCP activation is present in the editing session;
the real-task capture is precisely Blocked, not substituted with fixture prose.
Original historical recommendations support record reading only. No gate runs here.

Independent verification controls: Operations `work_verification` executes real
disposable failing, independent passing and output-only commands through the
existing local caller; public JSON/text reads retain exact Source/operation/window
and selected snapshots without promoting exit to assertion results. Authored
Checkpoint histories preserve free-text quotation, historical failure/pass, skip,
unresolved comparison and current-coverage uncertainty. Host `work_explanation`
reads the report with no generation request; Viewer `work_explanation` reads it
without an article and rejects source-only deletion between render/publication.
Existing Source, retention, forgetting, scoped reads and public consumer regressions
remain direct support. These runs are authored technical controls, not an authentic
prospective user Work, root-cause semantic evaluation or human comprehension.

The new independent-command report reproduced acceptance of a mutated retained
stream by the prior outcome-only command copy reader. Current Work observation
format 3 seals the entire command artifact and expiry in an immutable File Source
using an explicit managed-artifact locator. Focused `work_verification` rejects
same-length/rehashed streams, foreign anchor/Work, changed operation/snapshot,
extended retention, unsupported copies, deletion and anchor forgetting, including
old-render publication. This is an actual production correction with adversarial
regressions, not a renderer workaround or a retrospective fix to old evidence.


Focused reader presentation checks extend `citation_reading_browser.cjs` with one
persistent section navigator, actual destination existence, native fragment target
clearance, offscreen scrolling, mobile focus containment, a delayed permitted
response after close/switch, shared-Source invalidation and script-free navigation.
Exact-candidate screenshots and process/result identities stay ignored locally.
`work_history` compares every typed row directly with canonical Checkpoint facts;
`work_explanation` executes identically labelled distinct runs and checks separate
numeric outcomes, unobserved assertion/environment and complete optional originals.
Optional `VOLICORD_READER_CONTROL_CAPTURE` preserves an actual script-free stale
read after a synthetic correction, explicitly separate from normal host articles.
These controls do not supply a genuine prospective host integration, native zoom,
screen-reader use, independent semantic approval or human acceptance. Prior rejection
remains preserved; fresh Product review is pending feedback for its exact artifact.

`article_reading_browser.cjs` additionally consumes exact current Product Work
readbacks and original permitted Source receipts, without authoring or recording
content. It checks authored-topic navigation, native heading focus/offset/reload,
separate verification/limits, a single article lead, exact Source bytes and claim
return/history at 1440/1024/768/390/320 in en/ko, both live and script-free offline.
Logical store identities before/after challenge mutation by GET, navigation,
Source reads and export. Runtime setup/generation is separate evidence; current
readback equality is never a semantic oracle. Missing real subjects due to current
schema/bundle/Source incompatibility remain class-specific blockers; historical
bytes are preserved rather than converted or replaced with authored controls.

### Operations inspection security and review matrix

Before browser polishing, exercise the actual public HTTP consumer against the
[privacy deny/allow table](privacy-and-provider-boundary.md#bounded-project-data-inspection-threat-model).
Operations inspection tests own the retained domain matrix outside Viewer: mixed
Projects; withheld/expired/cleaned Candidate text; Derived content exclusion and
pending canonical forgetting; Source body expiration and exact Work scope; hidden
match counts, snippets, ordering and fingerprints; cross-Project relation targets;
malformed terms/SQL-like literal input, paging overflow/ties and stale continuations;
wrong Host/Origin and stored HTML escaping; correction/forget after listing; export
barriers and protected-action authentication. Reuse existing lifetime and Guarded
fixtures rather than invent an authority store. Allow and deny checks inspect HTTP
status, actual body and returned identity, not merely hidden widgets.

Then run retained route/function tests plus desktop/mobile browser review with
representative records, empty, restricted and unavailable states. Keep original
stdout/stderr and numeric exits via `validate focused`; no Final/V11. Record route
coverage and actual results in the focused runner output and conversation; preserve
`validation/viewer-design/inspection-review.md` as historical evidence.
Synthetic records establish technical/presentation controls only; human acceptance
and any proposed authority expansion remain separate.


### Scoped verification and explicit retests

Operations `scoped_checks` records actual failing/passing task-owned Python checks
against separately sampled artifact states, exact Checkpoint adoption, restart and
portable import, wrong Work/Project/Source and assertion-evidence rejection, explicit
comparable retests and unlinked/different/missing comparison bases. Operations
`scoped_check_targets` covers non-ASCII/empty/polyglot included artifacts without
claiming that those languages were executed. Host `scoped_checks` permits report
attachment only, rejects remote execution and verifies canonical nonmutation on
rejection. Viewer `scoped_checks` compares independent producer facts across CLI
JSON, MCP, selected Work, en/ko HTTP, embedded typed read models and published
script-free snapshots without any article. Artifact capture is explicitly labeled
task-owned controlled execution, never ordinary-user or trusted-host evidence.
Use the focused runner and inspect original complete streams/numeric results.
Canonical, Source and historical reader controls keep their separate responsibilities;
these controls supply no Final/V11, semantic/human verdict or user acceptance.

### Inspection resource and review-package follow-up

Use the existing `volicord-operations/tests/inspection.rs` domain query resource controls
through `validate focused`. Reuse unchanged stores
for old/current runs sequentially; concurrent readers contend on the same health
lock. Report actual Goal/class cardinalities, not generic Context counts. Ordinary
scale fixtures must include Source/revision support and pass an owner mutation
before measurement; missing-history/support fixtures remain partial-state controls.
Keep query/fingerprint/index counters separate from process CPU/RSS and allocator
counts. First-request measurements do not establish cold OS caches or a new SLA.

`package_product_review_self_test.py` independently challenges raw neighbors,
disguised databases, credentials, symlinks/parents/traversal, changed reviewed files,
active content, PNG payloads, archive structure, candidate/manifest binding and
original preservation. Run the actual Product/native browser drivers, then package
and verify the exact clean committed candidate. File identities are sealed by the
reviewing drivers; raw originals remain private. Use the current Product review
builder/verifier for shareable material, not the historical private evidence copier.
An absent admitted article is not a claim/evidence-navigation positive: technical
fixtures may record explicitly synthetic articles through existing APIs and keep
that origin visible. Native closed disclosures and catalog navigation are exercised
as UI actions. Neither fake articles nor browser success establishes genuine user
collection, semantic quality, human approval, Final or V11.

### Focused three-destination Viewer validation

Repository explanation scope regressions live in Operations
`--test repository_explanation`: same-display-name populated/Workless Projects
retain their exact Project, Work and Analysis subjects through record/read and
CLI; an 800-file Rust/JavaScript/Python inventory exercises complete scope
commitments and unchanged byte limits. Verified metadata supports bounded Source
interpretation independently of a corrupt unrelated graph; corrupt metadata still
withholds it. These are authored technical controls, not real host prose or
independent semantic approval. Use the existing Viewer navigation/citation/
publication and Host repository-reading targets for actual downstream controls.
Real host review packages must bind the same populated Project as its actual
Works, preserve first missing/failed preparation attempts, distinguish old copy
expiry from new observation, and measure large preparation/HTML/time/RSS separately
from small JavaScript results. No read/export creates prose or renews retention.

[Reader AC-26–31](reader-experience-design.md) supersedes Viewer inspector/Tools
acceptance in earlier support reports. Preserve those historical reports unchanged.
Use `validate focused` only here, never Final, aggregate, gate or ordered V11.
Check complete live/offline HTML, old selectors/inspection/management route denial,
actual Work Decision content, exact cited Source open/return, Host/Origin/XSS, wrong
Project and read non-mutation. Retain Operations/CLI/MCP memory, documents, privacy,
inspection and guarded confirmation controls, including no-elicitation fallback.
Record exact args, full stdout/stderr, numeric exit/signal and completion after
each atomic commit. Small workless/populated screenshots are current technical
samples; authored fixtures are not model-generation or human acceptance evidence.
Missing trusted runtime collection authority remains precisely Blocked.

| Entry point | Disposition | Reason / validation responsibility |
| --- | --- | --- |
| Viewer Tools/Decisions/Code selectors, four snapshot tool fragments | REMOVE FROM VIEWER | D-28/30/33; selection, full HTML/offline and browser checks |
| `/inspection`, `/inspection.json`, memory POSTs, document export POST | REMOVE FROM VIEWER | General inspection/administration is outside reader; controlled route errors and unchanged canonical state |
| Work-scoped/applied Decisions, verification, original records | KEEP CONTEXTUALLY | Explicit Work identity, recorded authority/reasons; no fabricated association |
| Work/Repository claim citations and `/citation` | KEEP CONTEXTUALLY | Exact current realization, Source bytes, permission/lifetime and return point |
| Relevant components/mechanisms previously reached via Code | KEEP CONTEXTUALLY | Repository explanation and grounded code citations; no unrelated catalog |
| CLI/MCP/Operations Decision, inspect, privacy, documents, memory | KEEP OUTSIDE VIEWER | Existing domain callers retain authority and negative controls |
| `/guarded/ID`, POST `/guarded/confirm` | KEEP OUTSIDE VIEWER | Actual MCP no-elicitation fallback needs exact request/revision/effect; no generic navigation, dispatch or new grant |
| Current CLI help/README/browser/V11 consumers | UPDATE | Three destinations, contextual Decision/code and retired-route denial; historical evidence is unchanged |

### Evidence-priority and scrolled outline validation

[Reader D-34–37 / AC-32–35](reader-experience-design.md) separate default citation
actions from exact recorded proof. Use focused runs, preserved argv/complete
stdout/stderr/numeric exit/signal and candidate/diff/output identity after each
atomic commit. No Final, aggregate, provider invocation or official V11 is needed
for this presentation delivery. Preserve failed attempts and historical feedback.

Direct consumers are Viewer `citation_reading`, `supporting_disclosure`, navigation,
publication and the maintained `document_navigation_browser.cjs`. Add evidence-priority
controls through actual admission, not static answer strings. Inspect exact HTTP/DOM
and script-free offline output for source-rich Work, independent card/no article,
Workless/populated Repository and related Decision (distinguish authored controls
from actual host production). Compare admitted bindings and original Source bytes;
exercise expired/deleted/wrong-scope refusal and GET/export nonmutation.

Geometry checks scroll before opening; measure summary and list rectangles while
scrollY remains nonzero at 1440/1024/768/390/320. Check bounded internal scroll,
long Korean/English 0/1/12 headings, nested supporting details, keyboard/focus,
Escape, exact target offsets, Source panes/return, history/reload, resize, no-JS
and CSS fallback. A CSS selector or click success alone is insufficient. Capture
exact-current screens early for human review; record technical success separately
from source-first semantics and latest user acceptance. Unavailable host-generated
articles, native zoom and assistive tests are not_observed/blocked, never approved.

Repository breadth/causal completeness and publication/budget authoring changes
remain follow-up responsibilities. Current UI checks must not mark AC-11/34/35
semantically complete or remove correctly admitted citations to save bytes.

Focused repository breadth evidence is maintained in
[the source-first breadth/budget observations](../../validation/end-to-end/multi-repository/repository-explanation-breadth.md).
Its explicit CLI measurement support retains original drafts and process/size/resource
receipts without generating prose or assigning semantic scores. Source-first expected
tasks, generated interpretation, structural admission, independent review and user
acceptance remain separate. Unavailable A/B/D conditions are not inferred from C.

### Work progress publication controls

Focused Operations `work_publication` verifies blank-report state/check failure,
review/rejection/acceptance reset, limits/direction, verification after changed paths,
exact field Sources, missing reports, failed admission, language isolation and
forgetting through actual prepare/compose/record/public projection. Viewer
`work_publication` exercises unfinished progress through CLI preparation, MCP host
production, CLI/MCP reads, HTTP and script-free export, without an article or reads
mutating records. Existing article-only deletion/expiry, Goal correction/forgetting,
no-change report and out-of-order history controls retain independent responsibilities.
Use `scripts/validate focused`; inspect preserved streams and numeric exits. These
are authored controls, not real user activity, independent meaning review or human
acceptance. Current-path actual-record examples and their gaps are recorded in the
existing reader applicability report; no gate, Final or official V11 is invoked.

### Scope-specific Source discovery controls

Viewer `work_publication::large_source_history_uses_scope_only_preparation_and_consistent_inspector_pages`
creates actual disposable Source observations, measures the previous unpaged name
payload shape against the existing MCP limit, and exercises all metadata chunks
through the supported MCP canonical inspector plus CLI Source list. Expected Source
IDs come from observation receipts; duplicate/omitted IDs, foreign Project/Work,
missing token, additions, deletion/expiry and Goal-revision continuations are negative
controls. Preparation remains small for name/summary/article and Source insertion
alone does not stale record-only plans. Operations `cli_work_sources`, `read_freshness`
and Host `source_evidence` retain exact-body/authority/lifecycle controls. Run with
`validate focused`, preserving the failed size/control attempts and final numeric
measurements. These are authored scaling/transport controls, not naturalistic task,
semantic assessment, human acceptance, gate or provider qualification evidence.

### Repository operation publication controls

Operations `repository_explanation::repository_flow_steps_preserve_grounding_order_and_publication_lifetime`
checks ordered Repository operations, complete bounded publication reconstruction,
uncited/edited-claim/wrong-analysis/non-current refusal, atomic failed admission and
Source deletion. `end-to-end/multi-repository/repository_reading.py` exercises the
existing flow units through actual CLI compose/record, MCP, live HTTP and script-free
export. Its Overview and highlighted-code assertions follow the current Reader;
it does not require the retired duplicate repository-summary card or literal raw
HTML source prefixes. This is authored technical support, separate from current-host
normal repository/Work outputs, semantic usefulness and human understanding.

The [investigated publication report](../../validation/end-to-end/multi-repository/investigated-publication-report.md)
owns the focused source-first/dependent coverage, original-publication A/B byte costs,
historical diagram comparison and non-adoption (superseded by required diagrams), real Work identity/recovery limits and concrete
live/offline observations. It supplies no independent or human acceptance. Relevant
controls are Viewer `complete_reader_mechanisms_fit_together_without_dropping_source_dependencies`,
Operations `confirmed_repository_changes_are_distinct_from_unavailable_comparison`,
existing Source/retention/Work tests and current public consumers. Preserve whole
snapshot/noncited dependencies and grounded editorial headings unless another measured
obligation establishes a safe necessary policy change; the report does not do so.

### Critical explanation task correspondence

The maintained `viewer-design/product_review.cjs` and `article_reading_browser.cjs`
require explicit per-destination Source applicability. A required normal code journey
names the exact realization, original unit/citation indices, full unit text hash and
complete citation binding. The browser must find that claim's own action and Source,
read every live citation page in order, verify the complete range hash, and return to
its origin. Static export must embed that declared critical window completely.
Unrelated last-link navigation remains a separate control; it cannot satisfy a missing
critical Source. `absent` binds a particular non-current lifecycle state; `record_only`
is restricted to a genuinely citation-free current Work. Neither replaces a required
normal code journey. Independent name/summary/article, multi-Work/Decision and real
function regressions keep their existing public-consumer ownership.

`product_review_controls_self_test.cjs` challenges changed/missing critical bindings,
replacement, scope and typed absence. `product_review_source_self_test.cjs` takes the
same private config after actual Product export and changes only disposable browser
DOM: remove the critical action while retaining a working unrelated last link, change
its Source identity, truncate code, or omit the window. The actual driver must reject
those counterexamples. Review packaging retains bounded critical identity/byte/page
receipts and separately sealed screenshots; no original Source or feedback is edited.
Run through `validate focused`, preserving full streams and numeric outcomes.
These are correspondence/completeness checks, never an entailment or human oracle.

Reader Source context displays the shared aggregate byte limit rather than a copied
per-window number. The existing complete-mechanism public HTTP/offline control checks
that caption alongside complete production-function windows and deletion refusal.
No capture, admission, retained-format, publication, provider or resource limit changes.
The integrated task's exact committed candidate still requires the authoritative gate;
missing current external authorization blocks only its affected stages, not local
repairs, independent assessment or a concrete review package. Earlier focused-only
scope statements above describe their original deliveries, not a gate exemption.

Current public-consumer comparisons validate positive read-comparison instants but
exclude only `applicability.checked_at_unix_micros` from cross-read equality. Exact
publication, Source/claim bindings, explained snapshots and typed comparison/failure
states remain equal; an independent fresh check is not an identity change. Grounded
Reader controls use complete embedded windows and the shared per-window/aggregate
bounds, separately from the 4,096-byte live citation page bound, and assert the typed
lifecycle's current visible notices. Supporting verification Sources are opened via
their actual disclosure controls before focus/reading; hidden links cannot satisfy a
critical task. A pending response failure must reach the driver's normal failure
record and process teardown rather than terminating Node before evidence is saved.

### Source-first effect comparison

Verification-unit controls use Viewer
`work_explanation::reused_execution_keeps_both_checkpoint_reports_across_cli_mcp_live_and_offline`
and Operations `work_verification`. Shared `WorkVerificationReport` report counting
and `VerificationReportSummary` facts supply public answers and the Viewer digest.
The scoped CLI/MCP verification DTO carries explicit report units/scope, computed
report counts and original-text-only test-count basis even when a full Overview
exceeds its transport bound. Refusal of an oversized Overview remains explicit;
use complete publication pages and scoped verification reads without truncation.
Repeated same-Source reports with explicitly quoted test counts still count as
reports; an unrelated successful report with no test count remains unknown. Exercise
NotRun and empty histories without inferring zero tests. Original outcome strings,
execution joins and report references remain unchanged through CLI/MCP and live/offline
reading. A fresh actual Work readback must distinguish its two reports from the
three-case suite reported in each, without recording a new test run.

`end-to-end/multi-repository/effect_review.py` implements the bounded
[reader assessment procedure](../../validation/end-to-end/multi-repository/repository-reader-assessment.md).
Freeze original files and permitted Product Source receipts before new prose;
record conditions, effect-producing implementations, required callees/callbacks,
bounded non-effects and static/reported/observed scope. Prepare an exact public
publication package before the first comparison response. Preserve its input
hashes/instructions, first response, failures and later feedback in new ignored
attempt directories. Range correspondence alone never establishes an effect.

| Changed responsibility | Producer | Consumer/check | Limit |
| --- | --- | --- | --- |
| Effect investigation and introductory meaning | Shared CLI/MCP explanation preparation | Operations `repository_explanation`, Host `work_explanation`; fresh supported authoring and public readback | Instructions and admission cannot attest semantic truth |
| Source-first effect expectations, attributed verdicts and implementation-range completeness | `effect_review.py freeze/prepare/assess` | `effect_review_self_test.py`; actual unchanged original-module check and original-publication negative comparison | Self-tests establish protocol behavior; actual verdicts remain attributed review |
| Fresh reader meaning and exact evidence | Supported compose/record; shared answers | Actual CLI/MCP complete reading, live/offline Viewer critical Source tasks | Technical checks, dependent comparison, isolated reading and human acceptance remain separate |

Compare shared critical claims across applicable languages/revisions to the same
original basis, never English wording. Changed source/scope needs a fresh basis.
The source-comparison package includes expectations, so it is dependent. A fresh
presentation-first evaluator receives only identified public reading material and
neutral tasks, withholding shared context, defects, answers, previous findings and
feedback. If isolation is unavailable, record that gap and continue permitted
correction. Reject the actual false effect using inspected original implementations;
fixtures containing desired wording or hashes alone cannot satisfy this demonstration.
Use focused checks only for the bounded correction; preserve numeric exits and
report failed/unrun/environment-blocked outcomes without authoritative qualification.

Authoring guidance shares the existing preparation byte bound with evidence.
Keep it concise and exercise Viewer's existing `large_retained_envelopes` consumer
control after changing shared instructions. Preserve original evidence and all
byte limits; do not shrink the positive fixture or raise limits to pay for
duplicated instructions. Full procedure detail remains in the assessment owner.

Actual Product review also namespaces Source captures by Repository/Work destination,
live/offline mode and exact unit/citation indices. Equal coordinates in the two
documents must not overwrite either capture; screenshot writes refuse existing files.
The package consumer selects the same destination-specific names. The existing
`product_review_controls_self_test.cjs` and `package_product_review_self_test.py`
cover that collision and packaging; a fresh actual browser attempt checks the
delivered source/return journeys. Preserve any earlier colliding attempt and disclose
its lost first pixels; later captures cannot restore overwritten observations.

### Citation reading attempt preservation

Citation browser evidence is one immutable attempt per newly created output
directory. `citation_reading_browser.cjs` uses the existing
`product_review_controls.cjs::createOutput` before setup, subprocesses or writes.
Its existing nonrecursive `mkdir` semantics apply: an existing file, directory
or symlink at the output path refuses admission; parents must already exist.
This does not introduce a stronger ancestor-symlink policy than that helper.
No failure, teardown or retry may enter the write path after refused admission.
Accepted attempts retain partial output and the first failure; teardown errors
are additional facts. Retry supplies a new config/output identity and a fresh
fixture, because the supported journey deletes a Source. The retained fixture
seed refuses an existing output rather than replacing its original bytes.

| Changed evidence contract | Producer | Direct consumer | Existing scoped check | Evidence limit |
| --- | --- | --- | --- | --- |
| Exclusive admission before all command streams, HTML, screenshots and result/teardown writes; first failure retained | Citation driver using maintained `createOutput` | Real driver CLI and its config caller | `product_review_controls_self_test.cjs` invokes actual entry point with passed/failed directories, pre-invocation names/bytes, symlinks, setup/spawn/teardown failures and a separate retry | Authored process controls; full real-browser journey still requires fresh fixture and installed tools |
| Fresh retry fixture | `seed_citation_browser_runtime` with either capture environment variable | Citation browser config | Exact scoped `citation_reading` seed invocation, then existing-path negative control | Authored retained Product fixture; no historical replay or human acceptance |
| Shared output controls identity must match | Citation result `controls_sha256` | `package_product_review.py --citation-review` | `package_product_review_self_test.py` actual builder accepts bound supplement and rejects absent/changed controls | Technical file binding only; historical evidence stays unchanged and may no longer satisfy current packaging |

Run these checks through `validate focused`, retaining inputs, candidate/tool
identities, numeric exits and original separate streams. For browser observations,
compare independently recorded original names/bytes before invoking collisions
against successful and failed attempts. Preserve the first partial/failed attempt
when running a new successful retry. Existing complete-window, dynamic applicability
time and disclosure assertions retain their meaning; these controls add no semantic,
human, provider, aggregate-gate or authoritative qualification claim.

### Complete publication read cost controls

Use the focused [complete-read measurement procedure](../../validation/README.md#complete-publication-read-measurements)
for equivalent currently permitted publications. Compare full pagination and
subsequent exact citation journeys, not a helper alone. Preserve original recording
receipts/realizations, source files, selectors, Runtime copy provenance, executable
hashes, all attempts, numeric exits, and before/after conditions. Freeze latency,
CPU/RSS and non-regression criteria before choosing an implementation. Cold-process
and warm-process evidence does not establish a cold OS cache; paired contention
samples do not establish independent tail percentiles.

| Changed responsibility | Producer / owner | Consumers | Direct controls |
| --- | --- | --- | --- |
| Reuse current canonical/privacy/verified Analysis inputs only within Source validation | Operations exact repository/Work Source readers; no retained-format change | Complete publication pages, selected citations, shared CLI/Viewer/export answers | Operations `repository_explanation::publication_requests_recheck_sources_beyond_the_returned_page`; Host `work_explanation::complete_publication_pages_preserve_independent_units_bindings_and_lifetimes`; original-record MCP reconstruction and full Source-window reads |
| Fresh authority and full repository observation on the next request | Existing canonical/privacy/repository owners and inspection lock | Same consumers, including warm/contending readers | Host same-size cited/uncited edits with restored mtimes, replacement/identical-text republication, foreign continuation and missing repository; Viewer `citation_reading` lifecycle/currentness controls; Operations `read_freshness` / `forgetting_recovery` |
| Equivalent public representation and bounded transient lifetime | Existing compact projection and Source body owners | Actual MCP envelopes; live Viewer and offline export | Independent original unit/claim/Source/provenance comparison, repeated/contending CPU/RSS and no persistent read entries; existing complete-window/omission assertions |

Request-owned inputs must be released on return/failure. Shared inputs do not
replace each Source's exact association, lifecycle, format or content checks,
become a freshness receipt, survive forgetting, or renew retention. Keep profiling
in private diagnostics and validation artifacts, outside the ordinary reader UI.

### Competing complete excerpt windows

An allocation change needs a concrete missing evidence window under actual
consumption, even when the window itself fits the unchanged aggregate. Viewer
`citation_reading::important_complete_window_survives_smaller_supporting_windows`
offers complete current implementation windows in authored reading order with a
Source-first binding/fingerprint inspection question. It preserves the original
record and validates all prose roles, shared-range deduplication, complete included
bytes and exact initial/offline omission states. Existing complete-mechanism,
range, lifecycle and public-consumer controls remain applicable.

The [actual consumer](../../validation/README.md#excerpt-competition-consumption)
checks actual MCP reconstruction, loopback HTTP citation paging and CLI offline
export against the original recorded Source bytes. Preserve the negative original
allocation and every environment-blocked attempt. Compare the same publication
with the corrected allocator; do not reauthor, replace Source identities, increase
limits or treat live continuation as offline availability. Original permitted
publications whose complete windows already fit must retain identical excerpts,
claim bindings and omission scopes. These checks establish technical access,
not semantic entailment or a human answer to the reading question.

### Repository reading locale independence

`repository_explanation::repository_cli_keeps_fixed_locale_independent_from_publication_language`
uses actual CLI dispatch with independently recorded English/Korean publications,
crossed fixed locales, a missing language and deleted Source body. It requires
localized deterministic scope facts, unchanged selected prose/provenance and
read-only canonical state. `product_review.cjs` passes its configured locale to
status and compares deterministic Repository facts in actual live and offline
articles. `product_review_source_self_test.cjs` removes and alters those fields
in an actual exported DOM, alongside its critical Source counterexamples. Work
diagnostics retain their separately specified compact presentation.
These are consumer/lifecycle controls, not translation quality or user acceptance.

### Grounded diagram focused support

Use the maintained focused wrapper for `volicord-viewer --test citation_reading
 diagram` and affected producer/host/independent-publication/citation tests. The
controlled Source oracle is the fixture's admission → verification call; real
Volicord and Music Deck outputs require their original records and implementations.
The controlled cases exercise concept and sequence compose/record/public read,
semantic seals, reversed/missing endpoints, removed nodes/guards, changed group order
and parallelism, foreign language/preparation, nested unbound fields/claim spans,
older/newer rejection, failed-record nonmutation, exact Source reading, offline SVG
and text, and Source deletion withholding the complete figure. Shared paragraph
traversal preserves existing correction/expiry/withholding checks.

The host's whole-file/excerpt paired-Source publication control must establish a
Current publication before testing expiry, and bind its retention to the earliest
cited body's recorded deadline. Its ten-second fixture lifetime provides setup
margin for read/compose/record under parallel workspace tests; it is neither a
Product latency guarantee nor a changed qualification ceiling. Observe the actual
UTC deadline with a bounded monotonic wait before asserting the public `expired`
response, Stale projection and absent prose provenance. The separate minimum
one-second Source-body refusal control remains required. Preserve an early expiry
failure as a failed attempt; a later pass alone cannot establish its cause.

Preserve fresh real-output runtime, author inputs, receipts, complete CLI/MCP public
bytes, renderer/executable/source hashes, exports and browser observations under a
new protected ignored attempt. Existing originals and failed attempts stay immutable.
Record supported prepare/compose/record/read/export separately from schema/helper
success. Refresh affected publications after relevant source changes. Static Source
interpretation, controlled fixture success, independent first reading, human
comprehension and device execution remain distinct. Missing isolation is dependent
assessment; missing human feedback stays pending. This task's authorization excludes
aggregate gate/official V11/provider execution; focused support is no substitute pass.

The real-publication `grounded_diagrams_browser.cjs` driver accepts source-selected
`diagram`, `element`, `unit`, `citation`, and `expected_code` plus actual public JSON,
repository/runtime/export and executable/browser paths. It verifies original code
bytes, semantic/publication identity and internal links in desktop/narrow live,
offline and no-script consumption. Precise mode also checks keyboard panning/zoom,
SVG and text-origin focus/scroll return, Source deep-link reload and delayed-read
cancellation. Optional `faults` uses explicitly controlled HTTP failure responses to
check cached-meaning removal; these UI controls are not actual expiry/deletion
observations. Actual Source deletion/withholding/current-only behavior remains in
Operations/Viewer production tests. Preserve every failure and new output path.

Current v8 focused shape controls extend `citation_reading` through actual record,
public answers, live HTTP and offline SVG/text for components, flows and owned states.
A newly sealed wrong edge class still fails admission; missing owners and changed
conditions fail. Original Music Deck state/command implementations independently own
expected delivery versus completion behavior. Fixture labels are structural controls,
not semantic evidence for that repository. No gate/Final/V11/provider is authorized here.

Responsive focused browser support uses real recorded English/Korean publications at
wide/narrow widths, live/offline/no-JS. The diagram driver verifies exact original bytes,
SVG/text activation, native pan, zoom/reset, expansion Escape, activation-specific
history, deep-link reload, delayed response cancellation and explicit stale/foreign
fragments. Controlled lifecycle HTTP failures remain separate from real Source lifecycle
tests. Every failed attempt has a new output identity; per-case failure URL/focus/selection
and screenshot support diagnosis. State assertions check actual preconditions after reload
rather than assuming that expansion persisted. Long 96-scalar Korean state-label layout
and invalid typed nodes have separate maintained Rust controls. These are technical and
dependent visual observations, not screen-reader, isolated-reader or human acceptance.

Korean actual-output checks require a nonempty Korean-capable font inventory before
Chromium launch and retain exact font file hashes. A private fontconfig may use
already installed local fonts without network or Product asset changes. Missing glyphs
in earlier screenshots remain a failed visual prerequisite; later DOM success cannot
repair those original pixels. The existing Korean font prerequisite self-test now
challenges the actual diagram driver with an empty font inventory.

Source-complete authoring must fit the unchanged compact realization limit. Shared
qualified captions can keep overview/detail sequences separate without duplicating
scope grounding. Scope-only reading limits assert no implementation facts and use
the existing permitted canonical basis; retain all technical evidence. The focused
`shared_diagram_caption` control checks one visible caption, separate repeated elements
and exact native targets. Fresh publications and real consumers recheck the candidate.

Renderer routing controls apply an independent segment/rectangle intersection invariant
to the actual queued/delivered/terminal topology, including a crossing counterexample;
keys must not overlap. Long Korean controls preserve native type size and reserve label
height. Full SVG inspection is diagnostic, distinct from unchanged live/offline viewport
journeys; retain both and inspect actual original-code topology rather than rendered
arrows as the expected answer. Optional/parallel text and graphical order must agree.

Cached-figure withholding exercises all nine typed citation failures, including missing,
unavailable, corrupt and unsupported content, with exact return IDs retained. Untyped
network errors do not establish that Source authority changed. These controlled HTTP
responses supplement actual retained-Source deletion, expiry, corruption, unsupported
format and repository-comparison checks; they do not substitute for them.

The existing multilingual citation browser journey also exercises repeated ordinary
paragraph Source buttons after code selection/contrast changes, Escape, reload and
history. It must preserve the exact trigger before reload and the exact claim after
reload; diagram-only return success cannot replace this control.

The nonmodal citation journey switches directly between distinct Source points and
challenges an unavailable activation token. Actual diagram journeys concatenate every
contiguous 4,096-byte live citation page against original UTF-8 before asserting complete
critical evidence. A first-page comparison cannot reject a correctly paginated range or
establish complete Source coverage; no publication or excerpt limit is raised.

Actual scripted figure checks require a readable starting node inside the initial local
viewport at each tested width, before expansion or element focus can pan it. This
complements page-overflow, native-size, exact-return and no-script relationship controls;
an otherwise empty routing margin is not meaningful initial visual framing.
The driver asserts that live pages contain scripting and static exports do not.
Enabling JavaScript in the browser does not turn a script-free artifact into a
scripted consumer; initial-framing assertions apply to the live path only.

The 2026-10-30 entry contract permits directed spatial movement. The initial-node
check remains a readable-start control, not a requirement to fit every relation.
`overview_entry.cjs` records required horizontal/vertical travel and checks purpose,
a readable start and labelled keyboard-accessible navigation. Its consumer retains
hidden-map, miniature, assisted-entry, missing-guard, reversed/merged route,
incomplete-label and invisible-focus negatives, and independently challenges absent
purpose/start/navigation. A readable navigable timeline is now a positive control.

### Critical visual evidence consumers

Whole-publication reading declares `publications` independently of browser `cases`
and sets `complete_publications: true`. The public publication defines its figure
inventory. `publication_coverage_controls.cjs CONFIG` removes each actual figure's
tasks while preserving that declared corpus and requires the real browser driver
to refuse before launch. This includes removing the only figure of an entire Work.
Partial diagnostics remain explicitly `selected_cases`; they cannot establish
the corpus result. Case counts do not replace O1–O6 or original Source expectations.

Entry observation starts before navigation and is idempotent across setup calls.
Article entry and the vertically reached figure are captured before geometry,
detail and exact Source journeys. The assisted-entry negative reinstalls observation
after opening the hidden map: the previous assistance must remain recorded. Actual
export negatives also remove the non-color cue from text-only focused conditions/
state ownership. These controls separate initial orientation from subsequent
keyboard/detail correctness; no isolated or human comprehension is inferred.

Focused Viewer `citation_reading` covers eleven complete permission windows exceeding
the historical aggregate, exact script-free export bytes, same-named sequence
participants with distinct public text identities, and supporting-window competition.
Complete MCP measurements compare `diagrams` with the original recording in addition
to expanded units, citations and provenance. Preserve failed admission/authoring
attempts and measure Source, plan, realization, retained metadata, render, export
and transport separately. The 49,152-byte read-only inclusion policy is justified
by the initial 44,536-byte corpus and the complete 46,260-byte, 17-window scope; it changes no authoritative gate.
Technical byte equality is neither entailment, independent assessment nor human
comprehension. Focused scoped validation is separate from Final/V11 qualification.

The real-publication diagram browser's typed-failure controls also challenge
publication-wide cached content: other Source windows, shared payloads, closed
evidence previews and ordinary prose must disappear with the figure. The actual
managed publication ID scopes invalidation; independently admitted Work short
publications remain byte-identical. Preserve the negative case with remaining
other-Source code, and distinguish controlled HTTP failures from actual retained
Source lifecycle tests. Opaque return positions and keyboard exit remain usable.

The grounded-reader shared-claim control inspects complete nested Source points
and follows each exact native shared-code target. It preserves separate claim
hashes and full citation metadata, checks the alias's Source/range identity and
claim-specific return, and compares the complete original payload once per range.
An early inner `</section>` or a duplicate-code assumption is not a faithful
consumer oracle. Actual browser alias traversal remains a separate control.

Export DOM counterexamples activate the exact critical Source through its actual
keyboard link before following a shared payload, then return to the article for
the independent last-link control. Truncated/missing payload and foreign-identity
checks still reject the same original claim/range. File-only offline browser
contexts prevent network access; a hidden pane timeout is not a negative-case pass.

Architecture ownership checks compare the active explanation-format statement in
both owners with the sole writer. Their drift counterexample changes that writer's
current version in an isolated fixture, rather than changing a historical v6
paragraph that cannot challenge the current v8 agreement. This introduces no
explanation-format change or compatibility path.

The existing Host `initializes_and_discovers_only_high_level_product_capabilities`
test recursively checks every published tool-schema property through objects,
arrays and union variants. Diagram authoring must satisfy this same closed,
described discovery contract, including nested meaning, labels and message groups;
successful complete-publication reads alone do not verify producer discovery.
Its fixed citation-shape oracle also requires the managed `publication_id`, matching
the exact-publication owner and handler rather than the older realization-only selector.

Renderer-focused `volicord-viewer --lib` controls reject excess messages and markup
namespaces before invoking any layout target callback. The negative pre-fix attempt
is preserved separately. `citation_reading` additionally admits hostile UTF-8/XML/
URL labels through real compose/record/export, rejects malformed replacements and
preserves the prior publication. Optional `VOLICORD_RENDERER_SAFETY_CAPTURE` writes
a new script-free export for actual browser network/markup controls. Those browser
checks, not escaping assertions alone, establish observed resource requests. No
claim of OS-level renderer isolation, assistive observation or human approval follows.

Exact-publication controls preserve a negative identical-wording citation read,
then exercise supported MCP/HTTP publication IDs after recording, replacement,
foreign IDs and Source deletion. Citation identity and full dependency validation
remain independent. The original recording response and public receipt pin expected
managed IDs; old measurement inputs need that original receipt rather than a helper
or equal wording as their identity oracle. Generated-document metadata 11 retains
published provenance; previous document metadata is unsupported, not converted.

### Measured comparison and payload sharing

Request-owned repository comparison reuse retains full cited/uncited checks on
all subsequent requests. Focused Host complete-publication and Operations
`repository_explanation`/`read_freshness` controls challenge same-size edits,
foreign/replaced publications, source-copy lifecycle and unavailable comparison.
Viewer `citation_reading` checks one complete physical payload with distinct native
claim returns. Actual browser controls follow shared aliases by keyboard and verify
Source identity, complete original bytes and the exact native return. Missing or
truncated shared payloads cannot pass a critical task. These controls preserve
complete inclusion and never equate sharing with semantic approval.

Comparable MCP measurements keep original recording/public receipts and executable
identities, five cold/warm repetitions and five pairs of contending readers on the
same immutable repository/runtime inputs. Run no builds/tests concurrently with
controlled comparisons. Preserve source/preparation/realization/retained metadata,
render, export, first-display and selected-evidence/return costs separately. Report
all repetitions and median/min/max, without p95 or a new latency SLA. Differences
from added publication identity metadata are fidelity costs, not compression claims.

Actual human CLI `explanation_cli::human_cli_reads_parallel_diagrams_and_exact_grounding`
uses a source-authored guarded `asyncio.gather` control with two same-named workers.
It invokes the executable without `--json`, checks distinct endpoints, unordered
parallelism, condition, claim/range and publication identity, and verifies complete
original code. A hostile OSC/ANSI comment is visibly escaped in the terminal while
JSON preserves exact bytes. Source-copy deletion removes the diagram/code. The
pre-fix negative is retained; passing QuestionAnswers.text alone was insufficient.

### Visible diagram relationship and glyph geometry controls

Execution-scene publication capacity uses the current 48 KiB response ceiling with
the unchanged 144 KiB retained envelope and exact metadata reserve. Focused controls
must admit a Source-bound response above the former 40 KiB ceiling, reject one byte
over the prepared capacity without replacing prior content, and preserve metadata-heavy
plans' smaller capacity. The collector uses the same policy. Real publication attempts
retain distinct claim bindings and compare at least 20% whole-text and 50% critical
explanation growth before declaring capacity sufficient; measured fit alone proves
neither entailment nor human readability. No official gate/resource threshold changes.

The focused real-publication `grounded_diagrams_browser.cjs` accepts
`visual_geometry`, `capture_canvas` and an explicit fixed `ui_locale` independent of
publication `language`. Its `diagram_geometry.cjs` companion derives expected label
bytes and endpoints from the independently selected original public record, then
checks actual browser text after `document.fonts.ready`, exact element anchors,
arrow endpoint direction, glyph bounds, text/text intersections and path samples at
subpixel spacing against text. It records every relationship task's endpoint/label
span, required viewport travel, complete canvas, font and renderer identities.
`geometry_report_only` preserves baseline defects without claiming readability.
Full-canvas diagnostic images supplement unchanged desktop/narrow live viewport
screenshots; neither replaces code, lifecycle, focus/history or publication controls.

Actual native export navigation also runs through
`native_diagram_location_browser.cjs`: configured public figures, widths and
available fit/read/full modes retain exact native target identity and selected
scale while the painted target clears sticky navigation. Small responsive graphs
need the same visible first-item route even when node/edge counts are low. A
disposable export without native zoom compensation must fail independently.
These are supporting geometry observations, separate from semantic judgment,
complete critical Source reads and actual Human accessibility experience. An
explicit shared-bound Source omission remains an unmet complete-byte scope,
including when its unavailable-state presentation and live paging are correct.

Portable generated documents also use `portable_document_linear_browser.cjs`
against actual exports and independently retained admitted diagram records.
Script-free HTML must preserve the complete linear roles, direction, guards,
state ownership and parallel meaning as separate readable rows at narrow and
desktop widths. Removing only row-preserving CSS from a disposable export must
be rejected. Public-API tests separately cover Markdown hard breaks and caption
ordering. These format controls neither require a graphical SVG in the document
nor replace independent usefulness or Human understanding assessment.

`diagram_geometry_browser.cjs` separately consumes renderer stress fixtures emitted
by `volicord-viewer --lib` with `VOLICORD_LAYOUT_REVIEW_ROOT` set to a fresh ignored
directory. These are authored layout controls, not admitted repository facts: 96-scalar
Korean/English labels and guards, first/last self calls and returns, parallel/sequential
groups and repeated participant names in both UI locales. Existing cycle, state-path,
hostile-label, markup/namespace and allocation-bound controls remain required.
The publication test also renders English content in both UI locales through live and
snapshot consumers and compares unchanged prose, semantic seals and provenance.

Run only through `validate focused`, preserving all failed attempts and numeric exits.
Separate render/export/interaction measurements from repository analysis and complete
MCP read costs. These geometric checks and dependent visual inspection establish no
unseen-content generalization, assistive observation, human acceptance or qualification
pass. No aggregate, gate, Final, official V11 or provider run is authorized here.

### Selected connection and exact response controls

Causal/state reading additionally uses the Reader's frozen temporal questions.
Preserve ordinary entry before inspection, then assess investigation prose,
visible participant/guard associations and Source navigation separately. Renderer
fixtures include an explicitly synthetic two-export task with repeated worker
names; it is neither a historical Work nor a general unseen-quality claim.
`diagram_geometry.cjs` checks every sequence endpoint association as well as the
original message/guard wording, actual glyph bounds and directed lifelines.

Capacity controls use the measured 160 KiB retained envelope and 52 KiB response,
with preparation, input, Source, SVG, MCP and HTTP ceilings unchanged. The actual
metadata-heavy Volicord article must pass normal record/read/export with all
permission/lifecycle code; boundary-byte tests alone are insufficient. Preserve
the original 33,582-byte capacity and 50,185-byte Korean response refusals. Test
at least 20% complete-prose and 50% critical-claim expansion, grounded in the same
originals. The near-read synthetic fixture's actor padding is calibrated below
the unchanged 128 KiB preparation limit; it still exercises a 39,450-byte response
over metadata that exceeded the previous read bound. Updating diagnostic adapters
to the Product's measured bound grants no qualification or relaxed quality gate.
No aggregate, authoritative gate, official V11 or provider qualification is part
of these checks. Report local process/permission failures independently.

`citation_reading.rs::selected_connections_keep_endpoints_guards_and_sequence_context_in_live_and_offline_reads`
checks actual publication consumers for directed endpoints, conditions and original
parallel/sequential context without changing diagram/provenance meaning.
`citation_reading_browser.cjs` independently corrupts every citation binding field,
an internally consistent shifted range, remaining bytes and continuation. Each
response must leave no fetched code. Existing positive complete-page, delayed-read,
foreign-selection, offline and lifecycle controls remain required. These scoped
controls establish no human comprehension or authoritative qualification result.
The actual-publication browser records ordinary entry before expansion, panning,
selection or code inspection. It must reject the previous correct-card/closed-map
counterexample as O1 failure. Subsequent selected-connection, ordering qualification,
geometry and exact evidence-return checks remain required in live and script-free
exports. A visible miniature or clipped canvas also fails orientation; minimum
fonts and hidden DOM completeness alone cannot establish the O1–O6 outcomes in the
acceptance/Reader owners. Preserve initial screenshots, exact inputs and first
responses; implementer assessment remains dependent.

The focused connected-overview comparison and O1–O6 disposition are retained in
the [investigated publication report](../../validation/end-to-end/multi-repository/investigated-publication-report.md#connected-overviews-2026-10-26).
The baseline hidden map and two subsequently unreadable connected candidates remain
failures, regardless of their geometric or exact-code results. The final isolated
agent readings support the frozen selected questions using visible endpoint
annotations; scrolling/route-tracing costs and absent human/native-zoom/assistive
observations remain explicit. This focused delivery is not gate qualification.

Sequence geometry also compares the original group's sequential/parallel meaning
with its localized visible header and compares displayed message positions with
the admitted sequential and cross-group ordering. Bounds and path points include
actual SVG transforms. The stress consumer must reject changed `par`/`strict`
headers and a transformed message reordered within a sequential group. Parallel
members have no relative-order requirement. Fixture message IDs are distinct
across groups, so one group's anchor cannot stand in for another. These checks
supplement Source semantics; they do not infer grouping or execution from layout.

### Annotation comparison controls

Freeze the Reader relationship tasks before choosing a candidate. Compare an
unchanged admitted corpus through the old and new renderer, then compare editorial
changes separately against permitted originals. Preserve initial desktop/narrow
screens before selection, including the original Work opening. Report dependent,
isolated and human reading separately; no geometry or type-count threshold proves
comprehension.

| Changed boundary | Direct consumers and controls |
| --- | --- |
| Shared graph type keys | Actual live/snapshot `citation_reading` mixed-UI/content locale test; `diagram_geometry.cjs` checks admitted types, visible common key or individual types, and repeated-name IDs. The stress browser hides a common key and must reject missing types. |
| Source-column proximity | Same-meaning actual Volicord/Music Deck corpus, complete endpoints/predicates/guards, arrow/glyph/route checks, cyclic/reverse/parallel controls and exact selected claim/Source/return journeys. Full-width narrow layouts keep endpoint cues. |
| Unchanged retained meaning | Public CLI and complete paginated MCP reads compare original publications, diagrams and exact critical Source bytes. Existing admission/lifecycle/hostile-input/history/late-response controls remain applicable. |
| Editorial repair | Explicit prepare/read permitted Sources/compose/record/readback over identified originals; distinguish changed units from reused prose and retain independent Work name/summary/article identities. Add authoring rules only for a demonstrated production gap. |

Use only `validate focused` here. Preserve numeric exits, build/renderer/font/UI
and content language/publication/Source identities and rejected alternatives under
ignored paths. Check actual fixture registry consumers when fixtures change; generated
renderer stress output is not a new registered repository fixture. Measure changed
render/export costs in isolated paired diagnostics; contended browser timings do not
establish a speedup. This support authorizes no aggregate, gate, Final or official V11.

### Local causal context controls

Freeze Reader context-recovery questions before changing presentation. Preserve
ordinary wheel-scroll observations of real publications at upper, middle/lower and
reverse positions, after fonts load and before evidence assistance. Compare equal
admitted meaning and original Source-derived obligations; include actual Work
opening, historical verification and Paused/unobserved boundaries. Reduced height
is not an answer. Missing human/assistive/native-zoom or isolated first reading
remains unobserved; dependent rechecks do not become independent assessments.

`diagram_geometry.cjs` checks each message's local strict/par/opt meaning against
its admitted group, and local ownership on state nodes and transitions. Stress
controls replace an unguarded strict reminder with a previous guarded parallel
scope and replace an owner with another figure's identity; both must fail. Long
mixed-locale/repeated-name labels retain native type, complete endpoints and guard
spacing. These generated renderer fixtures are synthetic, not real Work records.
Actual corpus checks retain all figures, live/no-JS/offline, exact claim/Source and
visible-element/focus return, native fragments/history, expansion and replacement/
Source-loss/late-response controls. Run changed fixture and locale consumers
directly. Keep isolated paired render/export costs separate from normal public
CLI/complete MCP/code read costs; no limit or qualification expansion is authorized.

Native fragment checks must inspect actual visible wording, not only the URL.
The actual-publication driver also accepts `native_navigation: true`. After
preserving ordinary entry it Ctrl-clicks selected-detail return and outline links,
requires the exact native destination in a new browser-context tab and compares
the original tab's URL, focus, open disclosures, selection and scroll positions.
Run the same control against the preserved pre-fix executable: intercepting the
return or closing/scrolling the original outline must fail. Ordinary activation,
exact code/return and no-script journeys remain separate required controls.
Include narrow backward/cyclic routes whose path bounds exceed the reading
viewport. Annotation origins and pointer-route aliases must reach the same claim,
Source and publication-bound return; geometry resolves the admitted edge's route
independently of its now-local annotation bounds. Native deep entries are recorded
after ordinary forward/reverse reading, separately from initial orientation.

### Focused retained-reading controls — accepted 2026-10-27

Use `validate focused` for these responsibility-scoped controls; they do not invoke
the repository aggregate, authoritative gate, official V11 or provider qualification.
The accepted retained-reading change replaces old blanket expiry/change expectations
while preserving admission, privacy, integrity, correction and foreign-identity negatives.

- Operations `repository_explanation`, `work_publication`, `source_observations`,
  `explanation_cli` and `cli_work_sources`: normal admission, precise body lifetime,
  cited/uncited repository change, absent comparison, Source/pair independence,
  independent publication expiry, metadata corruption, forgetting and new-authoring refusal.
- Viewer `citation_reading`, `work_explanation`, `work_publication` and Host
  `work_explanation`/`answer_consumers`: actual public read/HTTP/MCP, exact identity,
  cleanup/reopen, alternative text, cached export and deletion/permission checks.
- Viewer ignored `retained_originals` explicitly consumes a frozen local input manifest
  through `VOLICORD_ORIGINAL_PUBLICATIONS`, current CLI via `VOLICORD_TEST_CLI`, and
  a new `VOLICORD_ORIGINAL_OUTPUT` directory. Preserve original Runtime hashes;
  mutate only disposable copies. It checks the same normally admitted original
  publication through actual cleanup, separately restarted CLI and new exports;
  logs retain numeric child results and byte-identical publication envelopes.
- `retained_reading_browser.cjs` uses the maintained exclusive-output control and
  a fresh `seed_retained_browser_runtime` fixture. Actual real TTL expiry occurs
  while a page stays open; other ranges, diagrams and exact publication identity
  survive. Changed uncited dependencies/missing repositories, live comparison
  notices, ordinary CLI/MCP, new exports, restarted listener and no-JS reading
  exercise the current consumers. This is technical evidence, not an R3 redesign
  or independent semantic/human acceptance.

Compare content/retention bytes, read time, Source exclusions and export bytes
separately. The current format/budget/qualification ceilings are unchanged. Already
erased or unsupported original data is reported independently; no reconstruction,
new evidence acquisition, lifetime renewal or external transmission is authorized
by these controls. Preserve every failed attempt and use fresh output directories.

### Adopted shell and heading-navigation focused controls

Use `validate focused` for Viewer navigation/reading/HTTP/supporting-disclosure,
affected canonical identity queries and Projection Work-state paging, plus actual
local-server browser journeys. Preserve the immutable reference manifest/ZIP hash,
baseline and candidate initial views before scripted selection at 1440/1024/768/
390/320 and breakpoint boundaries. Check full-title contents below 730px available
article width, passive current cue, last short heading, explicit focus/clearance,
direct/history/native modifier anchors, many/long headings and drawer modal resize.
Keep unchanged reference screenshots and rejected attempts. New screenshots judge
fidelity against the adopted reference, not freshly generated expected images.
No aggregate/gate/official V11/provider run is part of this focused work.

### Grounded document-reader and idle-expiry focused validation

Native diagram evidence must use its visible primary return after the original
range and an alternate covering range, including a shared payload. The browser
driver may resolve a fragment's exact citation metadata to locate its body, but
must not open a secondary return index or use history to supply missing Product
navigation. Challenge the pre-fix executable with this same primary-return control;
its paragraph return must fail the independently chosen element identity.

`grounded_diagrams_browser.cjs` accepts `document_reader: true` for the adopted
normal reader journey through its existing actual local listener and declared
publication corpus. Each case provides a normal public reading, Runtime, Project,
repository, language, export and optional exact Work. Capture ordinary article and
each figure before selection. Check the whole corpus at the requested widths in
live/offline/no-JS modes, and bind selected labels/ranges to original file bytes,
complete paged code, actual glyph/path geometry and visible element/focus return.
Raw screens, original publications and failed attempts remain ignored and immutable.

Relation/type text uses the adopted quiet hierarchy; geometry independently checks
actual glyphs against native assigned sizes (nodes 16px, relation 13px, quiet type
12px) and all routed endpoints/guards. The reference is a separate unchanged visual
oracle. Responsive Product layout is ordinary rendering, not test assistance;
observation must still reject prior element/disclosure/expansion interaction.

`retained_reading_browser.cjs` additionally checks an idle open page after its actual
60-second Source TTL, before another request. Expired bytes must already be absent
from hidden code nodes while explanation identity/meaning and other ranges survive.
Continue through uncited repository change, unavailable comparison, CLI/MCP, new
exports and a restarted listener. `retained_originals` also accepts explicitly
`lifetime_class: independent` frozen normal publications alongside the original
source-computed-deadline witnesses; actual cleanup and separate CLI reopening must
preserve identical retained envelopes and exclude all cleaned Source bodies.
No aggregate/gate/official V11, external provider run or human acceptance is implied.

### Accumulated Work query and navigation controls

Use focused checks only, preserving numeric exits and every failed attempt.
Viewer `catalogue` records labelled synthetic controls through normal canonical
and prepare/compose/record interfaces before Operations and actual HTTP reads.
Independent expected identity sets exercise whole-dataset literal search, exact
content language, state counts, ordering/ties, zero/one/many, page refresh,
publication removal, canonical forgetting and foreign Projects. Counters separate
card validation/storage metadata from article preparation and Source body reads.
The ignored `seed_catalogue_browser` accepts a new exclusive output location via
`VOLICORD_CATALOGUE_FIXTURE`; it never populates an ordinary user's Runtime.

Browser controls compare the unchanged adopted reference at five widths and
breakpoint transitions, native GET/no-JS forms, drawer, paging and actual detail/
evidence/return. Keep synthetic scale inputs separate from genuine historical
record reads and retain originals. Query measurements declare record/publication
counts and scan limitations; no 48-entry or universal latency guarantee is implied.
Scoped results are implementation self-review/technical evidence, not independent
semantic evaluation, human/assistive acceptance or aggregate/gate/V11 qualification.

`work_catalogue_browser.cjs` optionally runs `work_context_journey.cjs` against
actual listeners, preserving current executable identity and fresh outputs. It
checks modified links, exact list-row visible position/focus, detail/reload, native
back/forward, explicit return, direct entry, and late detail/Project replacement.
Genuine cases require their actual critical evidence range and compare complete
bytes with the declared original source. Record detail/comparison and exact Source
read times separately from catalogue requests. The actual historical Work's two
reports of three VM cases remain historical reports, with Paused state and no
new user acceptance.

`VOLICORD_CATALOGUE_WORKS` selects 1–512 synthetic authored controls for the ignored
seed (default 33), plus its one unassociated Goal. The declared large workload
uses 130 Goals, 258 admitted name/summary publications and 129 Checkpoints.
`delete_selection` requires an explicit current CLI; it forgets only a selected
Checkpoint and Goal in the driver's disposable synthetic Runtime copy, then
checks 404 detail and preserved filters with explicit page refresh. This control
never mutates genuine input Runtimes. No synthetic history or measurement is
presented as actual Project execution or a universal capacity guarantee.

The browser seed's identity-bound canonical projection control now uses the
existing deliberate high-identity construction before dependent records. A
randomized attempt exhausted 4,096 distractor Goals without reaching its asserted
64 preceding identities; its failed numeric result is preserved. This fixture
repair changes neither catalogue ordering nor canonical identity authority.

The maintained contract registry maps `project-work-catalogue` to ordinary
recording/Operations and HTTP controls, and `work-list-origin-and-recorded-history`
to exact native return/timeline checks. Live reader controls allow only the new
GET search form; retired management forms and all snapshot forms stay absent.
History consumers check the adopted live rows and the existing bounded export
cards without weakening independent state, report or audit assertions.

### Reader terminology and document hierarchy controls

Extend the existing shell/reference check with independently declared primary
names, exact supporting identifiers, specific directed relationships and authored
section names. Inspect actual normal publications and unchanged reference HTML
at equivalent viewport/font/locale before selection, then selected-code and exact
returned states. Preserve legitimate record/count/content differences explicitly.
Reject primary/type substitution, missing or promoted supporting names, generic
relations, wrong endpoints and heading-role substitution. Geometry still checks
complete guards, state ownership and sequence order; currentness/privacy and all
original Source bindings remain separate controls. Use ordinary fresh authorship
for changed wording, and the existing format for pure typography. No fixed SVG,
fixture record in user Runtime, authoritative gate or human verdict follows.

### Native page-context controls

Preserve the actual failing export, then challenge it with the same native
location driver used on the candidate. Keep live-no-JS results separate: request
ownership and fragment ownership need not share a failure. Use actual local
listeners, unchanged export bytes served over HTTP and direct files, with scripting
disabled before context creation. Check entry, nested headings/figures/citations,
shared complete code, owning-document return, reload/history and unknown targets;
Overview must remain visible and unknown fragments cannot invent a document.
Exercise five widths and applicable breakpoints. The static Rust integration
control and contract registry guard packaging/markers and request separation;
the browser checks their actual native behavior. Update the snapshot-navigation
consumer only for the explicit current-page annotation, preserving the exact three
destination names, inactive-control/retired-route barriers and negative controls.
No official V11/aggregate, scripted correction or human/assistive verdict follows.

The protected snapshot consumer must also inspect full actual admitted-figure
exports. A small no-figure positive cannot reveal hidden live toolbars. Keep its
active-control guard strict: reject hidden diagram buttons while retaining only
the two explicit inert shell-close exceptions. Exercise live controls and static
absence through normal diagram publication, including all authored article layers,
then recheck real exports, unique links, complete code and native return. Omission
of inert live-only markup changes neither packaging nor admitted meaning.

The maintained retained-reading browser preserves ordinary CLI reads and genuine
script-free exports before and after one newly admitted publication's real TTL.
Its seed command also supports `VOLICORD_RETAINED_CLEANUP_FIXTURE`: only that
disposable fixture is cleaned by the normal PrivacyStore system-clock API, with
an exclusive receipt and erased-body checks. No deadline is injected or renewed.
The browser compares full provenance, prose and diagrams, then records matching
publication/realization/meaning hashes, original Source deadlines, actual output
hashes and executable identities after cleanup and a fresh listener. Payload,
availability, comparison and HTML hashes may change; missing historical before
bytes cannot be recreated by this new pair. Keep the separately authored current
implementation note and wider repository/Work corpus distinct in delivery.

Whole-document browser consumers also reject repeated full claims/paths in
paragraph citation actions and missing accessible purpose/range, across every
declared language/publication. The existing hierarchy controls deliberately
restore the repeated-claim defect and remove the accessible purpose independently;
both must fail before the ordinary page is reloaded. Fixed English UI wording
and authored English/Korean relationship wording remain independent expectations.

Full real exports must pass both `viewer_project_understanding_evidence` and
`viewer_browser.snapshot_boundary`, not only the former's inert-control exception.
Snapshots omit the two live-only shell close/backdrop buttons as well as figure
toolbars; native disclosure and exact destination links remain. Live shell controls
are still present and exercised. A small synthetic positive cannot stand in for
these complete repository/Work exports, locale and retained-reading consumers.

### Display-role format replacement and campaign republication

Use scoped focused checks only for this replacement; do not run Final, the
repository-wide aggregate, authoritative gate or official V11 in this task.
Preserve the immutable R3 and source-first questions captured before selection.
The known existing corpus has seven public cases/eleven managed publications;
republish articles and independent short scopes from their own permitted originals,
with actual prepare/compose/record receipts and new IDs. Keep old unsupported
records and all failed attempts untouched. Record current Source availability;
expired evidence cannot silently become new-admission authority.

Direct checks cover role wording absent from prose, every identifier/claim binding,
unknown/hidden fields, separators, duplicate names, altered seals, missing coverage,
wrong Project/language/publication and non-current rejection. Consumer controls must
use admitted `label.text`, not treat its supporting claim as display wording.
Exercise actual complete CLI/MCP, installed live and freshly generated script-free
output, full permitted evidence and return, plus expiry/change and denial controls.
Capture 1440/1024/768/390/320 before assistance; retain actual fonts, panel widths,
long bilingual wording, self-calls, guards, concurrency and varied topology.

Compare old constrained routing and a materially different local policy on the
same admitted meaning before selection. Keep source-derived meaning and legitimately
reauthored prose separate from geometry-only comparisons. Measure complete role
admission/retained bytes and layout/render/export/public-read costs without changing
budgets. Dependent technical/visual review is separate from independent first reading,
assistive observations and actual human acceptance. Deliver the exact final committed
candidate's review index/archive; historical qualification is not a new pass.

#### Scoped role/layout evidence — 2026-10-29

The complete v9 replacement was exercised on the bounded seven-case campaign,
including four independently admitted Work name/summary publications: eleven
new managed publications in total. Original records and failed attempts remain
preserved. Natural prose and explicit roles were submitted through normal
prepare/compose/record; neither historical VM cases nor Work transitions were
executed again. The current Reader note uses fresh observations of exactly three
Viewer files and is not the broader repository example.

Installed CLI/full MCP/fresh export readbacks preserve exact recorded prose,
diagrams, provenance and permitted code. The actual corpus produced 224 successful
element/Source/return journeys, with both proving cases at 1440/1024/768/390/320
and all cases in live, offline, live-no-JS and script-free modes. Separate controls
exercise expansion, focus, history/reload, modality breakpoint transitions, late
responses and foreign fragments. Eleven shell/reference widths retain independent
name/identifier/relation/section expectations and their negative controls. The
unchanged R3 initial/code/return captures are a dependent design comparison;
fictional prototype data is never an admitted Product record.

Renderer controls include 44 actual-font fixture/width observations, long English
and Korean names, distinct identifiers, cycles, branches, owned states, many nodes,
self-calls and temporal/parallel scopes. Hidden/promoted role text, wrong types,
endpoints/order/owners and crossed glyphs (including quiet leaders) are rejected.
All thirty citation integration controls pass. A separate normally admitted
polyglot fixture crosses its real TTL: idle code clears, permitted meaning/maps
remain, changed/absent repositories remain distinct, restart/new export retain
the denial, and explicit Source deletion invalidates dependent meaning. That
controlled lifecycle observation does not renew the historical campaign's TTL.

Same-v9-input diagnostic comparison uses the frozen former renderer and the new
renderer, with the same unoptimized profile and five serial alternating export
samples per example. Volicord export median changes from 2465.37 to 2569.30ms;
Music Deck Work from 1215.29 to 1219.60ms. HTML grows 1,868 and 3,941 bytes
respectively. The selected graph therefore has a measured cost, not a speedup.
New pure rendering medians, including all three responsive variants with admitted
Korean wording and English fixed UI, are 41.77ms
(concept), 241.26ms (responsibilities), 15.03ms (publication flow) and 1.06ms
(closure sequence); SVG sizes are 36,270/45,717/22,962/42,258 bytes. These local
samples do not isolate OS caches or establish tail latency or a release SLA.
Admission receipts preserve each actual binary/profile and duration separately;
mixed-profile authorship timings are not a comparative benchmark.

Existing limits remain unchanged. The largest response is 53,147/53,248 bytes;
the largest retained publication is 162,665/163,840 bytes. This small headroom is
a remaining authoring risk, not permission to omit claims or code. All raw
samples, rejected routing candidates and stale-export/fixture/driver failures
stay in ignored attempt directories. Scoped tests, local installation and a
candidate-bound delivery are technical evidence only: no aggregate, gate,
official V11, independent first reading, screen-reader observation or human
acceptance was supplied by this task.

### Complete presentation-role and interaction controls

The shared borrowed presentation inventory covers concept/component/flow/state/
sequence names, identifiers, relations, conditions, state owners, group guards
and message ordinals. Scoped citation integration checks admitted records through
public answers, live HTML and fresh script-free exports; wrong role/endpoints,
missing owner/guard, edited seals and original-body loss remain negative cases.
`document_evidence_journey.cjs` can enumerate `all_elements` independently from
the public semantic records, including renderer-owned guard/identifier/owner
origins. Whole-corpus membership is separate from selected representative widths.
Use the maintained focused wrapper and preserve every failed attempt. Neither
these checks nor a current installed review constitutes Final/gate/V11, independent
first reading or actual user/assistive acceptance.

`reader_ownership_self_test.cjs` directly challenges lifetime cancellation,
idempotent disposal, observer/frame release and modal-owner handoff without
indiscriminate inert reset. The actual-publication evidence interaction driver
adds persisted-page authority refresh and teardown after a real response has
already arrived. `live-unenhanced` disables ResizeObserver before Product startup
and consumes the native document/evidence/return path; ordinary no-JS exports
remain a separate consumer. Run affected catalogue/navigation/native-context,
retained-original, executable HTTP, citation, format/locale and installer checks.
Keep framework trial equivalence, technical conformance, dependent R3 comparison
and human/assistive observations separate. The selected embedded-assets path has
no new external engine/runtime to package; do not create a dependency-only build
commit in the absence of a demonstrated packaging gap.

The actual-publication interaction control also creates a narrow evidence panel
before a typed publication denial and inspects retained accessible attributes.
Removing descendants alone must not leave the old Source path in `aria-label`
or `title`. This controlled response is a frontend propagation check; actual
Source deletion/forgetting and range-local expiry retain their separate owners.

Sequence visual review additionally challenges long/duplicate participant names
in a newly admitted post-install publication. Glyph containment alone is
insufficient: participant headers retain at least 124px native reading width and
the larger temporal canvas pans, while message wrapping remains article-bound.
The direct Rust control checks both responsive widths and separate callout width;
actual-font geometry and live/native/export journeys validate its consumers.

### Integrated relationship and temporal-context regression controls

The actual installed renderer-15 baseline fails native label/guard-to-route focus
and narrow sequence group-context visibility. `diagram_focus.cjs` checks the exact
public relation ID/claim alias and native stroke emphasis after initial capture;
`diagram_geometry.cjs` checks group order/guard bounds against actual article width,
independently of enlarged participant canvas size. `document_evidence_journey.cjs`
runs both checks with ordinary live and script-free publication/Source/return reads.
These controls retain original publication semantics and do not prepare initial
selection, pan or expanded state. Frozen source/design questions and actual human
observation remain separate from technical success. The current task authorizes
the maintained exact-clean-candidate gate, superseding the earlier scoped-only
execution restriction for the format-replacement task above.

Whole-result journeys also consume the independently maintained grounded-reading
fixture: seven named cases, exact languages and seventeen concept/component/flow/
state/sequence figures, with source-derived necessary mechanisms. Missing cases,
wrong diagram kinds, label dictionaries, the known redundant alias prose and extra
message identifier bands are negative controls. The oracle never derives expected
membership or explanatory requirements from generated SVG/public answers. Exact
public answers remain the binding/Source oracle. Necessary-content checks cannot
establish entailment, natural prose quality, R3 adoption or human comprehension.

The pinned Music Deck state expectations additionally require the queued-success
edge and its material native-launch condition, independently of its Source hash.
Inspect all callers: delivered-only acknowledgement does not exclude successful
unpaired `open` launch with unchanged generation. The original unguarded edge,
edge deletion, reversed origin and each missing guard term are counterexamples.
Ordinary geometry must expose the admitted condition, and its exact launch/finish
claims remain accessible through native and enhanced reading. This bounded
semantic obligation is not a general natural-language entailment checker.
The selected-figure browser driver checks bounded citation HTTP responses with
the existing shared stream control. The enhanced Reader assembles those chunks
automatically; applying the 4,096-byte transport ceiling to its complete DOM
incorrectly rejects longer permitted original ranges. Binding, contiguous offset,
per-response size, complete range hash and visible original bytes remain checked.

Initial figure captures use ordinary vertical alignment at the beginning of a tall
figure, after the untouched article-entry capture. Playwright's former automatic
if-needed alignment could capture the middle of a long sequence as initial. Neither
path may preselect an element, expand details or pan the canvas. Preserved middle,
selected-code and returned captures remain distinct observations.

The first integrated gate at e50c25b8 passed admission/support and metadata/fmt/
Clippy, then failed the unchanged `near_read_limit` Work/Decision CLI workload:
preparation was 131,405 bytes against 131,072. Its failure/archive remain preserved;
V11/provider stages were not run. The owned repair compacts equivalent fixed
guidance only for previously refused preparations, preserving all evidence and
already-admissible historical fingerprints. `explanation_budgets` retains the
same near-read input, 39,450-byte response, actual CLI roundtrip and atomic negative
cases; both guidance policies exercise the true final one-byte boundary. Current
original publication reads must remain identical before requalification.

### Cold-build capacity and preserved evidence

The gate owns a fresh target; cleaning an ordinary development target cannot
reduce its cold-build requirement. The maintained resource estimate reserves at
least 32 GiB for full-workspace debug/test and release output plus bounded journey
evidence, then adds candidate/fixture copies and 20 percent headroom. Preserved
gate targets measured 23–24 GiB; the former 8 GiB floor based on an ordinary
release target underestimated this workload. A larger ordinary target may raise
the estimate but is never reused. `gate-self-test` rejects one byte below the
required budget for absent, empty and small ordinary targets, accepts the exact
boundary, and checks that a larger target raises the requirement without mutation.
This admission estimate does not change Product resource ceilings or qualify V11.

When storage blocks qualification, preserve original sources, runtimes, review/
gate output, executable identities and explicitly retained forensic targets.
Ordinary ignored development-build incremental caches and intermediate library/
object files can be regenerated; identify exact cache paths, record cleanup and
verify retained executables before removing them. Never automatically prune old
gate attempts to make admission pass. Fresh gate output remains isolated and
retained even after failure. Low-space linker termination is not a failed test;
retain its streams and distinguish a likely output-allocation failure from a
confirmed compiler or Product defect.

Reader expiry controls must exercise both scopes on actual HTTP and newly
exported output: `citation_reading::publication_expiry_refuses_the_article_without_promising_retained_reading`
refuses an independent publication deadline in both UI locales, while
`admitted_diagram_and_public_ranges_survive_expiry_cleanup_and_restart` preserves
the same publication and refuses only expired body bytes. Both are mapped in
the existing question-scoped consumer registry. `evidence_interactions.cjs`
also checks actual citation responses with missing, unsafe, zero, negative and
seconds-sized microsecond values; a new missing time must clear the previous
date. These controls establish scope/time behavior, not authored explanation
quality or reader acceptance.

### Connected temporal orientation and view-specific return controls

Use the Reader's frozen closure/concept question mapping before layout selection.
Ordinary entry must now reject horizontal discovery for sequences as well as
graphs; a readable first participant does not excuse the rest of a clipped scene.
Keep original article/figure captures at five widths before disclosure, selection,
pan or code. R3's scoped abstraction remains an immutable visual reference, not
permission to omit the richer publication's actors or conditions.

`sequence_views.cjs`, consumed by `document_evidence_journey.cjs`, opens the native
full timeline only after preserving connected entry. It checks its complete
admitted geometry, distinct namespace/claim/Source targets, exact full original
code, focus/pan/visible return, fresh deep evidence entry, modality resize and
first disclosure after zoom. Both live and script-free consumers must pass.
`native_location_browser.cjs` additionally follows the last message and an actual
group guard of every sequence in its declared publications through script-free
live HTTP and unchanged HTTP-served exports. It checks the owning Project/page
cue at the claim, shared code, reload and primary return, alongside the exact
original range and timeline disclosure. The same validator must reject a
disposable same-publication/same-role return redirected to the connected scene.
This couples native snapshot navigation to view identity; it is separate from
initial orientation and does not award semantic or human acceptance. Native
same-document navigation can retain an open disclosure, so checks inspect its
state and actual SVG focus before keyboard activation.
Message pointer/modifier activation includes the space between its action and
route, preserving the same native claim instead of hitting the SVG background.
The shared geometry/context controls distinguish local named message endpoints
from wide participant lifelines while independently preserving actor identity,
direction, self-calls, return kind, group order and active guards. Exact fixture
IDs avoid confusing `self` with `last-self`; suffix coincidence is not identity.

Graph glyph checks include predicates beside the actual directed segment. Joining
routed legs must not let duplicate boundary vertices erase that segment or draw
through its label. Keep complete mixed-type/direction/guard controls and the
independent crossing/hidden-wording counterexamples. Existing shared modal,
late-response, native focus/history, publication-denial and teardown controls
apply to both visual views, including closed timeline content.

Normally reauthor only demonstrated caption gaps. Preserve the submitted-set,
rejection-as-settlement, token/attempt/non-delivery and illustrative-order limits;
Expose the complete original supporting claims in the caption's evidence chooser;
compare unchanged detailed units and element identities separately from the new
caption/claim seal and publication. A missing original repository may permit
retained reading but must still fail new admission. Explicit binding of a verified
local original clone is distinct from collecting Sources or rebinding old content.
Do not omit evidence to fit a response: retain the real underlying claims and
their permitted ranges, with the existing final-byte/preparation/retained bounds.

The retained-reading unit control covers both concept and sequence publications;
the real-TTL browser seed exercises a sequence with both scene and timeline.
After expiry/restart/fresh export, permitted meaning survives and expired bodies
are absent from every representation. Explicit deletion still blocks the complete
dependent publication; new-admission and stale-export negatives stay separate.

Measure pure scene and timeline generation separately, then complete native HTML,
live assets/DOM/interaction, complete CLI/MCP reads and retained bytes on equivalent
inputs. SVG/claim/return metadata for a second view has a real HTML cost even when
code payloads remain shared. The local seven-case/eleven-publication corpus and
varied language/topology fixtures are bounded technical evidence, not an official
workload or permission to raise a ceiling. A wrapper-only FE trial cannot establish
declarative state/DOM or maintainability superiority. Preserve originals and all
failed attempts; report exact candidate/asset scope, dependent visual judgment,
unobserved independent/human/assistive acceptance and skipped qualification separately.

### Controlled spatial-reading comparison — 2026-10-30

Use the existing `viewer-design/spatial_comparison.cjs` tooling for isolated frozen
exports, with the direct comparison/mode consumers described in its README. Freeze
original identities, facts, claim/range hashes, questions and initial captures before
tuning; reserve a structurally different real transfer case. Inspect content, display
roles, geometry and camera separately. A/B/C hold meaning fixed; B/C use identical
SVG bytes. Current/edited Work variants hold diagram geometry fixed. Inspect the
proposed combination too; no combination is considered user-selected before actual
user words identify it.

Preserve first observations, failed versions, mistaken routes, repeated tracing,
missed controls, context loss and order/familiarity effects. Source-first implementer
inspection is dependent; missing fresh-reader evidence remains unobserved. A small
descriptive comparison provides no statistical or universal claim. Neutral tasks
belong in the separate index; independent expectations and original support remain
outside any isolated presentation input. Ordinary screens carry no experiment UI.

Check ordinary and manipulated states at 1440/1024/768/390/320 as applicable, plus
actual file/loopback HTTP, readable native/no-JS fallback, keyboard/non-drag/drag,
resize, exact claim/range/code and same-origin return. Record numeric exits and
complete logs through `validate focused`, with exclusive output directories.
Unsupported physical touch, browser chrome zoom and assistive observation must not
be simulated as success. Frozen exports establish no live lifecycle/security or
normal admission/producer/install success. Do not run aggregate/Final/official V11,
provider qualification, whole-corpus publication or the authoritative gate here.

Deliver immutable file/manifest hashes and runnable entry paths through the existing
Decision/evidence owners. Missing explicit selection blocks default adoption, not
delivery of the completed comparison. Raw inputs, code payloads, screens, failed
outputs and the shared input/R3 remain ignored and unchanged. Only reusable local
tooling, directly coupled consumer checks and reviewed owner summaries are maintained.

### Selected CE1 representative Product support — 2026-11-05

The current invocation's user clarification selects package-43 CE1; the Decision
owner records its exact hash, provenance and scope. R3's ZIP/extraction, all twelve
candidate files, forty-four frozen inputs, four comparison tools and delivery ZIP
were byte-verified through `spatial-selected-inputs` / `spatial-first-inputs-recheck`.
Shared inputs, prototypes, original Runtime homes and failed attempts remain intact.

An actual ordinary Source read failed `source_body_expired`. Only after the user
explicitly authorized the representative eight files/thirteen windows were new bounded
observations created in a private Runtime (28,482 bytes, new IDs, 24-hour retention).
No old deadline, Work, check or reported result changed. Independent summary and
article used normal prepare/compose/record; current article/summary publications are
separate identities. `selected-reading-d0xl1chz/authored-02/` preserves every command,
stream and numeric exit; raw inputs/publications remain ignored.

Focused support, not Final/V11 or an authoritative gate:

- `spatial-selected-expanded-browser` exit 0: fifteen actual Product conditions at
  1440/1024/768/390/320, live HTTP, live no-JS and script-free offline; independent
  list summary, original admitted words, one complete scene, source-derived geometry,
  complete exact code, resize and camera/focus return. Expanded-view return and
  deletion-denial/history/resize controls are included. Native pages are never
  rewritten or script-enabled. Initial width-fit screens are orientation captures,
  not readable-text passes; deliberate reading is checked separately.
- `spatial-viewer-readers` exit 0: 139 Viewer unit/integration tests pass; four
  explicit fixture/profile/large-catalogue tests remain ignored, not passed.
- `spatial-producer-budgets` exit 0: nine Operations budget/CLI tests, including
  final preparation bytes and complete ordinary readback.
- `spatial-preparation-byte-regression` exit 0 after preserving the two failed
  instruction-expansion attempts (131,388 and 131,088 bytes against 131,072).
  The final Work clause is 402 bytes versus the baseline 405; no evidence/limits
  were trimmed or raised. Earlier presentation-assumption failures remain recorded.
- Focused Clippy with warnings denied, format, Reader lifetime/modal and fixture
  registry checks pass. The registry initially failed because baseline `59e917b9`
  already contained fixture bytes with a stale registered hash; the committed-tree
  hash was independently checked and the registry corrected without fixture edits.

Browser/implementer inspection is source-familiar and dependent. Physical touch,
other browser engines, native assistive reading and independent first-reading/user
acceptance remain unobserved. The transfer case remains `browser-request-states`
from the original frozen plan; its first Product result must precede general fixes.

### Selected spatial reading across consumers — 2026-11-05

First implementation commit: `31f1f8fe4938401930e00815e6caa15fa32e7b9a`.
Its directly coupled core/browser rechecks both exit 0. The same held-out identity,
`browser-request-states` (historical Music Deck repository basis `74304b69`), was
retained before generalization. The first Korean retained read had expired Source
windows; an earlier default-English status diagnostic was corrected explicitly.
Initial narrow/wide geometry controls passed, but dependent inspection still found
long parallel tracing and repeated ownership. Those observations remain separate
from the subsequent general directed-world correction. No case name/coordinate
selects a production layout. The normal historical Work remains `acc07330`, and
Volicord explanation remains `e6da693a`; none is a fresh repository-wide analysis.

The user's separate authorization extends only the remaining Volicord ten files /
twenty cited windows (49,038 bytes) and Music Deck thirteen files / twenty-one windows
(47,598 bytes) in task Runtime copies. English exact ranges are contained in these
same newly authorized observations. Original bodies/IDs/deadlines remain unchanged;
there is no new execution, automatic capture or external transmission. All six
bilingual examples use ordinary current prepare/compose/record, with exact-language
status and independent Work name/summary authority. Display-only geometry itself
requires no republication or format transition. Explanation 9 / metadata 11 persist.

Preserved task evidence root: `rebuild/.local/selected-reading-d0xl1chz/`; raw data,
publications, runtimes, screens, installation prefixes, configurations and failed
attempts remain ignored. `evidence-summary-final.json` checks complete figure/width/mode
membership and successful numeric wrappers, not only an exit from a helper. Inputs,
R3 extraction, twelve candidate files, forty-four frozen inputs, four comparison
tools and delivery ZIP were verified again unchanged (`spatial-final-immutable-inputs`).

Focused technical results, all with preserved numeric exit 0:

- `spatial-transfer-journey-browser` final attempt: 69 exact state-role journeys at
  390px over real HTTP, script-disabled HTTP and file export. Complete guard,
  endpoint, owner, identifier, original range and return are checked. The first
  transfer result and partial/interrupted attempts are preserved separately.
- Twelve final publication/mode jobs (`spatial-corpus-*` plus
  `spatial-installed-native-branch-review`): six publications / sixteen diagrams,
  90 page conditions, 240 figure conditions at 1440/1024/768/390/320, and 330
  source/return rows including deep temporal journeys. All files are ordinary new
  installed exports; native contexts disable scripts and never rewrite the HTML.
  Static-only jobs start no listener and block non-file/data requests.
- `spatial-final-selected-lifetime-browser`: all fifteen representative conditions,
  expanded and panel-resized camera return, and denial/history/resize rejection.
  `spatial-actual-pointer-drag` additionally uses real blank-background mouse drag;
  keyboard, visible non-drag controls and text selection remain separate assertions.
- `spatial-generalized-interactions` final attempt: native modifier, history/reload,
  modality breakpoints, expanded return, late range isolation through the actual
  dropdown, shared aliases, foreign fragments, comparison dates, bfcache revalidation,
  late-response teardown and typed denial. The obsolete hidden native disclosure
  selector failed first; the maintained test now uses the actual selected UI.
- `spatial-world-stress-final-browser`: 56 glyph/path/meaning conditions, including
  long/mixed Korean/Latin, dense identifiers, repeated names, self-calls, strict/par
  guards, cycles, twelve components, eight participants and spacious flow branches.
  Deliberate hidden-label/type/owner/order/path-collision controls remain negative.
  Actual installed Volicord review first exposed a short branch label crossing its
  diamond tip; centered branch content and the added spacious-branch control fix it.
- `spatial-generalized-viewer-tests`: 139 pass / four explicitly ignored. The initial
  restricted attempt failed three actual socket tests with EPERM; the complete
  loopback-capable retry passed. The original-publication cleanup/restart test,
  stage-profile test and admitted-renderer review were subsequently invoked explicitly;
  the optional large-catalogue profile remains unrun. No legacy test is a gate here.
- `spatial-final-install-branch`, `spatial-install-smoke-final`: the actual installed
  CLI/MCP/Viewer, isolated toy-repository enable/disable, uninstall preserving Runtime,
  reinstall and doctor succeed. `spatial-installed-normal-publications-final` composes,
  records and exports all six later publications under Landlock with actual development
  JS/CSS/Cargo reads denied. Only the three shipped binaries are in the prefix.
  `spatial-installed-no-node-export` additionally denies the actual Node executable,
  uses an empty executable PATH, grants only system libraries and task/cited paths,
  and exports again; all thirteen representative code payloads remain byte-identical.
- `spatial-installed-cleanup-restart`: all six original admitted publications retain
  exact meaning/identity after real expiry cleanup, CLI restart and new export; expired
  code is absent. `spatial-installed-deletion` uses supported Source deletion in a
  disposable Runtime: installed CLI/MCP/new export exclude the dependent article,
  diagrams and code while returning a truthful unavailable diagnostic. An initial
  test incorrectly expected no diagnostic paragraph; it was corrected without
  changing Product failure behavior. Open-page typed denial is separately covered.
- `spatial-installed-static-boundary`: all six actual exports have closed unique
  fragments, no active/script content, live links, external assets or request tokens.
  Final Clippy with warnings denied, format, fixture manifest and Reader owner/modal
  checks pass. Workspace metadata confirms nine packages under `rebuild/` and no
  legacy Volicord dependencies. Earlier byte/role/locale/transport tests remain the
  directly coupled support from the first implementation; no bound was relaxed.

A bounded private cost plan precedes measurements; task builds/tests/browser work
finished before sampling. These are separate axes, without a before/after speedup:

| Axis | Actual bounded observations |
| --- | --- |
| Retained / new static output | Six exact retained bodies: 38,278–162,938 UTF-8 bytes; full exported HTML: 644,213–1,582,053 bytes. Source payload, retained interpretation, metadata and full HTML are not interchangeable sizes. |
| Complete installed MCP | One new process per publication, uncontrolled OS caches; all pages and every distinct cited window reassemble exactly. 19–44 calls, 167,031–502,752 total transport bytes, 0.421–4.636 seconds, 20,556–51,388 KiB sampled process high-water RSS. Each response stays within the unchanged 65,536-byte envelope and every server exits 0. |
| Projection / HTML | 36 optimized in-process samples, three per live/snapshot mode per case: projection 47.867–310.839 ms; HTML render 4.696–46.669 ms. Not OS-cache-cold, transport or file-publication time. |
| Pure local SVG | One sample per sixteen admitted figures: 0.045–13.588 ms; 7,588–29,527 bytes, English fixed UI with actual authored languages. No authority reads or browser cost. |
| Installed browser | 24 separate one-shot navigations over six publications, 1440/390, live HTTP / script-disabled file. Native navigation load-event end: live 138.1–586.4 ms, file 67.9–190.8 ms. DOM: live 5,175–11,405; file 5,182–11,274. Bundled live script: 64,595 bytes; file: zero. Native PaintTiming and renderer counters are retained separately. |

Process exits 143 and missing wrapper records on earlier long attempts are retained
as incomplete attempts, never successful matrix membership. Later per-publication
jobs exit explicitly after awaited listener/browser cleanup and provide complete
numeric results. No old artifacts were overwritten or relabelled as passes.

All reading judgments here are source-familiar/dependent. Independent neutral reading,
actual user acceptance, assistive technology, other browser engines, physical touch
and native browser-chrome zoom remain unobserved. Component timings do not explain
or cure the previously recorded V11 duration breach (906,840.081 ms / 900,000 ms).
Per the current request, no repository-wide aggregate, Final, official V11,
authoritative gate, provider qualification or external Source transmission ran.

The final precision check exposed additional transient return defects before the
second commit: a narrow expanded graph restored its outer scroll before expanding
its world, and a pending desktop ResizeObserver centered over an otherwise exact
pan restoration. Navigation now restores scene dimensions before the outer container;
figures remember the handled viewport dimensions so an obsolete callback cannot
recenter the return. The strict five-width control preserves page/figure/viewport
position, visible wording coordinates, focus and fresh deep links. A routed-stroke
activation also retains the actual clicked anchor rather than substituting its
primary label. The actual 320px pointer-route/Source/return control passes. Original
failures remain in `precise-world-browser-*` / `precise-world-route-*`; tests retain
their strict positional/wording assertions, not a relaxed substitute.

The final installed prefix is `selected-reading-d0xl1chz/install-final-04/`.
All six later normal publications in `installed-publications-04/` were again prepared,
composed, recorded and exported with four actual Landlock denials: the existing Node
executable plus development JS/CSS/Cargo. The final HTTP and server-free file matrices
are repeated against these publications, alongside the expanded/stroke regression.
Earlier installed prefixes, publications, byte profiles and matrices remain intact.
No semantic format, Source deadline or generation/qualification bound changed in
these transient interaction repairs.


Final installation/publication/matrix/measurement receipts are the `spatial-final-*`
focused attempts for `install-final-04` / `installed-publications-04`. The full 90
page / 240 figure / 330 Source-and-deep-return matrix passes on that final asset set;
all 69 held-out role and 56 controlled geometry observations remain separately
classified. The five-width expanded/route regression and the five-width actual
pointer/panel/denial check also pass on the final installation. The final 24 browser,
36 stage, sixteen pure-layout and six full-MCP samples above were repeated serially
only after those support jobs finished. Earlier cost-01 measurements are preserved;
the table uses cost-02. There is still no before/after causal or qualification claim.

### Exact selected reading completion controls

Compare actual Product output with package-43 CE1's immutable reference, not only
with the preceding implementation. The representative browser control requires a
compact in-frame control group, original-record Source limitations in verification
originals, complete code before metadata, and exact camera/native return at five
widths. A missing independent article must retain original Source warnings at entry;
failed verification, current range denial and user rejection remain separate.

Before choosing a blank pointer target, wait for actual native scrolling and viewport
geometry to settle. Preserve pointerdown/selectstart targets and before/after selection
and scroll. A glyph moving under an earlier blank coordinate is not a blank-background
drag. Include an existing text selection: an empty selection alone missed the original
browser-selection conflict. The preserved pre-guard installed binary must reject that
control; the installed correction must preserve both selection and camera movement.
Numeric successful wrappers still require the expected matrix/result membership.

Raw originals, failed targeting/output attempts and regenerated exports remain under
ignored task paths. Normal retained-publication reads, later installed publication,
source-independent history, exact-candidate gate/resource results and human/assistive
observation must retain their own identities and outcomes. These controls introduce
no semantic format, Source lifetime, resource ceiling or external authority change.

The current authenticated Codex probe requires an explicit `--model` operand.
Archive collection and independent verification recognize that exact current command
shape, preserve the structural flag, redact the model under `provider_model`, and
continue to redact configuration and prompt bodies. The command-family regression
uses the actual model-bearing shape; a successful unknown-operand fallback is not
current grammar coverage. This correction changes no archive schema or bounds and
introduces no model-less compatibility branch or external-transmission authority.

### Complete package-43 CE1 fidelity correction — 2026-11-06

The subsequent user rejection identifies missing scroll tracking, diagram controls,
pane resizing, range choice and supporting-record composition, and explicitly
extends the same design to Repository explanation. The earlier `dd9fd3ec` gate
and static-only delivery do not establish the requested interactive fidelity.
Preserve those observations; do not reinterpret the rejection as user acceptance.

`viewer-design/ce1_interaction_fidelity.cjs` directly exercises the immutable
reference and actual repository/Work consumers. Check passive scrolling past real
headings with closed supporting records, consistent category/index cards, complete
Move-menu locations and selected context, one complete-family range chooser and
keyboard continuity, full-height separator hit testing, actual pointer width change,
Home/End/reset and exact return. Compare effective category/item/chooser styles
with the original, at five widths in both UI languages; native output has its own
script-free reading path. Pin the actual executable and original bytes and preserve
each failed attempt. Existing geometry, byte-binding, expiry/deletion and modifier
controls remain independent requirements. Deliver a runnable installed live review,
not only links to native exports. These checks grant no human/assistive acceptance.

The current user rejected the previous UI/design match claim and explicitly
identified package 43 and its original session. Preserve that correction alongside
the unchanged selected artifact hashes in the decision owner. The earlier e81f6c7c
qualification and delivery remain historical; they do not establish visual fidelity
or current-candidate qualification.

`viewer-design/ce1_design_fidelity.cjs` reads the immutable CE1 file directly and
checks actual live, JavaScript-disabled HTTP and script-free file consumers at
1440/1200/1024/768/390/320 pixels. Compare the three Work parents, grouped compact
contents, peer headings/record categories, typed status and effective typography,
spacing and disclosure styles. Check the compact participant/lane/action design,
one expanded exact code payload before folded metadata, panel dimensions and
line-number alignment. Keep permitted admitted content/provenance distinct from
the prototype's unadmitted-draft notice. Saved screenshots still require dependent
visual inspection; this is not a human comprehension or assistive acceptance score.

Development support preserved under ignored `ce1-fidelity-gyigfr1b/` includes the
original session/path/hash check, first mismatches, all failed variants and the
previous qualified e81 executable's actual rejection for missing Work composition.
The six-width comparison passed 24 conditions, and the independent five-width
camera/Source/return driver passed 15 live/native conditions. Viewer support passed
141 tests with four explicit ignored tests before the subsequently discovered CRLF
copy correction. These development results are not the clean-candidate gate.

The changed Source consumer shares bytes at appendix level and resolves per-claim
transport controls through exact metadata. Exercise every retained citation field,
chunk continuity and Unicode/CRLF boundaries, decoration refusal, cancellation,
shared-claim return, real deletion and native reading without its Runtime. Preserve
the existing attempt/result identities and first-cause/teardown separation when
updating the browser driver; exclusive output protection and package supplements
still require their direct self-tests. One quiet action opens the original complete
family; a numbered-link ordinal or one 4,096-byte transport page is not the new UI's
whole-range reading contract. Transport and permission limits remain unchanged.

Initial native width-fit is orientation. Capture it before using the actual 100%
radio for glyph/path/meaning checks, as the live driver uses its readable-scale
controls. Native radios must exist and work; an arbitrary miniature SVG is not a
fit exception. JavaScript-enabled feature fallback must really leave JavaScript
enabled while withholding ResizeObserver. Spacious temporal order/guards are
checked against admitted meaning, their own visible group frames and exact selected
captions. Hidden/foreign group meaning, misplaced messages, wrong routes, clipped
words and overlapping glyphs remain failures.

The previously authorized bounded Source scopes were observed anew in private
Runtime copies after ordinary retention expiry: thirteen Work windows (28,482
bytes), sixteen containing Music Deck windows (40,688 bytes, within the authorized
thirteen-file/twenty-one-window scope), and twenty Volicord windows (49,038 bytes).
Containing captures support only their exact admitted subranges. Six new ordinary
article publications and independent Work summaries preserve prior authored words;
new IDs and receipts distinguish them from old-publication expiry observations.
Old Sources, deadlines, repositories, R3/package-43 inputs and raw attempts remain
unchanged. Adapter-shape failures before admission are preserved, not retried as
favorable Product measurements. No new execution, external source dispatch, semantic
approval or user acceptance is implied.

### Repository Source binding failure diagnosis

An aggregate `repository Source identity/binding mismatch` does not identify which
of its thirteen predicates rejected the observation. The Operations reader reports
only fixed failed predicate names. The repository explanation integration control
independently changes each association, binding, retention or chronology field in
real stored observations, requires rejection without disclosure or mutation, then
restores the exact original and requires the same complete public Source result.
This diagnostic refinement changes no guard, clock, retention or format contract.

Citation fixture setup retains its exact temporary repository and Runtime on an
error or unwind and reports the path. Successful setup keeps ordinary TempDir
cleanup and explicit seed retention. The failure-path control uses an excluded
Source to fail after repository/analysis creation and checks preserved original
bytes; a successful fixture must still clean up. It does not retain every failed
test after setup or reconstruct already-deleted historical fixtures.

Use focused repository explanation/citation checks for diagnosis. Nonreproduction
in an instrumented or separate test execution cannot turn a failed Final into a
pass or attribute its cause to a clock. Preserve each outcome and original failure;
any later authoritative gate still belongs to its own exact clean candidate.

### Accumulated publication encoding cost — 2026-11-10

Candidate `22f243b891a1e414ec40b9aabe8119bf6a553c68` passed ordered Final
(847 passed, 12 ignored), rehearsal, bounded live-provider qualification and
all 55 functional V11 checks. Peak MCP RSS was 3,495,182,336 bytes and
post-warmup storage growth 488,268,426 bytes, within their unchanged ceilings.
Only V11 wall time failed: 986,732.167 ms against 900,000 ms. Preserve that
original gate/capsule and its numeric failure; these supporting corrections do
not qualify the failed candidate.

Request-local publication encoding now reuses the latest layout's packed shape
chunks only after packed-hash and exact current raw-byte comparison. Its latest
layout is independent of the potentially older complete value base. New, corrupt
or unequal chunks use fresh level-9 encoding. Interned scalar field/category
classification is computed once per immutable token, with the original container
and first-occurrence tracking. Positive latest-layout/older-base and poisoned
identity/wrong-body/invalid-envelope controls must retain exact full reads.

Complete metadata uses level 3 with bounded 8 MiB long-distance matching in the
same envelope/decoder. The original latest 14,759,327-byte metadata took about
4,000 ms at level 19 and 39 ms in this configuration; packed size increased
3,203,953 to 3,563,304 bytes. Across all fifteen original metadata payloads,
every decompressed byte matched, total packed size increased 48,049,170 to
53,440,422 bytes and level-3 encoding took 578 ms. Default small-window lower
levels produced much larger blobs and were not selected. All original files,
full coverage/provenance, histories, limits and observation boundaries remain.

The declared original latest snapshot's two-graph/full-encoding/three-durable-read
control took 36,232 ms before and 30,374 ms after. All 5,057 ordered shape hashes,
values and every manifest field except the physical metadata hash matched.
Complete graph and restored metadata equality, original input preservation and
corruption rejection passed. Its whole-process peak of approximately 4.09 GiB
includes the deliberately retained two complete graphs and is not an official
MCP capacity result. A separate full-history/three-fresh-analysis control and a
new exact clean candidate's unchanged gate are required for downstream claims.
The separate same-repository fifteen-history controls each preserved every
original complete graph/provenance fingerprint and produced three complete new
observations. Baseline analysis/publication took 36,221 / 36,311 / 36,143 ms;
corrected source took 30,761 / 30,179 / 29,975 ms. Full-history oracles are
separately timed and included in process peaks; both copies retained eighteen
snapshots. These matched-workload controls have distinct fresh observation times
and identities, not a normalized/partial result-equality claim.
Declarations, source/executable identities, stage traces, rejected compression
alternatives and raw numeric outcomes remain in ignored `encoding-physical-*`,
`metadata-*`, `shape-reuse-*` and focused validation artifacts. No workload or
graph/history reduction, format branch, lifecycle renewal or new authority follows.

### Resource observation cost after the CE1 correction — 2026-11-06

Candidate `4c87480297816a690877b7e0d7a179ef270c9f43` passed the complete
package-43 comparison, installed 330-journey corpus, Final (789 passed, zero
failed, five ignored), rehearsal and bounded provider qualification. Official
V11 completed 55/55 functional checks and 505 MCP calls but failed elapsed time:
969,558.136 ms against 900,000 ms. Peak MCP RSS was 4,193,951,744 bytes and
post-warmup growth 535,933,611 bytes; both stayed within their unchanged limits.
The failed capsule/archive and independent verification remain preserved.

The initial CLI analysis took 103.215 seconds versus the preceding e81 run's
30.737 seconds. Two private instrumented current-source analyses took about 31
seconds, so they do not reproduce or resolve that delay. A lower metadata
compression level was also rejected: actual blobs grew by more than 237 KB each
while the failed run had only 937,301 bytes of growth headroom. Neither these
diagnostic results nor the preceding candidate's pass qualifies this candidate.

The measurement path also repeated file metadata work. A read-only replay of the
exact failed final Runtime made 251,224 stat calls for fifteen manifests. Within
each observation, scan every Project's entire analysis tree once and use the
fresh regular, nonempty, canonically named direct blob entries for all manifest
references. Account every file's logical and allocated bytes, including unrelated
and incomplete artifacts. Never reuse file metadata across observations. Missing,
empty, symlinked or malformed references cannot establish completed warmup;
a symlinked blob directory cannot hide referenced bodies outside the accounted tree.
Product blob integrity validation remains the Production reader's responsibility.

The fixed original/prototype/prototype/original replay took 1.047/0.111/0.099/0.925
seconds with every resource field equal. Existing negative controls passed in
both implementations; additional controls exercise repeated references, creation,
truncation, deletion, symlink substitution and subsequent complete-tree growth.
These are supporting observations, not official elapsed-time results or a claim
about the historical c423 failure. Preserve the full workload, every observation,
RSS sampling interval, clocks, measurement start/end boundaries, metric definitions
and ceilings. A new exact clean candidate still requires its own complete gate.

### Reader-question production support — 2026-11-07

At `7d27a0d4` plus the scoped authoring change, inspection of reviewed originals
reproduced purpose/resume disconnection, repeated relations, mechanism-first investigation
and overloaded logical units. The confirmed preparation barrier was the generic
Repository instruction to put domain-record relationships before actual operations.
Work instructions also needed explicit investigation/findings and count-unit
distinctions. Existing v9 grounded captions/roles, independent short publications,
retained reading and current correspondence were sufficient; no new semantic
format, renderer, automatic refresh or second retained decoder was justified.

Ignored `rebuild/.local/reader-questions-y_2ijuvo/` preserves original hashes,
questions/facts frozen before drafting, every initial draft/refusal, exact Source
reads, normal prepare/compose/record receipts and complete public consumption.
Six new English/Korean articles cover the actual active repository, a reserved
Python webhook/agent/calculator repository at `5dd07d8`, and the original historical
investigation/no-change/paused Work. The Python article distinguishes
receipt from delivery, conversation state from callback deduplication, calculation
from submission, and mocked tests from executed results. These were new host words
from originals, not postprocessed exports or supplied expected prose. The Work
article is record-grounded report reading; missing original command-body association
does not establish a new execution or its cause. No distinct real implementation
or failed Work with established original provenance was supplied by this matrix.

Normal CLI and complete MCP reassembly preserve all six admitted articles and
permitted original code. Whole-article live/native reading passed 60 conditions;
body/caption evidence navigation passed 120 conditions over the two Repository
subjects at 1440/1024/768/390/320, including complete code, range choice, sizing and
exact return. These are source-familiar technical/visual observations, not isolated
first reading, human comprehension or assistive acceptance. The selected immutable
package-43 file matches the maintained CE1 SHA-256; the renderer was not changed.

All six original historical publications retain their exact IDs, words, figures,
preparation/realization hashes and recording times with expired cited ranges.
Four Goal-only name/progress-summary preparations are byte-identical between the
baseline and candidate binaries. Disposable copies of real records additionally
verify independent short reading after article deletion, same-text republication
with a distinct ID and unchanged realization hash, rejection of the old citation
identity, successful new exact citation reading and explicit Source deletion denial.
An availability notice is valid residual prose after deletion; the first control
incorrectly demanded an empty vector and is preserved as an assessment error.
A subsequent actual owner-document edit changed included-inventory correspondence
to `changed` in both languages while preserving the new publication and all its
meaning. Reading performed no new recording or silent current-basis rebinding.

Initial additive guidance exceeded the unchanged preparation bound; compaction
preserved evidence and the final-byte positive/refusal controls. Initial missing
diagram-title, obsolete instruction-order assertion, executable-copy contention,
missing Playwright and sandbox-browser failures remain separately preserved.
Focused budget, repository, Work publication, MCP Work, Viewer grounding and retained
read controls passed; three manifest-dependent/measurement tests remained ignored.
No authoritative aggregate, official V11 or legacy workspace validation was run.

Measured compact response/retained/export bytes are separate in
`production-metrics.json`. One uncontended cold-process complete Korean current
publication read took 25.236 seconds over 33 MCP calls: 133,172 content bytes and
43,875 evidence bytes produced 379,527 transport bytes; process peak was 67,576 KiB.
This is one complete-consumption sample, not an ordinary-read percentile or speedup.
Earlier current samples had overlapping readers and remain labeled accordingly.
Host authorship token/latency instrumentation, independently isolated semantic
assessment and actual human/assistive acceptance are unavailable. The task establishes
bounded real transfer through supported production, not universal author sufficiency
or complete coverage of actual Work kinds. Current/historical selection showed no
reproduced defect requiring a separate implementation commit.

### Topology-aware layout comparison and integration — 2026-11-07

This task is focused validation, not Final, official V11 or aggregate qualification.
The original six public answers and claims were frozen at execution HEAD 17436560;
no editorial text was changed for geometry comparisons. The representative is the
actual four-node/nine-relation execution-location graph. State, concept, dependency
and flow inputs were reserved as structurally different real transfers before
inspection. A separate Tiny City source snapshot at
6f58ababaa45d8cb4c74098a40830a65e802220a reserves independent worker/fallback reading
questions before its first layout; it is a new repository article, not invented Work
history. Earlier inputs, failures, code windows and CE1 references stay unchanged.

Compared actual elkjs 0.11.1 (EPL-2.0) and Graphviz 14.1.1 through Viz 3.24.0,
including identical measured text/label rectangles. Official versioned source and
runtime option discovery establish feasibility; installed `dot` was absent, not
rejected for absence. ELK runs inside native rquickjs 0.11.0 without Node. The initial
orthogonal integration's collision pass missed its long tracing detours, and it was
rejected after whole-scene inspection. Polyline was compared with the same labels,
ports and original semantics, not a relabelled/edge-reduced fixture. Stable sorting
and incident-port space are general policies; no repository or reviewed filename
selects geometry. Graphviz spline remains a credible alternative, not an installed
second engine. Its documented ortho edge-label/port limitation is material:
<https://www.graphviz.org/docs/attrs/splines/>. Selected ELK source:
<https://github.com/kieler/elkjs/tree/0.11.1>; bounded runtime APIs:
<https://docs.rs/rquickjs/0.11.0/rquickjs/struct.Runtime.html>.

In the source-familiar representative native comparison, summed directed path length
was 15,298px baseline, 6,465px ELK polyline and 4,886px Graphviz spline. Maximum paths
were 2,480/898/799px, with worlds 1072×1312/966×1276/1428×995. This is one topology,
not universal engine ranking or human tracing success. All five original Korean
graph topologies kept complete meaning and passed glyph/path checks under the new
policy. Fit and native reading states were preserved separately. Some wide transfer
worlds still require deliberate zoom/panning; fit-width is not readable-scale proof.

Direct controls cover cycles, parallel/bidirectional/self edges, isolates, repeated
names, long bilingual guards, branches, input permutations, duplicated IDs, missing
or reversed geometry, detached labels and long overlapping common-endpoint trunks.
The runtime refuses over-budget work and has actual memory/interrupt/no-external-host
controls. A direct consumer regression found missing inline state-owner repetition;
it was corrected at the shared graph boundary rather than deleting the expectation.
An actual prepare/observe/compose/record publication preserves original words and
roles with distinct new Source/publication IDs; live and native evidence checks use
original file bytes and exact origins. Retained historical publications are not
relabelled as new authorship.

Raw comparisons, measurements, failed setup attempts and public journeys live only
under ignored `rebuild/.local/topology-layout-20261107/` and focused-runner receipts.
Initial locale/namespace, unsupported private-runner paths and CLI draft enum errors
remain preserved as harness/setup failures. Engine layout time, initialization,
process memory, output size, dependency bytes and public reading are separate costs.
A debug cold graph render including engine initialization took roughly 0.94s and a
later state render 0.19s; these are individual diagnostic samples, not isolated engine
times, installed medians or whole-journey speedups. User comprehension, independent assistive acceptance and broader Work-kind
coverage are not inferred from collision checks or successful code recovery.

The separate temporal correction preserves original participants, guard/message
roles, strict/par meaning and order. Browser controls require visible local scope,
parallel operand separation, unchanged exact code and semantic camera return, rather
than accepting only accessible captions. Original Korean figures passed five-width
controls and English counterparts passed independent locale controls. A fresh real
historical Work publication keeps original words/conditions in each language with
new bounded file observations; it does not claim a newly executed test or Work result.

The interaction harness originally assumed every existing chooser had two ranges;
a real single-range Work context exposed that error. Its first failure is preserved.
The corrected harness requires the exact sole selection or exercises a real alternate;
it never fabricates a second Source. Home/End/Enter wording and actual displayed
widths, layout-version return, late responses and independent claim bindings remain
separate controls. Original CE1 source bytes/hash remain unchanged, and source-familiar
technical reading is not independent human/assistive acceptance.

The scoped temporal/keyboard reader matrix completed 60 exact-evidence conditions:
two original Work languages × five widths × live, live-no-JS and native file, with
both ordinary and last-message camera return. The full fault control also completed
on the real single-range Work case after its chooser assumption was corrected.
A separate attempt during filesystem exhaustion produced incomplete runner metadata
and later lost its selected panel; it was preserved and task-owned processes were
terminated. An unbounded held-response wait was found during diagnosis and given a
finite deadline, but it is not established as that attempt's causal failure. Fresh
bounded execution passed; non-reproduction is not an engine or environment repair.
Only this task's regenerable compiler incremental caches were removed for space;
originals, source, binaries, logs, raw attempts and earlier gate artifacts remain.

Post-commit temporal checks also preserved two Source-setup chronology failures
before layout: observations exceeded their canonical recorded times by 6,957µs and
10,161µs, with unchanged kind and revision. Both original stores remain under the
reported temporary paths, and the comparison is retained in ignored task evidence.
No clock, host service, Source lifetime or validation condition was changed. A
subsequent serial complete citation-consumer run passed all 32 tests; the first
post-commit library run passed 30 with one explicit manual probe ignored. This is
an environment/chronology observation and successful rerun, not causal repair or
new aggregate qualification.

The supported installer now verifies the embedded ELK distribution, exact runtime
family and upstream license hashes before building; installed notices include the
actual Viewer identity. Corrupted distribution and unpinned dependency controls
are refused. Clean-prefix installation and supported install/uninstall/reinstall
passed, preserving canonical data and unrelated notice files. The first installer
attempt built successfully but returned 2 because its Python command branch lacked
a success return; that packaging defect was corrected and the failed receipt kept.
The initial release build took about 146s; the successful clean-prefix installation
reused those build artifacts and must not be reported as a cold build measurement.

After installation, a child mount/network namespace hid development crates and
validation files, removed Node/npm/dot from PATH and disabled external networking.
The actual installed prepare/compose/record/status/export interfaces admitted the
reserved Tiny City article and served it through localhost. Every command exited 0;
live output was 1,173,132 bytes and the genuinely script-free native export 1,084,793
bytes. Its first live HTTP sample took 774ms. Native export as a whole took 0.81s and
46,684KiB peak RSS; this includes Product reads/rendering and is not isolated layout
time. Original frozen corpus words and histories remain unchanged. A Runtime-copy
Source-forget control removed dependent diagrams from the same live Viewer and a
new export while leaving distributed prior export bytes unchanged; its authorization
Source was explicitly synthetic, not represented as real user/Work history.

An optimized isolated diagnostic of the unchanged production Engine implementation
measured initialization at 153ms and three representative-shape layouts at
545/48/43ms, with 6,440-byte geometry outputs. It used the earlier measured
representative rectangles with current port-spacing/configuration; it does not
measure the installed article journey. Initialized JS heap was 11,650,523 bytes;
post-layout retained heap was 15,648,623–15,654,347 bytes, distinct from the diagnostic
process peak RSS of 30,360KiB and the enforced 64MiB heap limit. These single-process
samples have uncontrolled OS caches and establish no percentile or memory-leak claim.
Embedded ELK source is 1,607,470 bytes. Installed Viewer/CLI/MCP executables are
22,614,496/32,663,712/35,078,448 bytes and notices/manifest 20,277 bytes; those are total
artifacts, not incremental dependency size or a comparison with another build.

Installed CLI/MCP complete-read reassembly passed for all six mechanically rebound
original articles plus Tiny City, against separately recorded meanings and original
code ranges. Single cold-process samples ranged 0.118–4.535s and 17,816–50,352KiB peak
RSS; MCP performs no graph layout and these numbers do not imply engine speedup.
The installed real-publication browser matrix and its raw conditions remain in
task-scoped ignored evidence, separate from independent human acceptance.

### Sequence dashed-stroke visibility — 2026-11-07

User review identified faint sequence dashes. The shared Reader half-opacity
lifeline rule compounded the spacious scene's pale stroke, and fit also reduced
stroke width. The correction uses opaque contrasting temporal guides and
non-scaling guide/message/bridge strokes for inline and spacious sequences. Group
fill retains its prior effective alpha (0.35 × 0.6 = 0.21); only stroke visibility
changes. SVG coordinates, text, semantic roles, dash meanings and layout keys do not.

Seven real sequences and two explicitly synthetic sequences were compared at
1440/1024/768/390/320, retaining both entry and native full-scale observations.
All 45 before conditions exposed the visibility threshold miss; corrected strokes
passed while exact SVG path/participant/text geometry stayed unchanged. Calculated
minimum composited stroke contrast was 1.17 before and 3.40 after, with minimum
screen stroke 0.13px/1.25px. These are computed-style/alpha observations, not pixel
contrast on every device or independent user/assistive acceptance. Browser captures
and failed/earlier trials remain in ignored `sequence-contrast-20261107` evidence.

The actual final Viewer and CLI build and seven ordinary native exports passed.
Direct live/native code/claim/camera consumption passed 56 checks for the original
seven sequences in both locales and desktop/mobile widths. This focused paint
validation neither reauthors publications nor supplies aggregate/official V11
qualification; distributed previous exports retain their original stylesheet.

### Primary live Reader UI review — 2026-11-07

User review found that the diagram controls and overall review presentation did
not show the adopted UI. The delivered gallery primarily opened static/native
documents and cropped figures, while isolated synthetic PNGs contained no Product
chrome. Those useful binding/geometry observations did not demonstrate the selected
interactive experience. The existing Reader owner already requires a primary live
entry; no new design approval or alternate UI is introduced.

The correction launches actual installed Viewer listeners for the declared
Runtime/Project scopes and links the current live documents/figures, using native
exports and synthetic inspection only as explicitly labelled supplements. Current
response identities own figure links; stale input cannot restore a missing figure.
The launcher does no capture, authorship, publication or provider work. Its private
process/session metadata is excluded from static shareable archives, and shutdown
terminates only its own listeners. The static package entry now names its actual
mode and does not imply camera, passive-TOC or resize parity with live UI.

Supported local installation and startup/read/teardown passed for four listeners,
seven existing documents and eighteen current figures. Installed Product versus
immutable CE1 interaction fidelity passed ten desktop/mobile conditions; complete
Work composition/pane/temporal drawing comparison passed four. The static package
boundary checks also passed. These are technical/source-familiar results; the
delivered correction is not independent human/assistive acceptance or aggregate
qualification. Viewer presentation and admitted meanings were unchanged in this
delivery correction.

### Sequence foreground and supporting-guide hierarchy — 2026-11-07

Subsequent user feedback rejected the dashed guides as stronger than the objects.
The preceding absolute-contrast pass did not test visual hierarchy: guide strokes
kept their screen width while pale participant borders shrank at width-fit.
Participant borders now also keep screen weight, with stronger contrast and width
than lifelines, group frames and parallel separators. Supporting guides remain
opaque and visible but lighter/thinner; dashed returns stay foreground messages.
The earlier absolute guide-contrast threshold is not retained as the acceptance
criterion for this correction.

An actual live preview and normal installed/native output were compared using the
same seven real and two synthetic sequences at five widths. All 45 prior entry
conditions reproduced the hierarchy inversion. Corrected entry and native full
views preserved exact SVG geometry/text and placed object/message contrast and
screen weight above the supporting guides. This is source-familiar browser/style
evidence, not independent human acceptance. There is no retained-format, layout-key,
Source-lifetime or authored-meaning change. The review launcher permits explicit
loopback binds so replacing its own session can retain the user's current URLs.

### Current diagram design user adoption — 2026-11-07

After delivery of `97fae94d7ce3ccc0358d67fcf3c33e99f3ca99e8`, the user stated
“현재 도식 디자인을 우선 채택하겠습니다.” This supplies explicit adoption of the
current diagram design, recorded with scope and revisit conditions in
[the decision owner](open-decisions.md#current-diagram-design-adoption--2026-11-07).
It follows the corrected hierarchy and live Reader delivery; it does not rewrite
the earlier rejected presentations or their source-familiar technical results.

The delivered candidate's post-commit hierarchy comparison passed nine sequences
at five widths (45 paired conditions), preserving exact SVG geometry/text. Its
actual installed live Reader passed at 1440/390 with object borders stronger than
supporting guides and working movement, zoom and expand/return controls. The private
`hierarchy-post/result.json` and `active-ui-check-post-02/result.json` retain these
observations under `rebuild/.local/sequence-hierarchy-20261107/`;
both focused commands exited 0. These are prior candidate-bound results, not new
executions by this documentation-only adoption record. User design adoption,
independent comprehension/assistive evaluation and aggregate/official V11
qualification remain separate; the latter two are not established by this statement.

### Shared evidence presentation controls — 2026-11-07

`viewer-design/evidence_representation.py` partitions original serialized UTF-8
bytes into disjoint CSS (including style attributes), SVG, code markup, observation
metadata, native origins, claim contexts and remaining HTML. Its `--self-test`
checks nested code and inline CSS accounting. Regions sum to raw bytes; gzip is
compressibility only. Count DOM, style elements, aliases and shared contexts
separately from original Source text, response, retained envelope and wire pages.

`viewer-design/evidence_sharing_browser.cjs <private-config.json>` reads actual
script-free exports at declared widths. It independently checks every citation
against preserved public bindings and repository range hashes, every physical
payload against complete original bytes, and every public diagram role's contextual
range family and exact native return. Private config uses the ordinary `cases`,
`playwright`, `chromium`, `fontconfig`, `output`, `widths` fields; `all_ranges:true`
visits every covering choice. Exclusive attempts retain failures and first-display
samples; these are technical observations, not human/assistive acceptance.

Keep live/native history, focus, resize, changed-engine identity and late-response
negative controls in the existing document evidence journey. Its executable entry
is `grounded_diagrams_browser.cjs` with `document_reader:true`;
`document_evidence_journey.cjs` is its module, not a standalone executable.
Installed CLI preparation/composition/record/export, actual HTTP and complete MCP
reassembly remain independent downstream controls.
Mixed Work controls also visit paragraph `observed_execution` ranges. Their
original oracle is an independently preserved version-4 Work Source read, bound
to Project, Work, Source revision, snapshots, command label and observation
fingerprint; a repository file cannot stand in for stdout/stderr. Python and Node
controls reject altered receipts, wrong identities and invalid UTF-8 bounds.
Retained historical reads assert their explicit comparison/limitation rather than
claiming current correspondence. These are transport and authority checks, not
semantic or human acceptance. Real forgetting on a disposable
Runtime must remove shared origin contexts and code from new live/native output;
previously distributed exports remain immutable.

Viewer citation controls vary origin and citation counts independently, including
duplicate wording. Equal-byte independent Sources have mixed expiry. Partly
overlapping observations include an expired enclosing body, an expired overlap and
one permitted bounded prefix: neither old unions nor another identity may restore
forbidden surrounding bytes. Preserve original hashes/coordinates and every
unavailable choice. A nonoverlapping capacity control must identify its limiting
policy separately; renderer savings cannot be claimed to solve that obstruction.

### Complete embedded publication capacity — 2026-11-07

The accepted capacity correction changes only Projection's read-time embedded
aggregate, 49,152 -> 65,536 bytes. Preserve a valid 55,000-byte, zero-overlap
control with its original two omitted windows before the correction. Afterward,
read the same old publication and a normally prepared/composed/recorded fresh one
through installed CLI, actual HTTP, full MCP reassembly and script-free export.
Keep original publication/preparation IDs and managed-record bytes independent
of new preparation. Do not infer a lifetime extension from better inclusion.

`citation_reading::complete_nonoverlapping_code_has_an_exact_aggregate_boundary`
uses unchanged complete independent originals totalling 65,535/65,536/65,537
bytes. Check exact embedding through HTTP/native consumers, explicit whole-window
overflow scope and complete 4,096-byte range paging including omitted windows.
The existing priority fixture is not reduced: its formerly omitted inventory now
fits, while complete mechanism windows and all original hashes remain required.
Keep response/retained/preparation byte edges, role/format and fixture registry,
locale, transport/reassembly, historical reading, mixed Source expiry/overlap,
installer and real deletion controls directly coupled to this policy change.
Measure additional original-code bytes, serialized markup, DOM, memory and wire
pages separately; a larger raw inclusion bound does not predict their costs.

### Record reads without code-map materialization — 2026-11-07

The [record-read cost observation](../../validation/end-to-end/multi-repository/runtime-read-costs.md)
binds the complete same-input CLI comparison to the actual unnecessary graph
read/map construction. The CLI integration test
`record_commands_preserve_records_without_materializing_or_certifying_code_graphs`
checks complete canonical output, distinct Python/Rust/TypeScript inputs, damaged
graph versus metadata scope and nonmutation. Existing Candidate dependency controls
remain required. Code-map integrity stays with doctor/code consumers; a record
result explicitly reports `code_graph: not_requested`. The historical passed gate
and missing original phase telemetry remain distinct from this new measurement.

### Actionable ordinary authoring failures — 2026-11-07

A new Work flow diagram exposed `flow` in preparation wording while the actual
serialized variant is `flowchart`; generic CLI decoding also hid that cause.
Preparation now uses the exact kind, and CLI returns a bounded input-only
diagnostic. MCP already supplies schema-path/allowed-value failures; that behavior
is preserved rather than replaced. `explanation_cli` rejects unsupported roles/kinds and long
control-containing values without mutation; the existing host composition test
checks the same cause and preserved prior records. Normal Source-backed Work
composition remains the positive downstream control. These changes correct a
producer barrier; they do not establish transferable semantic quality by guidance.

The existing near-limit `explanation_budgets` corpus is unchanged. The first
expanded concise wording exceeded preparation by 40 bytes and was rejected;
shortening redundant guidance while retaining every instruction restores that
same complete evidence shape. No input, response, retention or gate limit changes.

### Work Source validation materialization — 2026-11-07

Actual new Work composition/recording exposed another full graph restoration:
their current-code validation used only Source identity and inventory. The same
verified metadata reader now supplies those fields for Work as for Repository
articles. `work_source_authoring_uses_verified_metadata_without_certifying_graph_integrity`
first reproduced rejection on unrelated corrupt graph bytes. It then checks
identical healthy/graph-damaged realization, successful recording, independent
doctor corruption, metadata-corruption rejection and unchanged prior records.
The [cost observation](../../validation/end-to-end/multi-repository/runtime-read-costs.md)
keeps the fixed real-source comparison distinct from new article quality and gate
qualification. Source capture's recorded worktree provenance and cost remain
separate; no snapshot schema, history, graph payload or authority is removed.

### Work claim, figure and qualification order

Use task-scoped `volicord-projections` article tests and Viewer `grounded_reader`
with `authored_checks_and_caveats_stay_with_their_figure_across_public_consumers`.
The controlled case submits mixed roles and a Source-grounded figure through
normal MCP prepare/read/compose/record and compares complete original paragraphs,
figure position and full code in human CLI, live HTTP and native snapshots. It includes an
unavailable prior body and no execution/acceptance; no before-image is fabricated.
The ordinary article browser additionally compares the whole admitted unit vector
with actual DOM order, retaining exact evidence/return and nonmutation checks.

Actual investigation and performance Work publications are separate dependent
host production from original records. Compare their claim-to-check relationships
and scope with those originals, and test CLI/complete MCP/live/native reading.
A transport/order pass or controlled fixture is no independent semantic or human
verdict. Use focused logs and numeric exits; no aggregate or official V11 is implied.

The 2026-11-12 selection control additionally requires no selected Source or
citation request after a node/relationship activation: only the exact below-figure
explanation opens. Its explicit action then opens the original exact Source family.
All diagram kinds place their authored description above the visual. Live/native/
offline controls retain native modified links, full bytes, origin/camera return,
changed ranges and publication-loss behavior.

### User-activated Viewer entry

Viewer's earlier scoped controls
`pending_job_errors_discard_runtime_without_releasing_a_borrowed_context` and
`interrupted_job_releases_context_and_runtime_without_leaking` directly exercised
deferred native jobs, interruption and Rust-handle release. Those historical
observations did not establish safe native disposal across the complete Viewer:
the `ccee86644` Final reproduced an in-process `SIGSEGV`, also reproduced by a
bounded debugger run. The native defect is not claimed repaired.

The maintained controls now follow the already accepted failure owner's disposable
worker boundary. Closed test-only fixtures submit the same Error/null/undefined/
number throws, deferred jobs, actual interrupt, memory/stack/time/job/output bounds
and positive handled-rejection/host-restriction controls through that worker.
Every failure must reject geometry, discard and reap the child, then admit complete
geometry from a fresh child. Test-only, content-free child traces distinguish control
preparation from entry into the intended callback/resource operation. A framed
negative outcome must match its exact expected reason and stage; unrelated startup,
protocol, timeout or cleanup outcomes cannot supply it. The timeout resource control
separately permits the parent request deadline after verified operation entry.
Only a pre-cleanup `observed=signal:N` establishes an observed native fault;
`cleanup=signal:N` alone never does. Containment is not a VM-disposal assertion.
The interrupted-job fixture retains the Rust-handle release
probe inside the child when native execution returns normally; a signal cannot
supply that probe's result. An intentionally held handle independently verifies the
probe's explicit failure. Startup protocol/rejection followed by forced kill remain
distinct negative controls. Recovery parses complete bounded two-node, one-edge
geometry with finite coordinates and a nonempty route. Successful handled-rejection reuse must retain the same
worker. No renderer, failure bound or production native ownership changes.
Development/test builds optimize only the pinned `rquickjs-sys` package at level
2; the remaining Rust development profile is unchanged. This retains Rust 1.85,
the exact native dependency/license family and every existing engine bound.
Before promotion, compare complete ordered geometry responses, including GWT's
request-varying internal fields, and repeat the complete default-parallel Viewer.
Compiler/source identity and all costs belong to the measured build; this profile
choice cannot qualify unrelated workloads or assert a causal native-memory repair.
Run the complete Viewer library in default parallel mode as well as these scoped
controls. Native sanitizer diagnostics have separate
build/exit records and never replace the ordinary gate or justify changed limits.
Passing scoped controls or one complete execution does not resolve a failure in
a broader or repeated execution. Preserve every numeric exit and signal with its
candidate/build identity and scope; label missing identity as unbound evidence.
A proposed repair remains unqualified while covering evidence is missing or
failures remain unresolved. Qualification from an earlier candidate cannot be
assigned to a changed worktree.

Closed native controls also retain content-free initialization phase entries for
runtime creation, Context creation, host/bundle/adapter evaluation and Rust callback
installation. Each entry proves only that phase was entered. `prepared` still
requires successful initialization and callback installation; `operation` still
requires entry into the intended control. A missing `prepared` must not be
attributed to ELK evaluation alone. These test-only traces neither alter production
transport nor prove a causal repair of native memory corruption.

Context-allocation and embedded-bundle allocation controls separately reduce the
test child's available heap to enter real initialization error paths. Require the
exact framed initialization rejection and phase entries, absence of `prepared` and
`operation`, child reaping and complete fresh geometry. A native signal or cleanup
signal cannot satisfy these controls. Preserve the original failing execution and
the first invalid-access diagnostic; a same-control post-fix memory check must
distinguish intentional retention until child exit from destructor/leak safety.
Production heap limits and all ordinary execution controls remain unchanged.

The real-expiry Viewer control must first observe the complete available original
in its pre-expiry snapshot. Capture the same short-lived Source once, after the
other fixture observations, and render this baseline before unrelated read or
page checks. Keep the original ten-second lifetime, eleven observations, retained
publications and full post-expiry cleanup/restart/stale-publication assertions.
An already expired baseline cannot establish a stale-publication rejection, and
must not silently count as that positive-to-negative transition. No future clock,
deadline rewrite, Source renewal or old-body fallback may supply this evidence.

Status-icon geometry is a visible-reading observation. Check the displayed Work
metadata, then open a related Decision through its real disclosure before checking
its painted icon bounds. A zero computed SVG width inside a closed native disclosure
does not establish a visible defect. Preserve that failed measurement; do not infer
its browser cause from a later non-reproduction. Continue checking the actual opened
state and exact navigation rather than expanding every Decision for the initial view.

For command-code origin, run the scoped Host `work_explanation` regression
`pinned_command_origin_preserves_observation_and_does_not_color_labels_or_mixed_logs`
and Viewer syntax/reader checks through `validate focused`. Normal MCP preparation,
retrieval, composition, recording, Projection and selected citation reads must keep
command identity/coordinates while exposing independently verified Git-file origin.
Python and a different supported language, wrong revision/range, misleading labels,
plain/mixed output and denial are independent controls. Actual dependent publication
CLI/full MCP/live/script-free wide/narrow reading, exact code/hash/origin comparison,
focus return, Source expiry/deletion and portable extraction remain separate checks.

`executable_http::user_document_links_allow_entry_without_admitting_cross_origin_data_or_mutations`
checks actual listener entry and negative Host/Origin, incomplete/duplicate Fetch
Metadata, iframe, citation and POST boundaries without canonical mutation.
`native_location_browser.cjs` follows a real local-file link with scripting off,
observes final browser wire metadata and requires HTTP 200 before document/code
navigation. Direct `goto` alone cannot cover this entry. Preserve the old Viewer's
403 as the counterexample; do not weaken Source or mutation authorization.

### Ordinary host production controls

Focused Host `work_explanation::ordinary_production` and Operations
`work_publication::production_tracks` exercise explicit produce/compose/record/status,
Korean name/summary, exact public MCP reassembly, CLI status/skip, meaningful same-Work
progress, independent Works, stale/superseded preparations, failed refinement and
restart recovery. Repeated status and unchanged produce preserve complete canonical
and privacy state. Existing Work/Repository/Decision/Source/Viewer publication tests
remain their lifecycle and consumer owners. These authored structural controls do
not establish actual first-result quality, live model reliability, token cost, human
comprehension or qualification. Current-host original drafts, failures, later edits
and Source reads are separate ignored runtime deliverables; production stage costs
must distinguish host/model, Source, composition, persistence and reading. Unknown
telemetry stays unknown; no arbitrary ceiling or authoritative aggregate is added.

Focused Host `normal_article_production_requires_an_actual_diagram_assessment`
checks omitted assessment rejection, an authored-but-empty refusal, justified
no-diagram recording, foreign-Work rejection, explicitly insufficient evidence and
unchanged-basis skip without repeated prose cost. Existing grounded diagram and
complete-publication controls retain claim/role/condition/linear-reading checks.
These controls establish admission, not semantic sufficiency. Current-host actual
figures require independently inspected permitted originals, exact original drafts,
failed/edited attempts, assess/compose/record receipts and complete public readback.

The real ten-second citation expiry window is scheduled exclusively against other
fixtures in the same citation-reader test process. Ordinary fixtures may overlap
and acquire nested setup permits; waiting for the short exclusive interval occurs
before its Sources are observed. The input remains exactly eleven observations,
one original ten-second deadline, the existing twenty-second wait guard, and all
pre-expiry/cleanup/restart/stale-publication assertions. No TTL, clock, deadline,
Source authority, output bound or qualification budget is extended. A dedicated
scheduling control checks nested shared setup and exclusive handoff. Preserve the
original aggregate expiry failure separately from the repaired fixture's results.

## Canonical explanation evidence paging — 2026-11-14

An actual ordinary pipx continuation could not prepare its updated article:
187,604 bytes exceeded the unchanged 131,072-byte preparation bound. Preserve that
candidate's failed production and original history; a later fix does not upgrade it.
Read-only diagnosis separated canonical evidence (137,930 bytes) and Source status
metadata (45,213 bytes). Field scoping and scoped-run interning did not solve the
complete shape; neither pruning nor a larger limit is the repair.

Preparation now references large historical canonical fields with exact length/hash,
while explicit Work/Decision evidence reads return bounded complete JSON pages.
Authored controls must reconstruct every referenced original field, including
multibyte and escaped text, through Operations and actual CLI; exercise the MCP
live-request boundary; reject changed basis, foreign subject/language, mixed-field
continuation, missing fingerprints and invalid byte offsets. Canonical data, Privacy
state, admitted publication grounding and all byte bounds must remain unchanged.
The preserved actual pipx basis also needs read-only preparation and exact page
reconstruction, separately from actual host authorship or a new measured campaign.
Its development diagnostic produced a 111,783-byte plan and reconstructed all 45
referenced fields with exact byte/hash/JSON equality and unchanged canonical data.
This is technical evidence only, not a replacement publication or human verdict.


## Lossless explanation citation representation — 2026-11-14

Actual complete Tree-sitter and pipx repository drafts exceeded the unchanged
56,320-byte realization bound, with repeated citation provenance dominating the
serialized body. Keep those original refusals, prose, diagrams and selected ranges.
Format 10 shares complete context/Source metadata and uses fixed typed citation
tuples; this changes representation, not evidence authority or content budgets.

Controls must compare every expanded citation field and complete prose/diagram
meaning after deterministic roundtrip, including multiple contexts, repeated Sources,
multibyte claims and different evidence-use roles. Reject non-current envelopes
before domain decoding, invalid tuple length/types, missing/out-of-bounds references,
duplicate/unused/noncanonical tables, and excessive logical unit/citation counts
before alias expansion. Preserve the existing realization, preparation, retained
body and Source limits. Ephemeral host drafts still select explicit Source ranges.

Exercise actual Operations composition/recording, CLI and complete MCP publication
reassembly, current retained-body reads after restart, Viewer live/native/offline
evidence navigation and applicable document generation. Independently inspect full
expanded bindings; compact tuples are not public reading identities. Existing wrong
Source/revision/range/claim, deletion/expiry and replaced-publication controls remain
required. A read-only replay of an old permitted draft is support evidence only;
representation success cannot replace actual authorship, a fresh candidate campaign,
independent semantic review or human observations. Preserve deeper diagram admission
errors revealed after the byte barrier is removed and label any authored correction
separately from its unchanged original.


## Current citation wire in reviewer observations — 2026-11-14

A valid current cited response passed Product/lifecycle validation but the older
review selector emitted three false omissions: two citation tuples and the shared
provenance tables. Preserve that first reproduced failure. Reviewer returned-meaning
schema 2 must retain exact current tuples/tables in both measured operation and
steward response/record paths, without widening body retention or interpretation.
Positive controls compare complete selected response facts, receipt projection,
roundtrip validation and privacy-body admission. Negative controls reject the old
projection envelope and preserve malformed tuple/unapproved body omissions. Run
the coupled meaning/capture/review/collection replay consumers. Keep Product
candidate execution and collector identity separate: repair the collector and
reprocess unchanged captures rather than replaying conversations for a tooling fix.

The actual CLI support now explicitly observes one included fixture file, composes
complete en/ko cited articles, records/reads them through the real Product, then
projects and independently validates the copied steward lifecycle. Preserve the
initial incomplete authored draft refusal. Full current-plan and exact record
publication metadata must survive as well; diagnostics print only stage states,
byte counts and bounded omission paths rather than entire evidence bodies.

The complete MCP measurement oracle likewise compares the exact original compact
record/response before expanding a separate current-wire view for public units,
citations and byte windows. A flat-citation assumption previously rejected valid
current records; retain that reproduction. Exercise original/public tampering and
unchanged-input controls, plus actual CLI en/ko record/readback into this oracle.
This repairs measurement tooling only, with no Product replay or decoder fallback.

## Command-path classification in retained observations — 2026-11-15

An actual successful `privacy status` CLI response was classified as a Project
status read because the collector searched every argument for `status`. Its
selected-Work omission was therefore an observer error. Route the primary command
path after known global options, keeping Privacy status distinct and retaining
its exact public response without imposing the shared Work-answer schema.
Option values and nested command nouns must not select a different operation.

Immutable collection verification distinguishes raw observations from historical
selector claims. Only when the already verified retained CLI selector bytes
differ may its operation label and dependent review-meaning hash differ from the
current interpretation. Validate historical claim shapes, compare every row,
payload hash, execution outcome, coordinate, subject and lifecycle exactly, and
return the current interpretation. MCP operation labels remain exact. Current
producer labels/hashes and malformed or altered raw evidence must be rejected.
Keep the original wrong projection and independent review, append the corrected
evaluation, and check actual unchanged captures plus coupled collection/review
consumers. This tooling repair grants no missing historical field, semantic
verdict, Product execution, or human acceptance.

## Quiet evidence scope and historical-only opening notices — 2026-11-15

Subsequent direct feedback removed the ordinary embedding-omission cue entirely;
exact omission facts remain inside evidence inspection. Description-step browser
controls exercise actual previous/next activation, unchanged document/figure
scroll and keyboard focus on an available local control. Preserve the initial
native-fragment focus regression and its corrected actual browser observations.

Normal article production now separates current publication, diagram applicability
and exact-realization host reader review. Exercise missing/stale/wrong-scope reviews,
partial useful text, independent language coverage, no-change investigations,
unchanged Source retention, corrupt/non-current metadata and explicit recovery
through actual CLI/MCP consumers. Host-positive declarations are not semantic or
Human acceptance. Campaign collection additionally retains complete explicitly
selected reader languages; reviewer package controls reject swapped identities
and positive judgments missing a selected language. Existing historical runs and
deferred Human answers remain unchanged.

Selected-language collection also exercises the actual `observed_snapshot`
adapter with the maintained process Recorder and a controlled local executable.
An injected snapshot writer alone cannot expose receipt-directory collisions.
Each output document owns separate create-only command/result/stream evidence;
registering a later language must not register an earlier receipt again. Include
multiple body languages sharing a UI locale, a real nonzero selected-language
process, continued capture of later languages, and complete inventory checks.
Keep the first failed capture unchanged and reprocess the same completed original
conversations with the corrected collector; do not replay user work or substitute
one language's HTML for another.

Independent rendered review found repeated per-citation embedding diagnostics in
ordinary Repository prose. Preserve the original HTML, screenshots and two
violated assessments. Ordinary evidence actions now aggregate missing embedded
ranges into one information cue with accessible scope text; exact range states
remain in the included-code disclosure and Source reader. A selected figure
claim retains one explicit limit for its entire supporting set. No Source,
publication, range, byte bound, expiry or authority is changed.

Exercise complete and overflowing independent-window fixtures through real
Operations recording and HTTP, including multiple omitted citations, the quiet
ordinary action and the exact figure/evidence limit. Check actual current
publications with development live, native and script-free consumers separately
from a changed candidate's gate and fresh campaign. Replaying older publications
does not upgrade their original production or establish new user acceptance.

Direct user feedback also identified the opening historical-adversity notice.
Keep past observations in folded verification originals and record flow, without
claiming they are resolved. Positive controls retain the original failed report
after an explicitly comparable pass; negative controls keep selected failures and
unrelated-pass/comparison-unknown alerts. Failed originals, comparison details,
canonical state and the CLI/MCP facts remain unchanged.

The first official aggregate rejected a raw-string assertion expecting a literal
apostrophe in the evidence action's HTML attribute. Preserve that failed aggregate
and exact test ELF. The escaped attribute decodes to the same accessible instruction;
the control must compare decoded label text while retaining exact Source targets,
code, claim and bilingual checks. This test correction supplies no passing gate;
the next clean candidate still requires its own authoritative execution.

## Source-independent collector revision witnesses — 2026-11-15

A copied result passed with original campaign/Runtime paths denied, but a stronger
no-subprocess check exposed `git show` reads from the operator's Git object store.
Preserve that original success scope and the stronger refused attempt. Retained
producer hashes alone do not prove their relationship to the recorded collector
commit when the original Git repository is absent.

Private result lineages now retain a bounded Git commit/tree witness for exactly
their collector producer paths. Verify the commit and ancestor tree object hashes,
regular-file modes, exact minimal tree closure, final blob identities and existing
SHA-256/byte bindings without Git or historical-code execution. Do not copy
unrelated file bodies. Missing, foreign, malformed, rehashed or incomplete proofs
must fail. Current collection and new qualification/approval retain strict local
revision/current-policy verification; archival reading verifies the recorded
current-schema policy and replays its observations without claiming current-policy
equivalence or new authority.

Lineage publication retains the exact evaluation, receipt and qualification
bytes checked by their loaders. Review preparation and qualification derive
their references from the same validated campaign evidence bytes and evaluation
publication they consume. Before publishing, both revalidate the evaluation
and compare its exact data and receipt bytes with that snapshot.
Bound raw artifacts are verified while copying.
Ancestor synchronization also covers an existing prefix left by an interrupted
publication. Test-only conversation generators live outside the evaluator's
policy file inventory so fixture edits do not change policy identity.
Copied lineage verification checks metadata and semantic input bytes against the
receipt as the consumers read them. Work replay uses the same receipt-bound byte
reader for rollouts, canonical bundles, support summaries and referenced artifacts.
Parsers consume those bytes directly. Review preparation derives all Work diagnostics
from the canonical bundle bytes retained for that journey. Review verification parses
the package member already checked by the receipt reader, including in copied lineages.
Review preparation and verification share count, member size, and aggregate byte limits.
Each indexed evidence identity owns one artifact path throughout preparation and verification.
Campaign evidence, Git code attachments, and direct observations share the same evidence
budget. Preparation checks the complete inventory, manifest, and draft before publishing.
Preparation and verification reconcile each indexed path, byte count and digest
with the artifact inventory before any evidence payload reads during verification.
Campaign and evidence-set metadata, machine evaluations, qualification and lineage metadata,
review preparations, drafts, recorded judgments and receipts share one strict JSON decoder.
Duplicate members and non-JSON constants are rejected before values are admitted.
Campaign and copied-lineage verification check the same evidence inventory kind and schema,
including the original inventory retained as a collection input.
The deterministic conversation self-test resolves the candidate once. Synthetic
descriptors and supporting summaries bind that commit, with authority bytes read
from its Git tree. The same candidate is passed to the evidence evaluator.
Each read uses the member's declared size and verifies the receipt and digest.
Directory staging, installation and final
synchronization share the same opened parent. A moved destination after install
reports the published effect with an unconfirmed requested path.

`retain-collector-provenance` may publish a separate corrected lineage after
verifying all original payload hashes and fully checking the new package. It must
leave original observations, evaluations, reviews, qualifications, approval and
both original packages untouched. Old packages without the witness cannot silently
fall back to Git during copied verification. Test actual temporary Git objects,
original-repository removal, forbidden subprocesses, tampered bodies/trees/modes,
source-independent publication, missing-proof refusal and append-only retention.
Actual copied verification must deny all original campaign paths and all subprocess
readers. A provenance repair does not replay native conversations or upgrade any
original semantic or Human verdict.

The technical-reuse support fixture must commit its exact collector producers in
its isolated Git repository and use that repository for collection and witness
publication. A patched revision from a different repository cannot supply a real
commit/tree witness. Keep the no-technical-execution guards and use the maintained
capsule reader in that fixture rather than its entrypoint-only stub.

## Partial returned-meaning consistency — 2026-11-16

Private returned-meaning schema 3 compares only observed values. Preserve the
reproduction where an entire provenance field is replaced by a valid byte-budget
marker but schema 2 reports changed Project/subject, generator assertion and
grounding. A missing member or incomplete key inventory must remain unknown;
visible conflicting sibling values, claim roles, complete grounding inventories
and recorded directions must still fail their consistency checks. Keep every
omission and its original coordinate, all retention bounds and the complete-capture
qualification guard unchanged. This repairs diagnostics, not missing interaction.

Run `review_meaning_self_test.py` for whole/partial/suffix omissions, independent
visible contradictions and exact-current version rejection, then the coupled
capture, review and collection consumers. Compare actual immutable return records
before/after reprojection: omission lists and semantic completeness must be
identical while unsupported contradiction diagnostics disappear. Preserve old
packages with their original collector proof and verification; prepare new review
packages from unchanged captures under the new collector identity. Product runtime
execution, earlier user acceptance and Human observations are not replayed or
upgraded by this collector correction.

The Product-backed rehearsal's portable temporal summaries use the canonical
selected-Goal observation-time error class. The emitter and closed result reader
must agree before writing a summary. Actual Rust DTO counterfactuals exercise this
portable emission/validation boundary as well as the Naturalistic observer; rehashed
old generated-provenance labels, unknown/private messages, wrong-cause errors and
hidden errors must reject. Preserve the original result-contract failure and
independently verified failed archive. Diagnosing its completed inner pipeline is
not a new gate pass, native conversation, qualitative result or Human observation.
The same portable consumer must run over the real resource support result before
it is returned. A completed three-child EOF fixture requests observer stop after
all three stopped lifecycles are sampled; this is `stop_requested`, not a reached
watchdog deadline. Require that exact combination and continue rejecting active,
partial, interrupted or deadline-ended substitutions. Observer bounds and Product
process/resource semantics are unchanged.

Provider process classification fixtures must separate an ordinary nonzero exit's
execution allowance from the short timeout trigger being tested. A timeout or
cancellation fixture must stay alive for observation; a two-second child can finish
normally while its observer is descheduled, correctly producing Failed instead of
TimedOut. Keep the actual 30ms negative deadline, use a long-lived finite sleeper
for stop cases, and retain expected failure/timeout/cancellation plus actual outcome
diagnostics. An explicit observer-pause counterfactual proves this fixture premise,
not the cause of an earlier failure whose actual return was not retained. No provider
default, production stop/cleanup semantics or qualification ceiling changes.

V11 bounded lifecycle proof must read the recorded action from the current Resume
DTO's direct `next_action`, while full readers expose the same fact through
`answers.facts`. Validate the emitted proof before labelling the lifecycle step
passed so malformed evidence remains a structured failed leaf with timing evidence.
Couple actual Rust CLI/MCP/full-reader returns and independent canonical Checkpoints
to this portable projection; missing/omitted facts, foreign quotation/revision/Source
and a decoy full-reader copy must not pass. Retained original CLI returns permit a
pure diagnostic replay, never a retroactive V11 pass or new external execution.
