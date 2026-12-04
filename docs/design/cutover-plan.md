# Volicord 전환 이후 운영과 최종 수용

이 문서는 루트 워크스페이스 전환 이후의 제품 경계와 최종 수용 조건을 소유한다.
제품 요구사항은 [제품 헌장](product-charter.md)과
[제품 결정 등록부](open-decisions.md)를 따른다. 검증 범위와 실행 방법은
[수용 시나리오](acceptance-scenarios.md), [검증 계획](validation-plan.md)과
[검증 안내](../../validation/README.md)에 있다.

## 제품 및 데이터 경계

Volicord의 Cargo 워크스페이스와 설치 진입점은 저장소 루트에 있다.
공식 실행 파일은 `volicord`, `volicord-mcp`, `volicord-viewer`다.
Linux 설치는 현재 Runtime Home을 초기화하고, 재설치는 해당 Runtime의
데이터를 보존한다. 이전 서비스의 Runtime, 스키마, ID와 데이터는 별도
범위다. 현재 제품은 그 서비스에 대한 감지, 읽기, 변환, 백업·내보내기,
호환 별칭 또는 병행 실행을 제공하지 않는다. 일반 파일 수정은 사용자가
권한을 부여한 기존 도구로 진행하며, 열거된 고위험 효과는 Guarded 계약을 따른다.

제품 코드, 공개 명령, 설치 파일과 현재 사용자 문서는 루트 워크스페이스의
동작을 설명한다. 이전 서비스의 코드와 자산 분류, 전환 단계별 계획은 Git
이력에 보존한다. 전환 당시 문서는 `177bcebdf`의 이 파일과
`docs/design/legacy-asset-inventory.md`에서 확인할 수 있다.

보존된 검증 결과는 당시 커밋, 정확한 아카이브 바이트와 기록된 경로에 연결된다.
승인 기록의 경로는 그 기록에 포함된 Git 증명으로 검증한다. 후속 검증은
새 결과로 보존하며 원본이나 당시 판단을 다시 쓰지 않는다.

## 기술 검증과 실제 사용

루트에서 정확한 후보를 빌드·테스트·패키징한다. 깨끗한 Runtime Home에서
Linux 설치와 Codex 연동을 검증하고 공식 픽스처와 보존된 게이트 아카이브의
후보 일치를 확인한다. 현재 사용자 문서와 공개 인터페이스에서 폐기된
제품 진입점이 제공되지 않는지 확인한다. 구형 진입점의 거부와 이전 Runtime
데이터가 보존되는지 확인하는 부재 검증을 유지한다.

자연스러운 사용 검증의 지원 대상은 Volicord, 실제 source/test/config를
다루는 소규모 단일 언어 애플리케이션, 세 언어 이상의 중규모 polyglot
저장소다. 공식 기술 검증은 지원되는 구조 분석 언어와 그 밖의 언어에
대한 제한 표시도 확인한다. 공개 캠페인 구성은
`validation/dogfood/evaluation.json`의 운영 계약에서 정한다.

<!-- phase8-public-campaign-contract:start -->
| Public campaign field | Current requirement |
| --- | --- |
| `repository_journeys` | `3` |
| `work_items` | `5` |
| `work_slots_by_repository` | `volicord=A/B/C, small-python=A, polyglot-medium=A` |
| `fresh_resume_pairs` | `3` |
| `fresh_sessions` | `8` |
| `frozen_works_before_activation` | `5` |
| `frozen_task_artifacts_before_activation` | `8` |
| `complete_batch_raw_rollouts` | `8` |
<!-- phase8-public-campaign-contract:end -->

통과 조건은 `acceptance-scenarios.md`의 최종 통과 조건과 일치한다.
Automated Dogfood passage alone is not replacement passage: the current
qualitative review is evidence for a later final-policy decision; an absent or
incomplete review leaves replacement pending. Immutable evidence collection, machine findings,
qualitative review and final qualification policy are distinct layers. Semantic
uncertainty is unresolved evidence for review; a confirmed hard evidence-integrity
violation cannot be overridden. Collection and evaluation alone do not qualify a
candidate. The technical gate remains separate. The common agent/human review
contract is maintained in `qualitative-review.md`; final replacement policy remains
outside that contract, and no agent review grants Phase 9 authority.
Dogfood passage uses ordinary frozen tasks without a pre-execution semantic
profile. Post-hoc review judges actual Questions, Decisions, Learning,
grounding, interruption, documents and recovery; an opportunity that did not
occur may be recorded as `not_observed` under criterion policy. Three
journeys own separate Project, workspace and Runtime Home identities.
Volicord retains A/Resume A/B/C in one Project with three distinct Works.
Exact technical gate verification, immutable evidence integrity, required
direct-human observations and explicit Phase 9 approval remain independent.
A changed Product candidate requires a fresh 3/5/3/8 campaign. Task selection
covers learning/collaborative, decision-rich, routine, exploratory and cross-stack
intents using the mapping owned by the validation plan; frozen metadata specifies
selection purpose rather than semantic answers or interaction counts.

## 회귀 검증 항목

### 설치와 운영

- Linux clean install과 uninstall/reinstall
- Codex connection과 health
- stable Project ID와 clone binding
- 새 Runtime Home과 schema의 독립성
- long-running process termination과 exit result 보존

### Canonical Context

- Project, Source, Question, Decision, Context Item와 Checkpoint
- restart와 crash recovery
- correction, revision, supersession와 deletion
- portable export/import
- divergent bundle conflict handling
- Derived State 삭제 후 canonical read

### Repository Intelligence

- 모든 text fixture inventory
- Java structural
- Python structural
- JavaScript structural
- TypeScript structural
- C structural
- C++ structural
- Rust structural
- 최소 세 ecosystem semantic
- polyglot capability와 coverage
- realistic multi-file small-application work의 analysis usefulness
- realistic medium-polyglot cross-component/flow comprehension
- unsupported language agent-assisted fallback
- provider unavailable local-only mode
- partial parser failure와 degradation
- derived index corruption과 rebuild

### Inquiry와 작업

- staged Question frontier와 pause/resume
- 현재 host의 한 번의 user answer로 Decision 기록
- already answered Question 반복 방지
- fact research before asking
- ordinary work와 source-linked Checkpoint
- unrelated dirty change 분리
- verification, user review와 acceptance의 독립 상태
- Decision reuse와 revisit trigger
- explicit/hidden user-owned Decision discovery와 no-question/research/delegation/prototype/defer qualification
- hidden task semantic non-disclosure와 unavoidable-outcome counterfactual independent review
- frozen Work/task bytes, run-sheet topology와 operator-controlled repository/hook trust

### Recall, UI와 documents

- first project-scoped bounded Recall
- user-visible Recall basis와 omissions
- Viewer Overview에서 Project Understanding을 읽고 CLI/MCP에서 기록을 inspect/correct/supersede/forget
- completed/current/remaining work, next step, Decision rationale, affected code와
      component/architecture/flow
- verified fact/generated interpretation distinction와 relation-grounded diagrams
- Project & Architecture Guide
- Decision Report
- Implementation Plan
- Handoff / Resume Document
- Markdown와 self-contained HTML
- source snapshot, capability coverage와 known gaps metadata
- Korean/English fixed UI와 unrestricted requested-language content
- requested-language actual body realization 또는 explicit unavailable/degraded result
- task-oriented/repository-relative CLI, human-readable default와 ordinary UUID-free use

### Risk와 신뢰

- background semantic provider Project opt-in
- source transmission scope visibility
- 별도 source-transmission authorization으로 production provider real success
- Guarded high-risk effect confirmation
- ordinary action non-blocking
- cooperative guarantee의 정직한 표현
- no hidden user Decision inference

### 실제 사용

- Volicord dogfood journey
- small single-language application journey
- medium polyglot repository journey
- failure recovery rehearsal
- 사용자가 raw protocol 없이 Project를 이해하고 판단·재개할 수 있음
- required campaign `interaction_coverage_adequacy` and explicit learning-intent recognition review
- 모든 qualifying Work의 fact/interpretation, analysis/polyglot, Viewer, documents,
      Question necessity·Decision comprehension와 interruption-cost common qualitative review
- 세 repository class별 일곱 CLI usability criterion의 candidate-bound common qualitative review
- Volicord journey raw/checkpoint/final-bundle의 one-Project/three-Work continuity evidence
- `en`/`ko` live Viewer accessibility와 browser input/resulting-paint direct human observation
- final gate의 warning-clean clippy

## 새 캠페인과 Phase 9 승인

### Naturalistic qualification authority

The current Phase 8 qualification combines exact-candidate technical
capsule/archive verification, immutable evidence and deterministic 3/5/3/8
topology, hard machine findings, recorded post-hoc agent/human judgments and
required direct-human observations. Semantic disagreement remains review
evidence; unresolved high-impact authority or recovery findings may require
targeted human resolution. `not_observed` is distinct from satisfied,
violated, insufficient and structurally not applicable. Genuinely optional
opportunities outside required workload-intent coverage may be not-observed. Explicit
learning/collaboration needs review of participation recognition and meaningful-fork
absence, evidence insufficiency or failure; absent Learning cannot silently skip review.
Required `interaction_coverage_adequacy` consumes actual raw interactions, workload
intents, diagnostics, source authority and independent agent review. Satisfaction may
qualify; insufficient coverage leaves qualification unresolved rather than Product
failure; substantive observed interaction violation blocks. Required coverage cannot
be not-observed or inapplicable. No fixed Question/Learning counts apply.
The candidate's actual Learning participation, if active, is reviewed for
fork value, alternatives/trade-offs, chronology, fidelity and interruption.
Hard evidence failures cannot be overridden by review prose.

Collection observes target Git state without changing it. Zero or multiple
commits, dirty carryover across Works and later combined commits remain valid
observations; Work identity is independent of Git history. Task/repository Git
policy is assessed post-hoc, with Git observations advisory and exact evidence
integrity still hard. The immutable attestation binds known baseline/session/final
HEADs, patches, tracked content and nonignored untracked hashes. The Product
candidate remains clean and exact-HEAD-bound. Target dirtiness does not block
collection or establish Product failure, actor attribution or verification. Qualification leaves `phase_9_ready = false`; only an explicit
`approve-phase-9` operator action over a qualified result can open Phase 9.
The approved result needs a verified durable result lineage. Historical
failed captures remain diagnostic and cannot qualify a changed candidate.

새 캠페인을 시작할 때는 [캠페인 준비 안내](../../validation/dogfood/campaign-readiness.md)를
따른다. 후보가 달라지면 새 캠페인에 필요한 근거를 다시 확인하고, 보존된
승인·기술 검증 결과는 각각 그 기록의 대상 후보에만 적용한다.

기술 준비 상태는 같은 게이트 실행에서 완료된 제품 기반 Dogfood rehearsal과
정리 결과, 별도로 승인된 외부 검증 단계, 독립 아카이브 검증을 요구한다.
Rehearsal은 근거의 수집과 검증을 확인한다. 자연스러운 실제 사용에 대한
평가와 직접 사용자 관찰은 별도로 확보한다.

Linux 설치본은 Viewer에 로컬 그래프 엔진을 포함한다. 실행 파일과 함께
설치된 엔진 및 Viewer의 해시 매니페스트와 라이선스는
[설치 문서](../linux-codex-setup.md)에서 확인할 수 있다.
