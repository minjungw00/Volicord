# 재구축 제품 결정 등록부

- 상태: 필수 제품 결정 완료
- 목적: 확정된 제품 선택, 적용 범위와 재검토 조건을 하나의 기준선으로 보존
- 미해결 필수 제품 질문: 없음
- 기술 검증: `validation-plan.md`가 소유
- 원칙: 기술 실험이 어렵다는 이유로 accepted product contract를 조용히 축소하지 않음

파일명은 재구축 첫 커밋과 작업 경로의 연속성을 위해 유지한다. 현재 문서는 미해결 질문 목록이 아니라 accepted decision register다.

## 1. 상태 값

| 상태 | 의미 |
|---|---|
| `accepted` | 사용자가 선택했고 현재 제품 기준선에 반영됨 |
| `delegated` | 제품 경계를 유지하는 구현 선택을 담당자에게 위임 |
| `deferred` | 영향과 재검토 시점을 알고 의도적으로 미룸 |
| `out_of_scope` | 현재 제품 범위 밖으로 제외 |
| `superseded` | 후속 결정이 대체함 |

기술 연구와 prototype의 진행 상태는 이 표의 제품 결정 상태와 섞지 않는다. 검증 결과는 `validation-plan.md`와 각 검증 보고서에 기록한다.

## 2. 상위 제품 선택

| ID | 상태 | 선택 | 현재 의미 |
|---|---|---|---|
| D1 | accepted | 별도 재설계 후 replacement gate 통과 시 기존 구현 제거 | 실제 산출물에 제품 세대 분기나 임시 재구축 명칭을 남기지 않음 |
| D2 | accepted | 한 명의 프로젝트 소유자와 여러 에이전트·세션 | 팀 권한보다 source와 session provenance를 우선 구현 |
| D3 | accepted | 사용자 소유 portable canonical context | cloud 강제 없이 다른 clone·컴퓨터에서 복구 가능해야 함 |
| D4 | accepted | Project, Source, Question, Decision, Context Item, Checkpoint | Task lifecycle 대신 프로젝트 맥락과 판단을 중심으로 함 |
| D5 | accepted | Canonical, Candidate, Derived 세 계층 | 자동 관찰 편의와 장기 기억의 신뢰 경계를 분리 |
| D6 | accepted | material decision을 필요한 만큼 단계적으로 질문 | 제품·설계·구현 관점을 모두 포함하되 확인 가능한 사실은 조사 |
| D7 | accepted | Question에 연결된 현재 host 답변을 사용자 판단으로 인정 | 고위험 effect만 더 강한 confirmation 사용 |
| D8 | accepted | Continuity 기본, 위험 행동에 선택적 Guarded 정책 | 기존 workflow 전체를 선택 profile로 보존하지 않음 |
| D9 | accepted | 작업·검증·사용자 검토·수락 상태를 독립 표현 | final acceptance가 모든 완료의 필수 blocker가 아님 |
| D10 | accepted | 사용자와 에이전트가 같은 canonical basis로 Recall | 역할별 표현은 달라도 source와 freshness는 같아야 함 |
| D11 | accepted | repository-wide 코드 이해와 문서 출력을 일급 기능으로 제공 | Repository Intelligence를 Canonical Context Kernel과 분리 |
| D12 | accepted | 첫 결과물부터 실제 설치·분석·판단·재개에 사용 가능해야 함 | 데모용 API slice가 아니라 교체 가능한 제품 gate를 사용 |
| D13 | accepted | engineering choice의 authority와 learning value를 독립 평가 | explicit learning participation에서만 agent-owned learning-worthy choice를 pre-work deliberation으로 제시 |

## 3. 결정 기록 형식

후속 제품 질문이 실제로 발생하면 다음 구조를 사용한다.

```text
ID
Status
Question
Why this matters now
Established facts
Options
Recommendation
Trade-offs and uncertainty
User choice or delegated action
User rationale
Scope and consequences
What this unlocks
What remains open
Revisit trigger
Sources
```

답변되지 않은 질문은 Decision으로 저장하지 않는다. 질문 branch는 결정, 위임, 조사, prototype, 보류, 범위 제외 또는 supersession 중 하나로 terminal 상태가 되어야 한다.

## 4. Q1 — Inquiry 시작, 진행과 종료

- 상태: `accepted`
- 결정:
  - 사용자는 언제든 deep inquiry를 명시적으로 시작할 수 있다.
  - 에이전트는 material uncertainty가 있을 때 inquiry를 제안할 수 있다.
  - 되돌리기 어렵거나 장기 영향이 큰 판단이 실제 작업을 막을 때만 자동 시작할 수 있다.
  - 한 라운드에는 현재 dependency frontier의 서로 독립적인 질문만 묶는다.
  - 추천안 일괄 채택, branch 위임, 조사, prototype, 보류와 pause/resume를 지원한다.
  - 질문 수와 라운드 수에는 고정 상한을 두지 않는다.
  - 모든 material branch가 terminal 상태이고 미해결 prerequisite가 없으면 inquiry를 종료한다.
- terminal branch:
  - `decided`
  - `delegated`
  - `resolved_by_research`
  - `requires_prototype`
  - `deferred`
  - `out_of_scope`
  - `superseded`
- 적용 범위: 제품, architecture, data, API, security, privacy, implementation strategy, maintenance와 user experience 판단
- 재검토 조건:
  - 실제 사용에서 질문 관련성이 낮거나 불필요한 중단이 반복됨
  - material branch를 놓쳐 구현 후 중대한 재작업이 반복됨
  - host가 required interaction을 표현할 수 없음
- 검증 참조: `validation-plan.md` V05, `acceptance-scenarios.md` F

## 5. Q2 — 다중 언어 Repository Intelligence 계약

- 상태: `accepted`
- 결정:
  - Volicord 구현 언어는 Rust다.
  - 사용자 자연어에는 allowlist를 두지 않는다.
  - 분석 대상 저장소의 프로그래밍 언어를 하나로 제한하지 않는다.
  - 저장소·언어별 지원을 이진 값이 아니라 capability profile로 표현한다.
- capability:
  - `inventory`: 파일, 언어, manifest, config, 문서와 Git 경계
  - `agent_assisted`: source-grounded 설명, 질의응답과 architecture 해석
  - `structural`: parser가 확인한 entity, range와 구문 관계
  - `semantic`: definition, reference, type와 implementation 관계
  - `ecosystem`: build, package, workspace와 toolchain 문맥
- 공통 계약:
  - 모든 텍스트 기반 저장소는 `inventory`를 제공한다.
  - Codex와 연결된 첫 공식 환경에서 모델이 해석할 수 있는 source에는 `agent_assisted`를 제공한다.
  - 구조적으로 검증되지 않은 설명은 agent interpretation으로 표시한다.
  - capability availability, coverage, unsupported, failed와 degradation reason을 표시한다.
- 첫 구조 분석 최소 언어:
  - Java
  - Python
  - JavaScript
  - TypeScript
  - C
  - C++
  - Rust
- 첫 ecosystem profile:
  - Java: Maven, Gradle
  - Python: 일반 package, `pyproject.toml`
  - JavaScript·TypeScript: Node, `package.json`, `tsconfig`, 일반 monorepo
  - C·C++: CMake 또는 `compile_commands.json`
  - Rust: Cargo package와 workspace
- 공통 보조 형식:
  - Markdown, JSON, YAML, TOML, XML, shell script와 Git metadata
- 첫 replacement gate:
  - 위 언어 전체에서 `structural` capability
  - 위 생태계 중 최소 세 곳에서 `semantic` capability
  - polyglot repository에서 언어별 coverage와 cross-component 설명
- 위임:
  - parser framework, semantic protocol, language server, compiler/indexer와 첫 세 semantic ecosystem 선택은 검증 결과에 따라 구현 담당자가 결정한다.
- 금지:
  - Rust dogfood를 제품 언어 제한으로 바꿈
  - agent explanation을 구조적 사실로 저장
  - analyzer가 없다는 이유로 repository 등록·Decision·Checkpoint·Recall 전체를 거부
  - “전체 코드 이해”를 완전한 정적·동적 의미 보증으로 표현
- 재검토 조건:
  - 동일한 공통 모델이 초기 언어들에서 실용적인 coverage를 제공하지 못함
  - 구조 분석 비용이 기본 사용을 막음
  - 특정 언어 capability의 신뢰도가 source-grounded 설명에 불충분함
- 검증 참조: `validation-plan.md` V01, V02, `acceptance-scenarios.md` B–E

## 6. Q3 — LLM과 개인정보 경계

- 상태: `accepted`
- 결정:
  - 구조 분석과 Canonical Context 처리는 로컬에서 수행한다.
  - semantic provider 없이도 inventory, 가능한 structural analysis, Decision, Checkpoint와 Recall이 동작한다.
  - 현재 host에서 사용자가 요청한 interactive explanation은 host가 이미 가진 source 접근 범위 안에서 수행할 수 있다.
  - background 또는 batch semantic analysis와 외부 provider 전송은 Project 단위 opt-in이며 기본값은 꺼짐이다.
  - provider, model, 전달 source 범위, exclude와 secret 정책을 사용자에게 표시한다.
  - raw source body는 portable bundle에 기본 포함하지 않는다.
  - 사용자는 semantic annotation과 cache를 삭제할 수 있다.
- annotation provenance:
  - provider
  - model
  - source snapshot
  - included source refs
  - generated_at
  - uncertainty
  - stale state
- 재검토 조건:
  - host access와 background transmission을 기술적으로 구분할 수 없음
  - secret 또는 exclude 정책이 실제 repository에서 신뢰할 수 없음
  - local-only mode가 핵심 사용 흐름을 수행하지 못함
- 검증 참조: `validation-plan.md` V07, `acceptance-scenarios.md` Q

## 7. Q4 — 사용자 표면과 학습

- 상태: `accepted`
- 결정:
  - Agent conversation: Inquiry, Decision, Recall, 현재 작업과 코드 설명
  - Local viewer: Overview / Repository explanation / Work의 설명 읽기와 맥락 있는 Decision·정확한 Source 확인. 이전 Viewer 관리·검사·문서 preview 위치는 2026-10-20 [D-28–33](reader-experience-design.md)으로 superseded; CLI/MCP/Operations 기능과 권한은 유지
  - CLI: init, bind, health, analyze, export/import, repair, reindex, privacy 설정과 고위험 fallback
  - MCP: recall, explain/search, request decision, checkpoint, analyze와 document의 고수준 기능
  - viewer가 없어도 agent conversation과 CLI로 핵심 record를 읽고 수정할 수 있다.
  - 저수준 record CRUD를 수십 개 MCP 도구로 노출하지 않는다.
- 학습:
  - 설명 깊이는 `overview`, `working`, `deep`을 제공한다.
  - 개념 설명을 code entity, Source와 Decision에 연결한다.
  - 사용자 숙련도를 조용히 추론해 영구 profile로 저장하지 않는다.
  - 사용자가 명시적으로 저장한 설명 선호만 Context Item으로 보존한다.
- locale:
  - 첫 bundled UI locale은 한국어와 영어다.
  - 사용자 생성 콘텐츠와 대화에는 인위적인 자연어 allowlist를 두지 않는다.
- 재검토 조건:
  - viewer가 첫 실사용을 지연시키지만 chat/CLI만으로 memory control을 충분히 제공할 수 있음이 입증됨
  - MCP surface가 agent 사용성을 방해하거나 기능 중복을 만듦
- 검증 참조: `acceptance-scenarios.md` A, N

## 8. Q5 — 첫 문서 출력 계약

- 상태: `accepted`
- 첫 필수 문서:
  - Project & Architecture Guide
  - Decision Report
  - Implementation Plan
  - Handoff / Resume Document
- 형식:
  - Markdown: portable 기본 export
  - self-contained HTML: preview와 공유 export
  - PDF와 DOCX: 첫 필수 범위 밖
- 저장:
  - Product Repository에 자동 쓰지 않는다.
  - 사용자가 대상 경로를 명시한 경우에만 저장한다.
  - generated document는 자동 canonical truth가 아니다.
  - 사용자 편집본은 review/import 후 Source 또는 Context로 명시적으로 채택한다.
- 필수 metadata:
  - Project와 source snapshot
  - included Decisions
  - capability와 analysis coverage
  - excluded, unsupported와 failed 영역
  - known gaps와 uncertainty
  - generator identity와 generated_at
- 재검토 조건:
  - 네 문서로 실제 handoff와 설계 판단을 충분히 표현하지 못함
  - Markdown/HTML이 필요한 portability 또는 accessibility를 충족하지 못함
- 검증 참조: `validation-plan.md` V06, `acceptance-scenarios.md` N

## 9. Q6 — Project identity, portable bundle과 충돌

- 상태: `accepted`
- 결정:
  - Project ID는 repository 경로나 remote URL만으로 추론하지 않고 초기화 시 생성한다.
  - Product Repository에 tracked marker를 자동 생성하지 않는다.
  - 다른 clone은 bundle import 후 명시적으로 Project에 bind한다.
  - source가 없어도 canonical context를 읽을 수 있고 code relation은 `unavailable`로 표시한다.
  - 독립적인 새 record는 안전한 경우 자동 병합할 수 있다.
  - 같은 Question, Decision 또는 Context의 의미 변경은 three-way 비교 후 사용자 선택·병합·branch가 필요하다.
  - 삭제와 수정, 상충하는 Decision은 조용히 병합하지 않는다.
- bundle 기본 포함:
  - Project identity
  - Source manifest
  - Question
  - Decision
  - Context Item
  - Checkpoint
  - revision, supersession과 tombstone metadata
- bundle 기본 제외:
  - embedding과 full-text index
  - parser cache와 graph layout
  - raw tool traffic와 전체 chat transcript
  - 전체 source copy
  - temporary Candidate
- 재검토 조건:
  - record-level three-way model이 실제 divergence를 표현하지 못함
  - stable Project ID와 clone binding이 일반 Git workflow를 방해함
- 검증 참조: `validation-plan.md` V03, V04, `acceptance-scenarios.md` J

## 10. Q7 — 수정, supersession과 삭제

- 상태: `accepted`
- 결정:
  - 오탈자, 표현과 형식의 비의미적 보정은 revision이다.
  - 사용자 판단의 의미 또는 선택 변경은 새 Decision의 supersession이다.
  - 객관적 source 충돌은 조용히 덮어쓰지 않고 `contradicted` 또는 `review_due`로 표시한다.
  - 사용자는 canonical record와 semantic annotation을 삭제할 수 있다.
  - 개인정보 삭제는 immutable audit보다 우선한다.
  - 삭제 원문을 별도 immutable log에 남기지 않는다.
  - 필요한 경우 원문이나 복구 가능한 hash가 없는 최소 tombstone만 유지한다.
  - 자동 분석은 사용자 correction을 조용히 덮어쓰지 않는다.
- 재검토 조건:
  - tombstone 없이 referential integrity를 유지할 수 없음
  - export된 bundle 간 삭제 전파가 개인정보 요구를 충족하지 못함
- 검증 참조: `validation-plan.md` V03, V04, `acceptance-scenarios.md` K

## 11. Q8-A — 첫 공식 환경

- 상태: `accepted`
- 결정:
  - OS: Linux
  - agent host: Codex
  - 구현 언어: Rust
  - Repository Intelligence: Q2 capability contract
  - local-only structural mode 필수
  - CLI, MCP와 최소 local viewer 포함
- 지원 표현:
  - 다른 OS와 host에서 우연히 동작하더라도 acceptance를 통과하기 전 공식 지원으로 표시하지 않는다.
- replacement journey:

```text
clean install
→ Project init and clone binding
→ repository inventory and analysis
→ source-grounded explanation
→ staged inquiry and user Decision
→ ordinary work and Checkpoint
→ process restart and new-session Recall
→ bundle export/import to another clone
→ memory correction and deletion
→ document output
→ degraded failure recovery
```

- 재검토 조건:
  - 실제 dogfood 환경이 Linux/Codex와 다름
  - Codex host contract가 필수 Decision 또는 Recall provenance를 제공하지 못함
- 검증 참조: `validation-plan.md` V08, `acceptance-scenarios.md` A, O

## 12. Q8-B — 기존 구현과 데이터

- 상태: `accepted`
- 선택 결과: 기존 구현과 데이터는 새 제품의 범위 밖인 별도 서비스로 취급
- 포함하지 않음:
  - legacy Runtime Home 감지 또는 읽기
  - 자동·수동 migration과 importer
  - historical export
  - legacy backup 안내
  - 기존 ID, API, command와 schema compatibility
  - dual-read, dual-write와 동시 runtime 제공
  - 기존 Task, UserAction, Run, Evidence 또는 continuity record 변환
  - migration, compatibility와 legacy rollback 제품 테스트
- 개발 경계:
  - 기존 Runtime Home과 새 Runtime Home을 물리적으로 분리한다.
  - 새 구현은 legacy path를 테스트 fixture나 입력으로 사용하지 않는다.
  - 교체 후 clean initialization만 지원한다.
- 역사 보존:
  - 기존 source와 문서는 Git history 또는 tag에 남을 수 있다.
  - 이는 제품 지원, migration 또는 rollback path를 뜻하지 않는다.
- 재검토 조건:
  - 없음. 이 범위를 다시 열려면 별도의 새로운 사용자 요구와 제품 판단이 필요하다.
- 검증 참조: `cutover-plan.md`, `acceptance-scenarios.md` P

## 13. Q9 — Recall 자동 실행과 사용자 가시성

- 상태: `accepted`
- 결정:
  - 새 agent session의 첫 project-scoped 요청에서 bounded, read-only Recall을 자동 수행한다.
  - 단순 인사나 프로젝트와 무관한 대화에는 수행하지 않는다.
  - Recall은 Canonical Context를 변경하지 않는다.
  - 사용자는 어떤 Decision, Checkpoint와 Source가 사용됐는지 확인할 수 있다.
  - 매번 전체 brief를 강제로 표시하지 않되 사용 사실, 핵심 항목과 펼쳐볼 경로를 제공한다.
  - user와 agent projection은 깊이가 달라도 record identity, source, freshness, uncertainty, supersession과 omission 상태가 같다.
- 출력:
  - goal과 why
  - active Decisions와 rationale
  - current state와 recent Checkpoint
  - open Questions
  - risks, assumptions와 known limits
  - next meaningful step
  - source, capability, freshness와 omitted count
- 재검토 조건:
  - 자동 Recall이 unrelated context를 반복 주입함
  - bounded selection이 중요한 판단을 지속적으로 누락함
- 검증 참조: `validation-plan.md` V09, `acceptance-scenarios.md` I

## 14. Q10 — Candidate 수집과 Canonical 승격

- 상태: `accepted`
- 결정:
  - 최소 구조화 관찰만 Candidate로 자동 수집한다.
  - Candidate는 로컬에 저장하고 사용자가 수집을 끌 수 있다.
  - Candidate의 존재, 종류와 보존 상태를 사용자가 확인할 수 있다.
  - 정보 종류별 승격 권한을 다르게 적용한다.
- 승격:
  - 명시적 사용자 답변 → Decision
  - 사용자 목표·제약·선호 → user turn Source가 있는 Context Item 가능
  - 파일·Git·명령의 직접 관찰 → source와 agent provenance가 있는 fact 가능
  - 의미 있는 작업 결과 → Q11 조건을 충족한 Checkpoint 가능
  - agent recommendation → 사용자 choice와 분리된 record
  - agent hypothesis → Candidate 또는 Semantic Annotation
  - Question candidate → materiality 검토 후 open Question
- 기본 비수집:
  - 전체 prompt
  - 전체 tool argument
  - source body 전체
  - 모든 stdout·stderr의 무제한 장기 보존
- 재검토 조건:
  - 최소 Candidate만으로 crash/session 종료 후 의미 있는 Checkpoint를 복구할 수 없음
  - Candidate retention이 개인정보 또는 저장 비용을 과도하게 만듦
- 검증 참조: `validation-plan.md` V03, V09, `acceptance-scenarios.md` G, H

## 15. Q11 — Checkpoint 생성 정책

- 상태: `accepted`
- 결정:
  - agent는 의미 있는 작업 완료, 일시 중지 또는 handoff 경계에서 source-grounded Checkpoint를 canonical로 기록할 수 있다.
  - 사용자 review를 모든 Checkpoint의 선행 조건으로 요구하지 않는다.
  - source와 작업 경계를 충분히 확인하지 못하면 Candidate로 남긴다.
- canonical 조건:
  - 의미 있는 코드·문서 변경 또는 명시적 pause/handoff
  - 실제 changed source 또는 path basis
  - 수행한 verification과 결과
  - 적용한 Decision 또는 작업 이유
  - known limits, non-goals와 next step
  - 기존 unrelated dirty change의 분리
- canonical로 만들지 않음:
  - 단순 상태 조회
  - 변경과 새로운 판단이 없는 설명
  - source 없는 추측 요약
  - 확인되지 않은 session-end 자동 요약
- 독립 상태:
  - work state
  - automated verification
  - user review
  - user acceptance
- 재검토 조건:
  - 자동 canonical Checkpoint의 오류율이 높음
  - 사용자에게 의미 있는 작업 경계를 안정적으로 감지하지 못함
- 검증 참조: `validation-plan.md` V09, `acceptance-scenarios.md` H

## 16. Q12 — Guarded effect와 confirmation

- 상태: `accepted`
- 결정: 열거된 고위험 effect에만 action-scoped confirmation을 요구
- 초기 범주:
  - 파괴적 파일·데이터 삭제
  - irreversible 또는 대규모 migration
  - 외부 배포와 공개 게시
  - 결제 또는 지속적인 비용 발생
  - secret·credential 접근이나 변경
  - 개인정보 또는 source code의 외부 전송
  - 외부 시스템에 메시지·이메일·issue를 보내는 행위
  - production 데이터 변경
  - 권한·인증·보안 설정 변경
- confirmation 필드:
  - exact action
  - target
  - expected effect
  - risk
  - scope
  - expiration
  - user response source
- 경로:
  - 가능한 경우 현재 host의 명시적 confirmation
  - host가 지원하지 않으면 exact request-scoped local confirmation 또는 CLI fallback; Viewer 주 탐색에 관리 화면을 추가하지 않음
- 제외:
  - 일반 코드 수정
  - 로컬 테스트
  - 로컬 repository inventory와 structural analysis
  - 기존 workflow식 ordinary-write admission
- 보증 표현:
  - cooperative confirmation이며 OS sandbox 또는 보안 enforcement가 아님
- 재검토 조건:
  - 실제 effect taxonomy가 중요한 위험을 누락하거나 과도하게 중단시킴
- 검증 참조: `acceptance-scenarios.md` M

## 17. Q13 — 과거 Decision의 재사용과 재질문

- 상태: `accepted`
- 결정:
  - 동일한 Project, 적용 범위와 전제가 유지되고 충돌이 없으면 active Decision을 재사용한다.
  - 사용자 선호는 추천을 조정할 수 있지만 새로운 material Decision을 자동 생성하지 않는다.
- Decision applicability:
  - Project
  - path, component 또는 work context
  - assumptions
  - source basis
  - revisit triggers
  - supersedes와 superseded_by
- 재질문 조건:
  - 사용자가 재검토 요청
  - 적용 범위 변경
  - 전제 또는 source 변경
  - revisit trigger 충족
  - 코드·Context와 Decision 충돌
  - 후속 상충 Decision
  - 실제 결과가 중요한 예상과 다름
- 재질문하지 않음:
  - 동일한 적용 범위와 전제
  - active Decision이며 충돌 없음
  - 이미 선택된 방향의 직접적인 구현 세부사항
- 재검토 조건:
  - applicability가 지나치게 좁아 반복 질문을 막지 못함
  - applicability가 지나치게 넓어 다른 context에 결정을 잘못 적용함
- 검증 참조: `acceptance-scenarios.md` I, L

## 18. Q14 — Engineering Choice Discovery와 learning participation

- 상태: `accepted`
- 결정:
  - Goal과 pre-work repository evidence에서 meaningful engineering fork를 authority 판정 전에
    stable Session Candidate identity로 발견한다.
  - Discovery는 credible alternatives, technical consequences, affected scope, Source/research
    basis, bounded effect category, independent/coupled relation과 additional evidence need를
    보존한다.
  - Broad Goal은 subordinate externally observable 또는 durable outcome의 authority가 아니다.
    다른 credible implementation이 API/failure/compatibility/persistence/privacy/security/
    user-visible/operational/support outcome을 바꾸는 counterfactual에서 exact authority를 찾지
    못하면 settled로 닫지 않는다.
  - Effect category와 implementation multiplicity만으로 user ownership을 결정하지 않는다.
  - Authority와 learning value는 독립 axis다. User-owned outcome은 learning participation과
    무관하게 Question/Decision을 사용하고, agent-owned choice는 user-owned로 재분류하지 않는다.
  - Learning participation은 current bounded work/session의 explicit on/inactive state만 먼저
    제공한다. Proficiency, behavior, conversation style와 explanation depth에서 추론하지 않는다.
  - Normal mode는 기존 autonomy를 유지한다. Explicit participation에서만 agent-owned,
    deliberation-worthy choice가 affected work 전 Learning Deliberation을 요구한다.
  - User는 선택, evidence/prototype 요청, agent delegation, skip 또는 reconsideration을 할 수
    있고 learning-only response는 canonical Decision을 만들지 않는다.
  - Structured agent feedback/recommendation은 user의 initial reasoning opportunity 뒤에만 온다.
- 재검토 조건:
  - routine detail interruption이 반복되거나 meaningful transferable choice가 계속 누락됨
  - explicit participation state가 bounded work/session을 신뢰성 있게 복구하지 못함
  - authority Question과 learning-only deliberation이 user-visible하게 혼동됨
- 검증 참조: `acceptance-scenarios.md` F, H, I, N; `validation-plan.md` V05, V09

## 19. 구현 담당자에게 위임된 선택

다음은 accepted product contract를 만족하는 범위에서 구현 담당자가 연구와 prototype 결과로 선택한다.

- parser framework와 언어별 grammar integration
- LSP, SCIP, compiler/indexer 또는 다른 semantic adapter 조합
- 첫 semantic capability 세 ecosystem
- Rust crate와 module 분리
- local database와 portable serialization의 정확한 기술
- ID 형식과 fingerprint 알고리즘
- graph layout과 viewer UI framework
- MCP request field와 wire representation
- full-text, embedding과 ranking 구현
- exact process supervision과 cache strategy

구현 선택은 다음을 바꿀 수 없다.

- 사용자 판단과 agent recommendation의 분리
- 다중 언어 capability contract
- user-owned portable canonical context
- local-only structural mode
- legacy 비호환과 clean initialization
- 일반 작업의 비차단
- source, coverage, freshness와 uncertainty의 가시성

## 20. 기술 검증이 Decision을 다시 여는 조건

기술 검증 실패는 자동으로 제품 계약을 축소하지 않는다. 다음 절차를 따른다.

1. 검증 보고서에 실패한 acceptance와 근거를 기록한다.
2. 다른 구현 접근 또는 범위 내 대안을 평가한다.
3. accepted contract를 현실적으로 만족할 수 없다는 근거가 충분할 때만 새로운 Question을 등록한다.
4. 사용자가 새로운 선택을 하기 전에는 기존 Decision 상태를 `accepted`로 유지한다.
5. 제품 범위를 바꾼 후속 Decision은 기존 Decision을 명시적으로 supersede한다.

## 21. 단계 완료 판정

다음이 모두 참이므로 제품 결정 단계는 완료다.

- Q1–Q14에 `open` 상태가 없다.
- 구현 언어, 사용자 자연어와 분석 대상 저장소 언어가 구분되어 있다.
- 다중 언어 capability와 첫 structural gate가 확정되어 있다.
- Linux와 Codex가 첫 공식 환경으로 확정되어 있다.
- legacy migration, detection, export와 compatibility가 범위에서 제거되어 있다.
- 검증이 필요한 항목은 `validation-plan.md`에 분리되어 있다.
- 남은 선택은 accepted contract를 만족하는 구현 세부사항으로 위임되어 있다.

## Reader evidence hierarchy follow-up — 2026-10-21

- Status: `accepted`; [Reader D-34–37 / AC-32–35](reader-experience-design.md) owns
  the exact outcomes and superseded presentation interpretation.
- User choice: prioritize meaningful technical-claim evidence, keep the expanded
  outline usable after scrolling, explain the repository as a system, and prevent
  publication/budget choices from quietly reducing explanation quality.
- Scope: presentation now; exact admission/Source authority stays intact. Future
  causal authoring/admission work and independent semantic/human acceptance remain
  pending, not inferred from browser success.
- Revisit trigger: source-first review demonstrates an assertive heading/lead lacks
  a precise body path, repository breadth is still task-sized, or current admission/
  budgets prevent a useful grounded explanation. Preserve originals and inspect
  the causal owner before proposing a contract change.

## Explanation format replacement — accepted 2026-10-29

- Status: `accepted` by the user's explicit request to replace v8 completely with
  v9 and republish/review the existing campaign.
- Scope: one exact-current explanation writer/decoder, including Repository,
  Work article and independent name/summary publications. Existing v8 is
  Unsupported before domain decoding. This knowingly supersedes preservation of
  supported v8 reading across this format change; it does not delete originals.
- Recover by explicit fresh prepare/compose/record from currently permitted
  original evidence, with new publication IDs. No conversion, dual decoder,
  same-ID rebinding, expiry renewal or recreation of unavailable bodies.
- The known preflight corpus contains seven public cases and eleven publication
  IDs including independent Work names/summaries. This is a bounded inventory,
  not a claim to enumerate all user data. Preserve original records/receipts and
  report any scope that cannot be republished from permitted evidence.
- Revisit if meaningful roles cannot be grounded within existing budgets or
  republication would require forbidden historical evidence recovery. Product
  history, reported checks, acceptance and possible illustrative A/B order remain
  unchanged. Publication creation is not a new Work execution.

## Spatial reading comparison and selection boundary — 2026-10-30

- 2026-11-27 current selection: the request to fix the observed default clipping
  follows direct comparison on the delivered Tree-sitter and pipx pages. Full
  horizontal orientation fits the available width on entry. Explicit reading
  at 75%, exact element navigation, and direct live scale remain available.
- 2026-11-13 prior selection: after opening the actual 390/1440 default-fit
  versus 75% comparison, the user selected “긴 도식은 기본 75%, 가로 맞춤 버튼
  유지”. Initial spatial entry therefore uses available-width fit bounded below
  by 75% and above by 100%. Explicit Fit width still shows the complete width,
  including below 75%; resize retains the selected entry mode. Direct percentage
  input controls the diagram camera within its existing 3–200% range, without
  changing browser zoom, geometry, admitted meaning or evidence identity.

- Process/entry change: authorized by the supplied request, “The user requires
  comparison and explicit selection before changing the default design.” The same
  request states, “A recommendation is not user approval.” The updated Reader entry
  contract permits directed movement with readable purpose/start/navigation; it
  supersedes only the blanket no-required-pan restriction.
- Shared Work/evidence-window presentation: **confirmed as the current reference**
  on 2026-11-04, with the exact user statement and scope recorded below.
  The 2026-11-05 clarification below selects CE1 for the representative Work.
  Unrelated A/B/C alternatives and implemented-Product acceptance remain separate.
- Concrete comparison: `rebuild/.local/spatial-reading-20261030/candidates-43/index.html`;
  manifest SHA-256 `b74b585e451994a0809fc01ac6b3437ba3af60e6ab3731da10c5aa328b82c5a6`.
  Its manifest gives every immutable candidate/file hash. `volicord-ko-{A,B,C}`
  compares concept-map geometry/navigation; `musicdeck-work-ko-{A,B,C}` compares
  closure geometry/navigation; `musicdeck-work-ko-{E0,E1}` compares editorial order
  on the same original geometry; `musicdeck-work-ko-CE1` is the proposed combined
  camera/editorial inspection. `musicdeck-ko-{A,B,C}` is the separately reserved
  browser-request-state transfer case, not another historical Work or new run.
- Scoped user feedback, verbatim: “E1에서 검증 카드는 접는 것이 좋아보입니다.”
  Clarification, verbatim: “제 의도는 검증 섹션의 명령 라벨을 접는 것이었습니다.”
  Package 12 incorrectly collapsed the entire verification section. Package 13
  corrects that interpretation: E1 and CE1 keep the section/narrative expanded and
  collapse each command-labelled execution entry independently. Native keyboard/
  pointer disclosure preserves every report and exact Source identity. Packages
  11/12 and observations remain preserved. This is a scoped candidate refinement,
  not a final layout/editorial selection, general policy or Product-default rollout.
- Further scoped feedback (2026-10-31), verbatim: “인용된 전체 코드 보기는 새 창을
  열기보다 접은 상태로 근거 창에서 한 번에 볼 수 있으면 좋겠습니다.” Package 15
  replaces the separate code-target link with an initially collapsed full-range
  disclosure inside the same evidence pane, across the comparison variants. Native
  disclosure keeps the selected claim/range fragment and exact return; one physical
  copy of each complete embedded range remains shared. Earlier packages stay intact.
  This changes local comparison presentation, not Source authority, admission,
  retention, final design selection or Product defaults.
- Further scoped feedback, verbatim: “본문에서 문단의 근거가 여러개일 때에도 문단
  아래에 근거 버튼을 하나만 두는 것이 좋아보입니다.” “도식은 처음에 전체 내용이
  보이도록 표시하는 것이 좋아보입니다. 100%일 때 도식의 내용이 너무 크게 보이는
  것 같기도 합니다.” “무엇을 확인했다고 보고했나, 호출 연결과 원래 기록의 근거,
  기록의 흐름은 원래 지시나 전체 근거와 같이 작업 내용을 설명하지 않는 객관적
  사실 보고입니다. 이런 내용들을 마치 설명인 것처럼 배치하지 않는 것이
  좋아보입니다.” “본문에서 소제목의 인덱스가 모든 섹션에 01로 표기되는 것으로
  보입니다.”
- The user proposed three groups: title/lead, basic facts, explanation, next step;
  verification report and explanation limits; original instructions, full evidence
  (editorial/summary support, evidence index and other provenance), verification
  originals. After review they authorized implementation on 2026-11-03, verbatim:
  “작업을 진행하세요.” Package 20 applies this to local E1/CE1. Actual mechanism
  connections stay in explanation; Goal/report provenance and history move into
  supporting records. Report facts stay readable, command-labelled originals stay
  closed. One paragraph entry opens the complete separately bound citation set;
  each exact range/code/return remains available. Whole-scene entry, explicit 75%
  reading and sequential article numbers address the preceding feedback. Detailed
  prose remains original; this is not a full-content rewrite. SVG geometry remains
  fixed, but viewport/control refinements make E0/E1 broader than order alone.
  Earlier packages and all original records remain intact.
  Package 19's reproduced TOC overlay is corrected in 20: ordinary scripted
  selection closes the menu and reveals the selected original record. Native
  script-free disclosure and fragments remain independently available.
- Further current-version feedback on 2026-11-03, verbatim: “간격 및 여백, 평행선
  등 전체적인 디자인 일관성이 무너진 것으로 보입니다.” “상단의 목차 네비게이션의
  UI가 망가진 것으로 보입니다. 규격을 일관성 있게 유지해야 합니다.” “도식 조작
  버튼은 도식 위에 별도로 두기보다 도식 내부에 UI로 두는 것이 더 좋아보입니다.”
  “도식의 여백이 너무 크다고 느껴집니다.” “팝업 창의 일관성이 떨어져보입니다.
  도식 크게 보기 창이나 근거 보기 창이 그렇습니다.” “근거 보기 버튼이 너무 크고
  존재감이 강해 읽기 경험을 떨어트리는 것 같습니다. 버튼을 문단의 우하단으로
  옮기고 지금보다 더 약한 디자인이 필요해 보입니다.” “근거 보기는 이전 버전과
  같이 dropbox를 사용해 선택한 근거를 표시하는 방식을 유지하는 것이 좋아보입니다.
  지금은 근거를 보기까지의 depth가 깊습니다.” “접을 수 있는 요소들 간의 계층
  관계가 뒤죽박죽인 상태이며, 디자인적으로 명확히 구분되지 않고 있습니다. 이
  문제는 대부분의 위치에서 발생하며 특히 전체 근거 섹션에서 그렇습니다.” “전체
  근거에서의 원문 소스 코드는 바로 보여지는 것을 피해야 할 것으로 보입니다.”
  Package 26 applies the scoped refinement to E1/CE1: one bounded compact TOC,
  quiet lower-right paragraph action, direct selected evidence with a complete
  dropdown family, in-frame diagram controls and reduced toolbar/viewport whitespace,
  common panel chrome and coordinated modal focus/return, consistent disclosure
  levels and independently folded raw originals. Native links/disclosures remain.
  Every original binding/body and diagram geometry survives. This feedback does
  not select A/B/C, approve the complete design or authorize default rollout.
- Further scoped feedback, verbatim: “작업 기본 정보에서 기록된 상태와 생성 시간
  사이의 가로선은 없어도 될 것으로 보입니다. 기록된 상태는 상태별 작업의 아이콘과
  색상을 사용하면 좋을 것 같습니다. 이는 작업 목록에서도 마찬가지입니다.” “작업
  설명의 1번 섹션과 2번 섹션의 사이 여백과 2번 섹션과 3번 섹션의 사이 여백이
  일관적이지 않습니다. 대부분의 구간에서 디자인 일관성을 유지해야 합니다.”
  “Existing tab-closure regression suite, explicit subtests 아이템들도 박스로
  접어두어야 할 것으로 보입니다.” “검증 보고와 설명 한계는 같은 depth로 다뤄질
  내용으로 보이는데 지금은 그렇지 않습니다.” Package 27 removes the state/date
  divider, reuses exact typed sidebar markers/colors in catalogue/detail, gives
  all three explanation sections one spacing parent, folds named report items in
  boxes and presents verification/limits as peer h2 sections. Original state,
  event provenance, report facts and cited ranges remain unchanged. Scope remains
  local E1/CE1 refinement, not a geometry choice or Product-default rollout.
- Further scoped feedback on 2026-11-04, verbatim: “기록된 상태와 생성 시간 사이에
  여백이 조금 있어야 할 것으로 보입니다.” “검증 보고와 무엇을 확인했다고 보고했나의
  내용을 검증 보고로 합할 수 있을 것으로 보입니다.” “개별 검증 항목이 더 많아질
  경우를 고려해 개별 검증 항목들도 한 번 더 감싸야 할 것으로 보입니다. 그리고
  이들은 이후 구성된 검증 원문과 내용이 중복됩니다.” Package 28 adds the small
  status/date gap, combines verification prose under one report heading and groups
  individual records in one initially closed disclosure. Original execution/check
  cards appear once in that group. Raw verification keeps original JSON, prior
  wording/interpretation basis and a bridge to the detailed group. Every original
  unit, Source/check identity and byte payload survives. This is another local
  E1/CE1 refinement and does not select geometry or authorize a default rollout.
- Further scoped feedback on 2026-11-04, verbatim: “검증 보고와 개별 검증 기록 사이의
  수평선이 두 요소가 별개 요소인 것처럼 보이게 합니다.” “개별 검증 기록을 검증
  보고에 두는 것이 좋을지, 검증 원문으로 이동하는 것이 좋을지 검토하세요. 만약
  유지한다면, 다른 접는 항목과 디자인을 통일하게 유지해야 합니다.” “검증 원문의
  원래 검증 설명과 해석 기준에 이전 검증 보고의 내용을 그대로 붙여넣은 것으로
  보입니다. 구성이 변경됨에 따라 내용을 수정해야 합니다. 무엇을 확인했다고 보고했나
  같은 잘못된 문구가 남아 있는 것을 보세요.” “전체 근거의 하위 내용들의 디자인과
  내용 구성을 정리해야 합니다.” “전체 근거의 기록의 흐름을 별도로 빼내야 하는지
  검토하세요. 빼낸다면 원래 지시, 전체 근거와 같은 단계로 다루어져야 합니다.”
  “작업을 대충하지 마세요.” Package 31 keeps result/scope prose in the report and
  moves the sole command/check group to verification originals: commands, captures
  and identifiers serve inspection rather than the initial result reading. The report
  provides a quiet direct link without a dividing rule. The old prose/interpretation
  archive is removed; two obsolete presentation headings keep native fragment aliases
  and current index labels. Original baseline wording, substantive article units,
  record bytes, canonical facts and exact Source bindings remain preserved.
  History is now a peer of original instructions/full evidence/verification originals,
  since chronology is an independent inspection task. Full evidence separates seven
  content categories with shared disclosure styles; publication metadata, repository
  comparison, state facts and observation originals have explicit homes. Copied body
  lists and redundant report-fact overviews are removed. Earlier packages, including
  intermediate 29/30 visual inspections, remain preserved. This remains local E1/CE1
  feedback implementation; geometry selection and Product-default rollout are pending.
  Package 32 corrects a subsequent reproduced original-intro navigation defect: its
  old fragment alias now lives inside the new disclosure, so fresh native/scripted
  navigation opens the exact retained passage. The record organization is unchanged.
  Package 33 moves that alias before the passage after a stronger postcommit check
  reproduces first-line occlusion with other originals already open. The check retains
  that real navigation sequence, verifies the passage below the sticky contents and
  preserves the failed package/attempt. No record meaning or organization changes.
- Further scoped feedback on 2026-11-04, verbatim: “검증 보고의 검증 원문에서 개별
  기록 확인 버튼도 다른 근거 보기 버튼과 디자인이 동일해야 합니다. 현재는 이
  버튼만 취소선이 존재합니다.” “도식이 처음에는 도식의 크기가 도식 창의 좌우에
  맞도록 표시되는 것이 좋아보입니다.” “도식에서 선택 가능한 요소에 대한 hover
  처리가 더 명확하면 좋을 것 같습니다. 현재는 화살표 같은 일부 경우만 기능합니다.”
  “도식의 근거와 주장은 아직 이전 디자인을 사용하는 것으로 보입니다.” “도식에서
  도식 조작 안내, 전체 참여자 타임라인 · 상세에서 가로로 이동, 메시지 · 연결을
  선택해 양끝과 근거 읽기, 도식 의미와 요소별 설명은 없어도 되는 내용으로 보입니다.”
  Package 37 gives verification-original/body/caption/diagram actions the same quiet
  design with no text decoration. Initial scale fits width; long diagrams scroll
  vertically, using existing responsive native geometry where available. All 22
  primary roles react to hover/focus, with route strokes confined to paths. Selected
  diagram claims keep original conditions directly readable and open one exact
  citation-family chooser. The caption's old claim list is removed; its original
  bindings, primary role claims and evidence index remain. The four named help/
  duplicate sections are removed, and old timeline Source returns target the same
  primary roles. Shared parent Source context cannot duplicate the active chooser.
  Intermediate 34–36 and original observations remain preserved, including corrected
  text-stroke/duplicate-picker issues. Main SVG bytes, original substantive prose,
  record payloads and exact Source bindings survive. This is local E1/CE1 refinement;
  geometry/default adoption and broader Product republication remain unselected.
- Further scoped feedback on 2026-11-04, verbatim: “설명 한계에 작성된 원문도 검증
  원문으로 옮겨야 할 필요가 있어보입니다.” “근거 선택의 인용된 전체 코드를 기본으로
  보여주는 것이 좋아보입니다.” “근거 선택 창의 가로 크기를 직접 조절할 수 있으면
  좋겠습니다.” “근거 선택 창의 디자인도 작업 상세와의 일관성을 유지하도록 수정하는
  것이 좋아보입니다.” “근거 선택 창의 원래 문장은 근거 이름과 같은 것으로 보입니다.”
  Package 42 moves recorded limit originals/observation notes into verification
  originals and retains authored limits with a native direct-content link. E1/CE1
  expand the already embedded complete citation by default and allow deliberate
  folding. The evidence window shares Work typography/cards and supports bounded
  pointer/keyboard resizing and default-width reset above 760px; small screens remain
  full screen. Desktop content makes room, tablet modal/focus ownership is preserved,
  and width remains transient page state. All 27 inspected original-sentence records
  duplicate their ordinary point heading. Their repeated display is suppressed there;
  explicit diagram-to-point bindings retain distinct connected body context without
  inferring it from shared filenames or code payloads. Raw observation metadata stays
  inspectable and absent-code notes stay visible. Intermediate 38–41 and observations
  remain preserved, including direct-content navigation and header-size corrections.
  Original code, identities and factual obligations remain unchanged. This is local
  candidate feedback, not Product-default selection, admission or republication.
- Further scoped feedback, verbatim: “근거 선택 창의 인용된 전체 코드가 관측 정보와
  한계보다 먼저 나와야 합니다.” Package 43 orders the selected original code before
  observation/connection metadata in both DOM and rendered reading order. Supporting
  blocks retain their exact Source-context binding and original contents; the shared
  code stays one physical payload. This applies to local E1/CE1 and leaves the earlier
  packages and pending Product-default selection unchanged.
- Current-state confirmation on 2026-11-04, verbatim: “현재 상태를 우선 확정하겠습니다.”
  Provenance: the user supplied this statement immediately after delivery of package
  43 (`candidates-43/index.html`, source commit `d84da286`). Its manifest SHA-256 is
  `b74b585e451994a0809fc01ac6b3437ba3af60e6ab3731da10c5aa328b82c5a6`; delivery ZIP
  SHA-256 is `4948776baf1e2475470ec26bb52e3da7d77295ec785d1e1505061571e19f6ed0`.
  Accepted scope is the reviewed current presentation shared by local E1/CE1:
  three reading groups and peer record-history placement; consistent contents,
  spacing, status markers and disclosure hierarchy; quiet paragraph/diagram evidence
  actions with exact range selection/return; width-fit entry, hover and in-frame
  diagram controls without redundant helper views; resizable evidence with expanded
  complete code before observation metadata; distinct connected-body context and
  original verification/limit records. Future presentation refinements use this
  reference and reopen only the affected aspect when new feedback requires it.
  This confirms the current UI baseline, including the code-before-observation
  correction, rather than leaving these shared presentation choices pending.
  The statement does not distinguish the native E1 geometry from camera CE1 or choose
  alternatives for other cases. Keep those alternatives identifiable; do not infer
  universal camera adoption or begin Product rollout/republication from this freeze.
  Earlier manifests remain immutable historical artifacts (`selection: null` at
  creation); this maintained record carries the subsequent scoped confirmation.
  Frozen Source facts and the example Work's Paused/NotRequested records do not change.
- At the 2026-11-04 freeze, the remaining decision was: identify this package/hash, choose A/B/C
  for the primary cases and native E1 versus camera CE1 navigation for the Work, and
  specify scope/corrections. The shared edited Work arrangement is already confirmed;
  these alternative navigation choices are not supplied by a recommendation or test.
- Selection permits subsequent scoped Product implementation planning. Draft
  publication/admission, production integration, normal consumer coverage, assistive
  observations and exact-candidate qualification remain distinct later work. Do not
  infer universal camera use, new-format approval, corpus republication or completed
  implementation acceptance from a design choice.
- Revisit when actual reading feedback exposes lost context or unclear relations,
  the held-out topology fails, or normal authoring/authority/return cannot preserve
  selected meaning. Preserve the rejected candidate and actual feedback verbatim in
  the existing evidence owner; do not rewrite the shared input or invent approval.


### CE1 selection clarification — 2026-11-05

The user answered the current invocation's explicit package-43 selection question:
“이전 확정안은 CE1을 기준으로 진행했습니다.” This is a current user clarification,
not an inference from the earlier freeze or the manifest's historical null selection.
It selects `musicdeck-work-ko-CE1`, SHA-256
`295961bcee3df01f9a7c7bfab126b33ce2ad00cc6b9fcdebc34b088e8d794046`, in the
package and manifest identified above. CE1 combines the reviewed edited Work
arrangement with spacious geometry and camera navigation. The shared presentation
corrections through package 43 remain included. Implement the representative
normal Work journey first; preserve the predeclared `browser-request-states`
transfer case and its first result before broader application. This does not
select every unrelated A/B/C candidate, prescribe manual coordinates, approve a
new semantic format, authorize denied Source reuse, or establish implemented
Product acceptance. Return a material design departure for review.

The same invocation separately authorized “작업용 Runtime의 명시적 새 관측 허용”
after an actual normal Source read returned `source_body_expired`. Scope is the
representative historical acc07330 Work's eight files/thirteen cited windows
(28,482 bytes), new observations/IDs in an isolated task Runtime, no old deadline
renewal, new test execution or external transmission. New captures do not turn the
historical reported VM results into current executions. Raw originals and earlier
publications remain unchanged.

The user subsequently authorized “나머지 두 사례의 명시적 새 관측·발행 허용”
for the other preserved repository explanations: Volicord ten files/twenty cited
windows (49,038 bytes), Music Deck thirteen files/twenty-one windows (47,598 bytes).
This extends only bounded new observations/publications in task Runtime copies.
Existing IDs/deadlines, raw repositories and reported historical results remain
unchanged; no new execution or external transmission is authorized. Already captured
containing windows may support another exact admitted range; captures never bridge
an uncited gap. English equivalents use these same authorized fresh observations.

An initial default-language status diagnostic inspected English, not Korean. The
subsequent exact `--language ko` read established retained Korean publications with
expired Source windows. The first held-out Korean reading and that correction remain
in the preserved attempt; neither diagnosis is evidence of normal new admission.

## Complete CE1 presentation correction — 2026-11-06

The user explicitly rejected the delivered reading result as inconsistent with
package 43 and identified `rebuild/.local/spatial-reading-20261030/candidates-43`
and the original Codex session
`rollout-2026-10-30T09-38-37-01a18a3e-8e9a-7da2-8b67-7ccd9b112628.jsonl`.
The directory is the selected package. Its unchanged manifest hash is recorded
above; `musicdeck-work-ko-CE1.html` has SHA-256
`295961bcee3df01f9a7c7bfab126b33ce2ad00cc6b9fcdebc34b088e8d794046`.
The original session contains the package-43 delivery and the genuine current-state
confirmation. The manifest's historical `selection: null` is not rewritten.

Apply the complete reviewed UI/design composition, including the three Work
groups, compact grouped TOC, typed status, spacing, quiet complete-family actions,
record/disclosure hierarchy, shared panel chrome, expanded code before observation
metadata, and spacious temporal drawing. Camera mechanics alone do not satisfy
this choice. The earlier e81f6c7c technical qualification remains evidence for that
candidate, not visual fidelity or user acceptance of its delivered design.

The prototype's unadmitted-draft notice and replaced draft wording cannot become
Product facts. An already admitted title/lead retains its actual publication and
original in-context target; supporting categories link to that target rather than
creating a second purported original. Computed layout may adapt to admitted label
lengths and topology; it must preserve the selected visual organization without
fixture-specific coordinates. Pure presentation correction changes no canonical
history, article wording, Source lifetime, authority or semantic format. Implemented
human/assistive acceptance remains unobserved until actually supplied.

## Retained reading and new publication admission — accepted 2026-11-05

- Status: `accepted` by the user's explicit answer, “읽기·새 발행 검증 분리 허용 (권장)”,
  to the identified conflict between budget-bearing preparation fingerprints and
  continued reading of permitted existing v9 publications.
- Separate retained-read validation from new-publication preparation freshness.
  Preserve the original preparation fingerprint as provenance. Reading revalidates
  complete canonical dependencies, exact managed/latest/subject/language identity,
  authority, Source lifecycle/ranges, claim hashes and diagram seals. Producer
  instructions, preparation size and generation reservations do not age an intact
  admitted publication. A stored hash is not a revalidated historical preimage.
- New compose/record still requires the current complete preparation fingerprint,
  permitted evidence and inclusive byte budgets. A readable historical output is
  not permission to re-record from expired/withdrawn evidence or reuse an old plan.
- Scope includes the measured response 56,320 / retained 164,864 byte correction
  and coupled consumers. Format 9 and document metadata 11 remain exact-current;
  no conversion, same-ID rewriting, old-policy branch, body recovery, retention
  renewal, visual/default choice or qualification-limit change is authorized.
- This supersedes producer-policy-only stale withholding of admitted v9 content.
  Canonical correction, explicit deletion/withdrawal/forgetting, malformed or
  unsupported content and latest-publication selection keep their existing effect.
- Revisit if dependency comparison admits corrected/foreign meaning, a read exposes
  forbidden bodies, or complete useful content still cannot fit the measured bound.
  Preserve originals and diagnose the responsible owner before another policy change.

### Complete embedded code capacity — accepted 2026-11-07

- Status: `accepted` by the current explicit answer, “65,536B 총량 변경 승인”.
  This is the narrow read-time aggregate change presented with its downstream
  scope, not authority to enlarge other budgets.
- Counterexample: eleven independent 5,000-byte windows require 55,000 bytes,
  with no overlap. The 10,761-byte response fits admission, but the 49,152-byte
  embedded aggregate selects only 45,000 bytes and declares two whole omissions.
  Sharing repeated markup or equal ranges cannot recover these distinct bytes.
- Set the embedded aggregate to 65,536 bytes: one existing maximum 16,384-byte
  window above the prior total. Preserve the established 32 KiB bundle allocation,
  whole-window selection and independent Source authority. This is a general
  capacity policy, not a repository-specific compact mode or qualification change.
- Response 56,320, retained body 164,864, preparation 131,072, raw input 65,536,
  per-window 16,384 and citation-page 4,096 byte bounds remain independent and
  unchanged. No additional Source capture, retention renewal, format/decoder,
  historical conversion or provider transmission is authorized.
- Above the embedded total, live/MCP exact range paging remains the supported
  complete-consumption path. Native output explicitly identifies omitted whole
  ranges and cannot claim complete offline evidence. No clipping, lost citation,
  unauthorized union, sidecar or implicit partition is permitted. A new partitioned
  export format would have separate identity, integrity and lifecycle costs and is
  not introduced to bypass these limits.
- Retained publications keep original hashes/IDs and existing read validation.
  Revisit if required evidence exceeds this supported disposition or measured
  rendering/transport/lifecycle costs require another policy decision.

## Current diagram design adoption — 2026-11-07

- Status: `accepted`. After delivery of the sequence foreground/supporting-guide
  correction, the user explicitly stated: “현재 도식 디자인을 우선 채택하겠습니다.”
- Basis: the implemented diagram presentation at
  `97fae94d7ce3ccc0358d67fcf3c33e99f3ca99e8`, delivered through the installed live
  Reader. This includes the current type-appropriate graph/sequence layouts, CE1
  in-frame controls and width-fit entry, and participant/message emphasis above
  lighter, thinner temporal guides. The dashed-return message distinction remains.
- Scope: adopt the current diagram design as the working Product baseline.
  Subsequent refinements start from this baseline; the earlier faint-guide and
  overemphasized-guide presentations are historical corrections, not alternatives
  awaiting selection. The original package-43 CE1 reference remains unchanged.
- This records the user's design choice separately from technical validation.
  It does not imply comprehension or assistive acceptance for every diagram/input,
  aggregate qualification, new authorship, publication or renewed Source access.
- Revisit the affected aspect when the user requests a change or actual reading
  exposes unclear relationships, lost temporal meaning, unreadable labels or lost
  evidence/return context. “우선” establishes the current baseline while allowing
  later refinement; it does not require another blanket design selection.
- Presentation requirements remain owned by
  [Reader experience](reader-experience-design.md#current-diagram-design-baseline--2026-11-07);
  technical observations and their limits remain in
  [Validation](validation-plan.md#current-diagram-design-user-adoption--2026-11-07).
