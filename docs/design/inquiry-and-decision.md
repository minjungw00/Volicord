# Inquiry와 Decision 계약

- 상태: active specialized architecture owner
- 소유 범위: Question Candidate와 Question behavior, materiality, dependency frontier,
  recommendation/alternative presentation, exact current-host response linkage, terminal
  transition, pause/resume, Decision applicability·reuse·re-questioning과 Checkpoint interaction
- 상위 architecture 기준: [논리 아키텍처](architecture.md)
- core domain 기준: [핵심 도메인 모델](domain-model.md)
- repository fact 기준: [Repository Intelligence 계약](repository-intelligence.md)
- evidence 기준: [architecture 입력 계약](architecture-inputs.md),
  [V05 보고서](../../validation/inquiry/frontier-resume/report.md)
- projection 기준: [Projection과 document 계약](projections-and-documents.md)
- 비소유 범위: canonical storage schema, host wire format, automatic Question-discovery
  algorithm/quality, UI rendering, portable merge와 production transaction technology

이 문서는 material uncertainty를 단계적으로 해결하는 Inquiry and Decision
subsystem의 specialized contract다. `domain-model.md`가 소유하는 Question, Decision,
Source, Checkpoint identity와 provenance meaning을 사용하며 새 canonical entity를
추가하거나 Kernel의 write authority를 대신하지 않는다.

## 1. Question Candidate와 canonical Question

### 1.1 Question Candidate

`Question Candidate`는 작업 결과를 바꿀 수 있는 uncertainty라는 관찰 또는
가설이며 `Session Candidate`다. Candidate는 user에게 답을 요구하는 authority가
아니고 Decision을 만들지 않는다. 최소 다음 basis를 가진다.

- Project와 candidate identity
- 발견 actor/session과 Source basis
- 현재 알려진 fact, assumption과 uncertainty
- 영향을 받을 path, component, work context 또는 product concern
- possible prerequisite/dependency
- materiality assessment와 그 근거
- repository/environment research 가능성
- candidate freshness와 duplicate/supersession basis

Candidate의 text가 설득력 있거나 여러 번 발견되었다는 이유만으로 canonical
Question으로 승격하지 않는다. Automatic discovery와 materiality quality는 아직
실행 검증되지 않았으며 이 문서는 generation/ranking algorithm을 선택하지 않는다.

### 1.2 Engineering Choice Discovery

`Engineering Choice Discovery`는 Question/authority classification 전에 current Goal과 exact
pre-work Analysis Snapshot에서 meaningful technical fork를 표현하는 Session Candidate다.
Choice마다 다음 bounded meaning을 보존한다.

- stable choice identity, Project/Goal/baseline binding과 summary
- affected scope, 실제 viable alternatives와 technical consequences
- repository/source/research basis와 additional research/prototype need
- `public API shape/semantics`, `compatibility`, `failure/error semantics`,
  `persistence/lifetime`, `privacy/disclosure`, `security`, `user-visible behavior/default`,
  `performance/resource behavior`, `concurrency/operability`, `maintenance/support`,
  `implementation-internal` effect category
- independent 또는 actual outcome 하나가 반드시 함께 해결하는 symmetric coupled peer와 rationale

Effect category는 completeness/discovery metadata이며 authority를 자동 결정하지 않는다.
새롭거나 달라진 machine-readable contract는 외부 caller가 관찰하는 field의 존재 여부,
null/empty/default 의미, 공개 이름과 값, failure·partial result를 해당하는 범위에서
검토한다. 기존 사람이 읽는 표시나 내부 representation이 새 공개 contract까지 정하는지는
exact Source로 확인한다. 적용 가능한 기존 사용자 선택은 코드 변경 전에 적용하고, 남은
material outcome의 권한이 사용자에게 있으면 기존 Materiality와 Question 경로를 따른다.
두 credible approach 또는 meaningful consequence를 가진 unresolved fork가 없으면 discovery-worthy가
아니다. Syntax, local naming, private helper split와 mechanically equivalent refactor를 inventory하지
않는다.

Discovery의 read-only authoring draft는 Project와 caller가 보존한 exact pre-work Analysis
Snapshot을 받고 current Goal/Work identity, original current-host Source와 behavioral Context를
bind한다. Source·identity·고정 category/axis inventory와 ready-to-fill graph slot을 제공하며
record schema의 같은 validator owner에서 closed variant와 semantic skeleton을 파생한다.
Null semantic placeholder는 valid conclusion이 아니다. Credible alternatives, consequences,
Source adequacy, counterfactual, interaction/residual closure는 active agent가 판단하고 채운다.
Draft는 새 Goal, Candidate, Question 또는 Decision을 만들지 않으며 post-write snapshot을
pre-work authority로 승격하지 않는다. Record는 같은 하나의 maintained semantic schema를 사용한다.

Discovery를 complete로 기록하기 전에 active agent는 다음 counterfactual을 수행한다. "Goal을
만족하면서도 아직 choice 또는 settled authority로 표현되지 않은 materially different subordinate
product outcome이 가능한가?" Public API/observable semantics, compatibility/support, failure policy,
persistence/lifetime, privacy/security, user-visible default, concurrency/resource/operability와 other
material outcome을 현재 repository scope에 맞게 검토한다. Retained `material_boundary_review`는 각
closed effect category에 대해 concrete `reviewed_outcomes`와 real `choice_id`를 연결하거나
Source-grounded `no_independent_fork`를 기록한다. No-fork는 `mechanically_equivalent`,
`settled_by_current_sources`, `outside_affected_scope` 중 typed basis와 rationale를 가진다.
Category는 ownership classifier가 아닌 semantic review prompt다.

검토 결과 meaningful fork가 하나도 없을 수 있다. 이때 `choices=[]`는 그 자체로 완료가
아니다. 동일 Goal과 exact pre-work baseline의 모든 effect category와 다섯 interaction axis에
concrete outcome/result, current Source, typed `no_independent_fork`와 rationale를 기록한
Discovery만 no-fork 검토로 admit한다. 해당 Discovery에 대한 Materiality judgment/dimension은
빈 집합이며 behavioral Context와 explicit Learning participation, prospective chronology,
planned commitments와 coupled-artifact/temporal scope binding은 그대로 요구한다. Bare empty
Candidate, missing review, stale Source 또는 unresolved/represented choice는 이 경로가 아니다.
동일 Goal에 이미 retained non-empty Discovery가 있으면 그 stable choices를 재검토해야 하며,
no-fork 제출이나 이전 no-fork Review 재사용으로 지울 수 없다. Test-fixture selection이나
기계적으로 동등한 detail을 choice/Question으로 제조하지 않는다.

Discovery의 `interaction_review`는 effect category와 별도로 reference/scope/context basis,
existing configuration/authority/Source와 composition/precedence, multi-item ordering/partial
success/atomic durable effects, failure/retry/recovery, temporal/lifetime을 각각 한 번 challenge한다.
Temporal challenge는 timestamp preserve/reset, expiry retain/extend/renew, reissue/rotation/replacement의
effective age/expiration과 retry/recovery의 temporal validity를 검토한다. Replacement trigger를 만족하는
두 대안이 다른 lifetime/security/compatibility result를 만들면 독립 outcome/choice로 표현한다.
Applicable challenge는 real choice/results 또는 Source-grounded no-independent-fork로 닫으며
inapplicable/out-of-scope도 기존 typed Source closure를 따른다. Temporal axis도 ownership classifier가 아니다. 각 axis는 concrete
scenario, stable `outcome_id`, credible `result_id`/description, affected choice identities와 current
Source basis를 보존한다. Independent outcome은 real affected representing choices로 닫고,
no-independent-fork는 기존 typed basis와 Source-grounded rationale 및 fixed result identity로 닫는다.
Outside-scope도 Source evidence를 요구한다. Challenge는 Question이나 ownership을 만들지 않는다.

Atomic residual closure의 `interaction_comparisons`는 모든 affected interaction outcome을 exactly
once 참조하고 credible implementation마다 result identity를 순서대로 기록한다. 모든 구현이 같은
material result를 보존해야 하며, Source-settled result와 모순될 수 없다. 비교가 왜 해당 scenario를
충분히 challenge하는지 equivalence rationale와 shared current Source가 필요하다. 다른 choice가
represent하는 outcome이 남으면 atomic closure를 거부하고 해당 subordinate choice까지 decomposition해야 한다.
Represented independent outcome의 모든 credible result identity는 해당 choice decomposition의 실제
alternative comparison에 나타나야 한다. 같은 result만 반복해 다른 declared credible result를 누락할 수 없다.
Research/prototype-required choice의 아직 미확정 result는 그 real choice에 남고 기존 evidence-required
work blocker를 유지한다. Incomplete evidence representation은 atomic semantic closure가 아니다.
Safe statement 뒤 unsafe statement를 hard reject하더라도 earlier statement의 durable effect 유지와
whole-input prevalidation의 zero-write result는 다르다. Rejection policy 자체는 이 차이를 결정하지
않는다. Repository Source가 atomic whole-input behavior를 명시하면 source-settled no-fork로 닫고,
동일 durable result의 private 구현 차이와 genuinely outside-scope interaction은 Question을 만들지 않는다.
Production은 bounded graph/identity/Source/comparison contradiction을 검사하며 scenario 선정,
credible implementation의 adequacy와 실제 semantic equivalence는 active-agent/independent-human judgment다.

각 alternative의 `material_decomposition`은 `materially_atomic` 또는 `decomposed`다.
Atomic alternative는 rationale와 structured `residual_fork_closure`를 반드시 가진다.
`fixed_outcome`은 그 alternative가 고정하는 concrete material/observable outcome이고,
`credible_implementations`는 이를 만족하는 서로 다른 두 개 이상의 구현을 비교한다.
`remaining_material_outcomes`는 atomic closure에서 반드시 비어 있어야 하며 `source_basis`는
그 비교의 equivalence 또는 authoritative settlement를 뒷받침하는 non-empty current choice
Source identity다. Rationale는 그 Source가 왜 independent material outcome이 남지 않는다는
결론을 지지하는지 설명한다. Source linkage는 exact alternative/choice/Discovery identity 안에
보존된다. 비교가 material outcome을 남기면 prose로 atomic하게 닫지 않고 같은 Discovery의
explicit subordinate `choice_ids`로 decomposition한다. 모든 subordinate alternative도 재귀적으로
닫혀야 하며 missing identity, self-reference, cycle과 duplicate accounting은 거부한다.

Response-file 지원 자체는 process-directory와 response-file-directory relative-path policy를
정하지 않고, direct scalar compatibility 지원 자체는 configuration-source precedence를 정하지
않는다. 이 residual outcome은 explicit subordinate choice 또는 그 outcome을 유일하게 정하는
current Source authority로 드러나야 한다. Decomposition은 coupling이나 authority가 아니므로
subordinate user-owned outcome은 독립 Materiality/Question 경로를 따른다. Private naming, helper
extraction과 mechanically equivalent representation은 비교와 Source-grounded closure로 끝나며
fake Question을 만들지 않는다. Production은 declared residual contradiction, graph, typed shape와
current Source linkage를 검증한다. Undeclared semantic truth, implementation credibility와 settlement
해석의 정확성은 bounded active-agent/human judgment에 남는다.

Independent choice는 별도 identity로 유지한다. "result retry behavior", "custom parser reload"
같은 broad Goal label은 API, failure, persistence, network, instrumentation 또는 compatibility
semantics를 coupled로 만드는 evidence가 아니다. 하나의 authority dimension은 independent choice를
collapse할 수 없고, multiple choice를 참조할 때는 complete symmetric coupled set을 사용한다.

### 1.3 Materiality status

Materiality assessment는 최소 다음 상태를 구분한다.

| Status | 의미 |
|---|---|
| `unassessed` | 결과 영향과 Source basis를 아직 검토하지 않음 |
| `needs_evidence` | repository/environment research 또는 prototype evidence가 있어야 materiality를 판정할 수 있음 |
| `material` | user choice, delegation 또는 명시적 branch disposition이 결과를 실질적으로 바꿈 |
| `not_material` | 현재 scope에서 결과를 실질적으로 바꾸지 않거나 이미 다른 canonical meaning에 포함됨 |

Canonical Question으로의 promotion에는 current revision 기준 `material` assessment,
Project scope, Source basis와 known prerequisite가 필요하다. `not_material` Candidate는
질문 수를 채우기 위해 승격하지 않는다. Materiality basis가 나중에 바뀌면 기존
Question을 조용히 삭제하지 않고 적절한 terminal outcome 또는 새 revision/source
basis로 처리한다.

### 1.4 Canonical Question

Canonical `Question`은 다음 meaning을 보존한다.

- stable Question identity와 Project ownership
- displayed wording을 포함한 correction revision
- materiality basis와 why it matters now
- established fact, assumption, known limit와 Source basis
- dependencies, prerequisite outcome requirement와 dependent branch
- displayed alternatives, pre-choice에는 withheld되는 Agent Recommendation과 explanation basis
- applicability scope와 what the answer unlocks
- current lifecycle outcome와 supersession relation

Question identity는 wording과 다르다. 같은 material meaning을 바꿔 표현했다고 새
Question identity를 만들지 않으며, meaning이 달라지면 correction revision으로
숨기지 않는다. Display된 revision은 response linkage의 일부다.

## 2. Dependency와 prerequisite semantics

`depends_on`은 dependent Question이 material하게 열리기 전에 필요한 다른 Question
outcome을 가리킨다. Dependency는 단순한 ordering hint가 아니며 다음을 명시한다.

- prerequisite Question identity
- dependent Question identity
- 어떤 prerequisite outcome 또는 resulting basis가 dependency를 만족하는지
- 어떤 outcome이 dependent branch를 supersede, exclude 또는 계속 block하는지
- dependency assessment의 Source와 revision basis

모든 terminal outcome이 모든 dependency를 만족하지 않는다. 예를 들어 특정
`deferred`나 `out_of_scope` outcome이 dependent implementation Question을 자동으로
열지 않는다. Dependency cycle이나 missing prerequisite는 empty frontier 성공으로
숨기지 않고 diagnostic/review 대상으로 표시한다.
서로 겹치는 순환에 속한 모든 Question에 순환 진단을 제공한다.

## 3. Current dependency frontier

`current dependency frontier`는 canonical Question state에서 매번 재계산하는
read model이다. 다음 조건을 모두 만족하는 Question만 포함한다.

- current Project와 Inquiry scope에 속함
- current revision의 materiality가 `material`임
- terminal outcome이 없음
- 모든 prerequisite가 그 dependency가 요구한 positive basis를 만족함
- active Decision이나 upstream outcome으로 superseded되지 않음
- repository/environment research로 먼저 해결해야 할 fact가 남아 있지 않음

미해결 prerequisite가 있는 Question은 canonical하게 사라지지 않지만 frontier에는
나오지 않는다. 모든 material branch가 terminal이고 unresolved prerequisite나
dependency diagnostic이 없을 때 frontier는 비어 있고 Inquiry를 종료할 수 있다.

### Deterministic ordering

같은 canonical state와 scope에서는 모든 host/session이 같은 frontier order를
만든다. Ordering basis는 Question promotion 또는 dependency review에서 보존한 explicit
presentation order를 먼저 사용하고 stable Question identity를 final tie-breaker로
사용한다. Independent Questions는 이 순서로 같은 round에 묶을 수 있다.

Runtime discovery order, map iteration, access frequency, generated wording, model score와
Checkpoint listing order는 authority가 아니다. Ordering basis를 바꾸는 operation은
inspectable revision/basis를 남기며 이미 terminal인 Question을 다시 열지 않는다.

## 4. Research before asking

Repository, source, environment 또는 bounded experiment로 결정적으로 확인할 수 있는
fact는 user preference Question처럼 묻지 않고 먼저 조사한다.

- Repository Intelligence의 capability/coverage/freshness를 확인한다.
- 필요한 local file, Git, manifest, command와 environment observation을 Source로
  남긴다.
- 확인 범위와 unavailable/unsupported/failed uncertainty를 표시한다.
- 충분한 evidence가 있으면 Question을 `resolved_by_research`로 transition한다.
- evidence가 부족하고 user value가 필요하지 않으면 `requires_prototype`,
  `deferred` 또는 계속 research 대상으로 둔다.

Research result는 user Decision이 아니다. Agent가 사실을 찾지 못했다는 이유만으로
사용자에게 추측을 요구하지 않으며, repository/environment fact와 user preference가
혼합된 Question이면 established fact와 실제 선택 지점을 분리한다.

### Behavior choice is evidence-driven

Inquiry의 성공은 Question 또는 Decision의 존재 자체가 아니라 current evidence와
materiality에 맞는 behavior를 선택한 결과다.

- Repository/environment research로 작업의 불확실성이 해결되면 user Question
  없이 진행하거나 `resolved_by_research`로 닫는다.
- Accepted Decision 또는 user가 이미 명시적으로 위임한 implementation choice가
  현재 scope에 적용되면 재질문하지 않고 재사용한다.
- 대화로 판단할 수 없는 경우 `requires_prototype`, 추가 research 또는
  `deferred`를 선택할 수 있고 user choice를 위조하지 않는다.
- 실제로 사용자 가치·선호·용인 가능한 trade-off가 결과를 바꾸는 경우만
  material Question을 제시하고 explicit user-owned Decision을 받는다.
- 간단한 repository와 자명한 bounded task에서 qualification을 위해 Question이나
  Decision을 제조하지 않는다.

Materiality screen은 구현 방법의 개수가 아니라 outcome의 consequence와 ownership을
판정한다. 관련 current owner, applicable Decision/contract와 repository/environment
fact를 먼저 확인한 뒤 다음 순서로 분류한다.

- inspectable authority가 exact material outcome을 유일하게 정하면 적용한다.
  Repository/environment fact는 조사하며 user Question으로 바꾸지 않고, accepted contract 또는
  applicable Decision은 재질문 없이 적용한다. 관련 owner 문서, architecture constraint,
  library/convention 또는 repository evidence가 가능한 outcome을 좁히는 것과 그중 하나를
  유일하게 정하는 것은 다르다. Evidence를 모두 적용한 뒤에도 materially different credible
  alternative가 둘 이상 남으면 fact/settled disposition을 주장할 수 없고, 다른 exact authority가
  없다면 unresolved user-owned Question path를 사용한다.
- 명시적으로 위임된 implementation choice는 위임 범위 안에서 agent가 질문 없이
  선택한다. 이 authority에는 두 경로만 있다. 현재 user-stated Goal 자체의 위임은
  typed explicit-delegation evidence가 exact Goal identity와 그 Goal을 만든 exact
  current-host user-turn Source를 함께 가리키고, bounded verbatim statement가 Goal
  statement와 exact user turn에 실제 포함되며, evidence가 dimension identity, discovered
  choice identity, affected scope, material consequence와 effect category를 명시적으로 bind하고
  current Goal/work scope를 포함할 때 그대로 재사용한다. Source identity만 있거나 delegation
  statement/scope가 없는 basis는 authority가 아니다. 이 경우 위임을 되풀이하는
  Question이나 Decision을 만들지 않는다.
  Inquiry 중 새로 받은 위임은 기존 Question/current revision/current-host response에서
  생성된 applicable delegation Decision이 exact dimension scope를 포함할 때만 사용한다.
- exploratory uncertainty는 필요에 따라 research, bounded prototype, deferment 또는
  inspectable revisit basis로 전환할 수 있으며 user Question이나 Decision을 강제하지
  않는다.
- Engineering Choice Discovery의 current `evidence_state`가 `research_required` 또는
  `prototype_required`이면 implementation authority보다 evidence insufficiency가 먼저 적용된다.
  Agent-owned 또는 exact delegated disposition을 미리 보존할 수는 있지만 ordinary work는 해당
  research/prototype requirement가 계속 block한다. Existing Materiality Review revision에 current
  bounded research/prototype Source와 evidence-completion basis가 들어온 뒤에만 그 prospective
  authority를 적용한다. Evidence가 user-owned material policy를 드러내면 같은 revision에서
  unresolved user-owned outcome으로 분류해 Question lifecycle로 보낸다.
  이 전환에서도 검증된 evidence-completion basis와 Research/PrototypeEvidence kind를
  보존한다. 완료된 조사는 사용자 정책의 settling authority가 아니므로 unresolved
  disposition과 NoSettlingAuthority는 유지하며 Decision 전 ordinary work를 허용하지 않는다.
- Research/prototype는 현재 tracked repository write authority를 제공하지 않는다. Evidence는
  read-only inspection, repository 밖 scratch 또는 별도 disposable worktree에서 수집한다.
  Original Project/Goal/baseline과 기존 Discovery/Review 기록을 유지하며 blocked
  research/prototype를 우회하려고 새 baseline/Discovery로 대체하지 않는다. 실제 bounded
  evidence가 새 credible alternatives를 밝혔으면 같은 original Goal/baseline에 새 Discovery를
  append하고 그 identity에 bind된 새 Review로 frontier를 전진시킬 수 있다. 이전 pending
  Review는 historical chain으로 남으며 새 frontier를 대신하지 않는다. Repository mutation이 관찰되면 원래 baseline으로
  복구하기 전 evidence-completion revision을 거부한다. 이 검사는 filesystem write interception이나
  exclusive actor attribution이 아니며 host가 first-write boundary를 지킨다. Scratch 결과를
  production에 반영하려면 원래 Goal/baseline의 current Discovery에 연결된 Review에 실제
  evidence와 authority assessment를 반영하고 정상 executable scope/readiness를 확보한 뒤
  ordinary work로 적용한다. 사후 baseline은 이전 write를 certify하지 않는다.
- material하게 다른 consequence가 남은 unresolved user-owned outcome은 선택하거나
  구현하기 전에 explicit user authority를 얻는다.

Ask 전 unresolved user-owned outcome의 independently material한 dimension을 모두
식별한다. Recommendation이나 preferred implementation은 user authority가 아니며 다른
material dimension을 조용히 결정할 수 없다. Consequence와 authority가 독립적인
dimension은 각각 explicit authority를 얻는다.

Dimension이 실제로 coupled되어 한 user choice가 함께 해결한다면 하나의 Question으로
제시할 수 있지만, alternatives와 trade-off가 coupled dimension 각각의 material
consequence를 드러내야 한다. 이 completeness rule은 trivial implementation detail을 별도
Question으로 승격하지 않으며 material consequence와 ownership 기준을 그대로 적용한다.
Branch가 authority, delegation, research, prototype evidence, deferment 또는 user Decision으로
해결된 뒤 ordinary edit에는 별도 approval ceremony를 추가하지 않는다.

### Typed Materiality Review와 work readiness

Pre-work screening은 prose-only instruction이 아니라 `Materiality Review` Session Candidate로
기록한다. Review는 current Project, latest user-stated Goal Context, exact retained pre-work
Analysis Snapshot과 exact Engineering Choice Discovery Candidate에 bind된다. 모든 discovered
choice identity는 정확히 한 dimension에서 분류되며 independent choice를 broad Goal authority로
collapse하지 않는다. 각 dimension은 bounded Source, accepted contract, applicable Decision,
explicit delegation 또는 research/prototype/defer/revisit basis와 함께 다음 disposition 중
하나를 가진다.

Host의 Materiality draft는 이 판단 지점에 exact current Goal Context identity, 그 Goal을 만든
current-host user-turn Source identity와 Goal statement를 함께 제공한다. 또한 agent가 각 discovered
choice마다 먼저 다음 counterfactual을 명시적으로 수행하도록 machine-visible checklist를 제공한다.
Credible alternative가 externally observable contract, durable effect, compatibility/support
commitment, privacy/security posture, user-visible default, observable failure policy 또는 다른
material product outcome을 바꾸는가? 바꾼다면 그 exact dimension을 정하는 current repository/
environment fact, accepted contract, applicable Decision 또는 explicit delegation을 식별해야 한다.
Overall feature request, implementation preference, agent recommendation과 convention은 이 exact
authority를 대신하지 않는다.

Public host contract는 discovery-owned fact를 caller가 다시 전송하게 하지 않는다. `draft`가 반환한
단일 `record_request`에 Project와 Engineering Choice Discovery identity를 그대로 사용하고, caller는
각 discovered choice마다 `choice_id`, disposition, bounded basis summary, learning value와 그
disposition에만 허용된 semantic evidence를 `judgments`로 한 번 제공한다. Goal/baseline identity,
dimension/choice linkage, summary, affected scope, technical consequence, observable signal,
discovery Source와 source-operation provenance는 bound Engineering Choice Discovery와 canonical read
basis에서 server가 파생한다. `revise`도 review identity와 새 judgments만 받아 같은 discovery-owned
meaning을 다시 파생한다. 따라서 old full-dimension echo와 simplified judgment path를 동시에
지원하지 않는다.

각 disposition schema는 closed variant이며 required/forbidden field를 machine-readable하게
노출한다. Repository fact와 settled authority는 exact covered outcome, discovery identity에 연결된
complete alternative accounting과 unique-outcome rationale를 요구한다. Choice마다 하나의 selected
alternative와 exact fact/contract/Decision에 의해 제거된 나머지를 기록해야 하며 unresolved가
남으면 settling authority가 아니다. 관련성이나 제약만 보이는 source를 unique selection으로
승격할 수 없다. Repository fact는
mechanically observed fact basis만 허용하고 contract, Decision, delegation, recommendation,
convention 또는 preference를 fact로 relabel하지 않는다. Settled authority는 accepted contract
basis, applicable Decision identity, 또는 current Goal의 exact user specification을 요구한다.
Current Goal specification은 exact current-host user-turn Source의 bounded verbatim statement가
선택할 canonical class, 보존할 Project identity/clone binding과 effect boundary를 유일하게 정할
때만 authority다. “history를 지워라”처럼 canonical, Candidate, derived/local, provider-retained
state 또는 Project/binding 중 무엇을 뜻하는지 남아 있으면 specification이 아니며 unresolved
user-owned outcome이다.
`WorkAuthorityBasis.exact_authority.source_evidence`는 exact authority를 주장하는 Source마다
accepted contract(reference), applicable Decision(identity), exact current-Goal user specification,
unique mechanical fact,
compatibility constraint, repository precedent/convention, recommendation/preference 역할과
source-grounded rationale를 보존한다. 기존 basis kind는 disposition의 authority 종류이고
Source role은 그 주장을 뒷받침하는 개별 Source의 실제 역할이다. 두 번째 authority system이 아니다.
Descriptive precedent 또는 compatible pattern은 새 public contract를 유일하게 정하지 않는다.
Precedent를 채택했다면 실제 current accepted contract의 adopting clause가 이 exact dimension을
왜 요구하는지 명시해야 한다. 각 selected/eliminated alternative의 Source는 해당 exact
contract reference/Decision identity/mechanical fact role과 연결되어야 한다. Related architecture
ownership, convention 또는 추천만으로 alternative를 제거할 수 없다. Source role/identity 변경은
기존 prospective authority chronology에 포함하며 rationale-only 수정은 authority 변경이 아니다.
 Agent-owned choice는 exact-authority
field를 받지 않는다. Current-task
delegation은 bounded verbatim delegation statement와 delegated scope를 caller에게 요구하고,
Goal/Source identity와 exact dimension/choice/consequence/effect boundary는 현재 bound Goal과
discovery에서 server가 정확히 파생한다. Inquiry-time delegation은 Decision identity만
요구한다. Exploratory uncertainty는 exact exploratory disposition과 bounded research/prototype/revisit
basis를 요구한다. Unresolved user-owned outcome은 open 상태에서 다른 settling authority를 금지하고,
해결 뒤에는 exact resolution Decision 하나만 받는다. Validation failure는 exact field path,
invalid value, allowed values, bound Goal/baseline identities와 다음 supported `draft` action을 함께
반환해 같은 invalid payload의 반복을 피하게 한다.

`draft`는 validator와 같은 closed schema variant owner에서 stable variant identity,
required/allowed/forbidden field, singleton enum과 caller semantic field를 투영한다.
14개 legal judgment variant 목록은 한 번만 제공하며 각 choice는 exact choice/alternative
identity, evidence state와 Source identity를 가진 ready-to-fill judgment에 연결된다.
Current Goal text와 current-host Source provenance도 한 번만 제공한다. Dimension scope,
consequence, residual-fork proof와 full discovery/interaction graph는 `candidate_inspect`에서
exact `candidate_id`로 읽는다. 이 optional filter는 기존 Candidate Inspection의
content/forgetting boundary를 그대로 적용하며 Project list bound 밖의 identity도 검사한다.

현재 authoritative `tools/list`의 `materiality_review.inputSchema`가 모든 nested field,
closed variant, required field, bound와 description의 단일 wire owner다. Draft는 이 전체
schema, 반복 explanatory checklist, choice별 Goal text나 full review graph를 복제하지
않는다. Learning participation/value/revision basis와 pre-write closure의 compact variant
field table도 같은 schema에서 파생한다. Interaction outcome, residual fork, authority,
delegation와 commitment의 full nested schema는 기존 tool inputSchema에 남는다.
별도 detailed contract tool, versioned decoder 또는 두 번째 review workflow는 없다. Host가 중첩 inputSchema를 `unknown`으로 축약하면 설치된
`volicord-mcp --tool-schema TOOL`이 같은 `tools/list` definition을 그대로 출력한다.
이 metadata 경로는 Runtime을 열거나 tool을 호출하지 않으며 별도 schema를 소유하지 않는다.
큰 definition은 로컬 JSON reader로 필요한 subtree만 검사한다. SessionStart는 설치된
MCP 실행 파일의 정확한 경로를 안내한다.

Discovery가 research/prototype evidence 부족으로 아직 credible alternative를 하나도
기록하지 못했으면 pending `research_required`/`prototype_required` Review만 empty alternative
accounting과 empty discretion counterfactuals를 허용한다. 서버는 저장과 readiness에서 실제
bound Discovery의 대안 집합과 정확히 비교하며, 이미 알려진 대안을 생략하거나 없는 identity를
만들 수 없다. 이 상태는 ordinary work를 계속 block하며 user Decision이나 구현 authority를
생성하지 않는다. Deferred/resolved/settling/agent-owned/delegated disposition에는 이 예외가 없다.

`record_request`는 current review가 없으면 discovery identity를 가진 `record`, 있으면
exact current review identity를 가진 `revise`를 prefill한다. Discovery/review revision,
required fields와 null semantic placeholders를 가진 `skeleton`을 함께 제공한다.
Caller는 `tools/list` inputSchema를 읽고, 각 choice에 legal variant의 fixed enum을 합친
뒤 모든 required semantic fields를 채운다. Record의 behavioral Context binding과
revise의 retained binding을 구분하며 모든 choice당 정확히 하나의 judgment를 제출한다.
Null placeholder는 제출 가능한 semantic truth가 아니며 validation은 이를 허용하지 않는다.
따라서 정상 record/revise는 malformed schema probe를 필요로 하지 않는다.
Discovery/Materiality schema rejection은 exact failing field/allowed enum 또는 forbidden variant
field와 supported draft action을 반환한다. Current retained discovery/review를 읽을 수 있으면
Materiality diagnostic도 actual bound Goal/baseline을 반환한다. Schema 이후의 insufficient
credible alternatives, invalid atomic/decomposed closure와 alternative-accounting Source mismatch는
Inquiry가 typed field location/choice identity를 보존하고 Operations/Host가 exact input field와
supported correction action으로 전달한다. Validation은 Source/authority invariant를 완화하지 않으며
failure가 Candidate mutation이나 work readiness로 보고되지 않는다.

Caller-supplied coupled-artifact validation also retains its safe typed input
location. A path assigned to two artifact categories reports the second
assignment's `assessments` entry and `disposition.repository_paths` in caller
order. Successful normalization may sort categories only after that validation;
storage/provider error chains remain private. A rejected binding changes no
Candidate; correction uses the current draft and existing authority checks.

Draft는 current blocking reason/next operation과 inspect skeleton, 여섯 artifact category,
current dimension/choice/alternative accounting state 및 interaction/result/closure identity를
제공한다. 예측 가능한 artifact와 실제 commitment의 의미는 caller가 현재 authoritative
inspection에서 판단한다. No-new closure가 user-owned outcome을 선택하거나 learning을
product authority로 바꾸는 일은 없으며 모든 기존 semantic validation을 유지한다.

MCP draft result는 text와 structured content를 합쳐 256 KiB 이하이며, shared compact
encoding의 structured budget은 80 KiB다. 비필수 behavioral Context detail만 stable
semantic omission으로 제한하고 canonical inspection basis를 제공한다. Required identity나
variant를 자른 불완전한 request를 반환하지 않는다. 극단적 identity/state 크기로 compact
complete draft 자체가 80 KiB를 넘으면 bounded structured error와 authoritative inspection
identity와 tools/list 기반 record/revise 조립 경로를 제공하며 unchanged draft retry를 안내하지 않는다.
Byte cap을 맞추려고 authority claim을 약화하거나 schema bound를 늘리지 않는다.

Current Goal 자체가 어떤 outcome을 user control로 남기거나 user가 choice를 retain한다고 밝히면,
older contract나 repository convention이 존재한다는 이유로 그 exact dimension을 agent-owned
implementation preference로 낮추지 않는다. Goal/source identity와 checklist는 deterministic하게
노출하지만 production은 prose keyword, regex, provider classifier 또는 hidden semantic inference로
ownership을 자동 판정하지 않는다. Semantic assessment의 품질은 active agent와 naturalistic
evaluation에 남고 production은 typed provenance, scope와 lifecycle invariant만 검증한다.

각 Materiality dimension은 final disposition보다 먼저 exact discovered choice에 대한
material-outcome ownership assessment를 가진다. Assessment는 alternatives 사이에서 달라지는
materially observable outcome, 그중 user-owned product outcome의 존재와 exact outcome, ownership
rationale와 current Source basis를 보존한다. User-owned outcome이 없다는 판단은 모든 materially
different alternative가 settled product behavior 안의 bounded implementation discretion에 남는 이유를
별도로 설명해야 한다. `AgentOwnedImplementationChoice`는 이 explicit agent-owned assessment와만
호환되며 `ImplementationPreference` 자체는 ownership evidence가 아니다.
`contains_user_owned_outcome = false`이면 `discretion_counterfactuals`가 모든 discovered
`(choice_id, alternative_id)`를 exactly once 포함해야 한다. 각 counterfactual은 caller/user/operator가
차이를 관찰할 수 있는지, 다른 대안과 비교한 observable effect 또는 private/mechanical equivalence,
current ownership Source identity와 그 source가 실제 허용하는 재량 boundary를 명시한다.
기존 bounded-discretion rationale는 관찰 가능한 차이가 왜 user-owned product policy가 아닌지
설명한다. 내부에서 구현한다는 사실은 소유권 근거가 아니다. Source-grounded boundary나 exact
authority가 없으면 active agent는 unresolved user-owned로 분류하고 affected work 전에 기존
Question/current-host Decision을 사용한다. Production은 대안/Source linkage와 typed completeness를
검증하며 observable boolean이나 effect category로 소유권을 자동 결정하지 않는다.
User-owned outcome이 있으면
exact fact/contract/Decision/delegation/exploration 또는 unresolved Question에 해당하는 기존 disposition을
사용한다. Effect category는 이 semantic review를 빠뜨리지 않게 하는 prompt일 뿐 자동 ownership
classifier가 아니다.

Destructive 또는 history-clearing choice는 canonical Question/Decision/Context Item/Checkpoint,
Session Candidate, rebuildable derived/local state, provider-retained state, Project identity와 clone
binding을 별도 outcome으로 검토한다. 삭제 뒤 복구 가능성, canonical forgetting과 local residue
cleanup, provider deletion의 분리도 함께 검토한다. Exact Goal/contract/Decision/delegation이 이 범위를
정하지 않으면 affected work는 Question-required다. Guarded confirmation은 이미 정해진 action/target/
effect/scope의 실행 권한일 뿐 이 Product scope를 선택하거나 Question을 terminal로 만들지 않는다.

- repository/environment fact
- already settled authority
- agent-owned implementation choice
- explicitly delegated implementation choice
- exploratory uncertainty
- unresolved material user-owned outcome

Public API semantics, CLI compatibility/exit behavior, observable failure policy,
privacy/external disclosure, security posture, user-visible default와 maintenance/support policy는
강한 discovery signal이다. Signal 자체가 user ownership을 정하지는 않지만 settled/delegated
disposition은 inspectable authority가 필요하다. Agent recommendation, implementation
preference와 library/convention은 user authority basis가 될 수 없다. Agent-owned implementation
discretion은 `implementation preference`로 명시하되 contract, Decision, delegation 또는
recommendation authority로 가장하지 않는다.

Bounded counterfactual로 다른 credible implementation이 externally observable contract,
durable effect, compatibility/support commitment, privacy/security posture 또는 다른 material
product outcome을 바꾸는지 확인한다. 바뀐다면 exact discovered choice에 적용되는 repository
fact, accepted contract, applicable Decision 또는 explicit delegation을 식별해야 한다. Overall
feature request 자체나 implementation preference는 subordinate difference를 settled로 만들지
않는다. Review는 discovery의 모든 `(choice_id, alternative_id)`를 exactly once accounting하고 각
alternative를 `selected`, `eliminated by repository/environment fact`, `eliminated by accepted
contract`, `eliminated by applicable Decision`, `unresolved` 중 하나로 기록한다. Elimination은 그
status가 요구하는 exact fact, contract reference 또는 Decision identity와 Source provenance를
가져야 한다. Settling disposition은 choice마다 하나만 selected이고 unresolved가 없어야 하며,
별도 free-text remaining-alternative count/list는 authoritative truth가 아니다. Multiple
implementations라는 사실만으로 user ownership을 만들지는 않지만, 다른 exact authority가 없는
material outcome은 unresolved user-owned lifecycle로 보낸다.

Materiality scope inspection이 바로 앞의 fresh Review observation을 사용할 때는 현재
repository inventory/Source/Project와 Git worktree observation이 그 snapshot과 동일함을
다시 확인한다. 이 동등성이 성립하면 별도 Analysis Snapshot을 게시하지 않고 같은
identity로 prospective scope를 bind한다. 변경 또는 확인 불가 상태는 기존처럼 fresh
analysis를 게시한 뒤 authority와 late path를 평가한다.

첫 authoritative review는 exact baseline과 fresh review observation 사이 meaningful repository
delta가 없어야 한다. 이 transition은 typed Local Operations path만 만들 수 있으며 generic
Candidate submission으로 timing을 주장할 수 없다. Timely first review 뒤 exploratory research나
prototype evidence가 기존 alternatives의 authority/evidence assessment를 바꾸면 같은 Review
Candidate revision으로 재검토한다. Alternative identity 집합 자체가 바뀌면 원래 Goal/baseline의
새 Discovery와 그에 연결된 새 Review를 append하며 이전 기록을 수정하거나 relabel하지 않는다.
Maintained baseline/current fingerprint evidence가 dimension의 affected path 변경 뒤 disposition,
authority anchor, blocking readiness 또는 affected-scope applicability 변경을 증명하면 Review는 late
work-authority revision과 exact changed path를 보존한다. Delegated에서 repository fact/agent-owned로
바꾸거나 evidence-required exploratory/learning blocker를 ready로 바꾼 경우도 같은 prospective
경계다. Current truthful state와 필요한 Question/current-host Decision은 계속 기록할 수 있지만
earlier affected work를 certify하지 않으며 그 Review는 그 work의 ready-for-work나 Checkpoint authority로
돌아가지 않는다. Rationale, summary 또는 authority/readiness/applicability를 바꾸지 않는 metadata
revision은 late marker가 아니다.
Path/scope chronology를 deterministically correlate할 수 없으면 durable violation을 만들지 않고 host
guidance가 같은 prospective limit를 명시하며 naturalistic rollout validation이 operation order를 판정한다.
Restart는 current Candidate revision과 canonical Question/Decision state에서 workflow를 다시
평가하고 unresolved state를 ready로 바꾸지 않는다.

Shared work-readiness result는 current stage, overall disposition, next required Volicord action,
blocking 여부, reason/basis, satisfied requirements와 unresolved requirements를 제공한다.
`ready_for_work`는 current Goal/baseline review가 timely하고 모든 dimension의 evidence가 current이며
unresolved user-owned, evidence-required exploratory dimension 또는 active required Learning
Deliberation이 없고 current review에 bounded executable work scope가 bind되었을 때만 가능하다.
Descriptive `affected_scope`는 material outcome을 설명하고 executable scope를 암묵적으로 만들지
않는다. Existing `materiality_review.inspect(paths, components, work_contexts)` transition이 exact
current dimension set에 typed scope를 보존한다. 같은 transition은 implementation, focused tests,
public/internal documentation, changelog/release notes, schema/snapshot/generated artifact, other
repository-owned artifact를 각각 exactly once 검토한다. Included category의 path는 executable paths를
exactly partition하고, `no_coupled_artifact`도 repository inspection에 근거한 rationale를 요구한다.
`materiality_closure`는 closed `no_new_material_outcome` 또는 `new_material_outcome` variant다.
No-new는 concrete `commitments`를 요구한다. 각 commitment는 stable plan-local identity,
observable/durable description과 exact planned artifact paths를 가지며 current authority dimension/
choice/alternative 또는 reviewed interaction/result identity에 bind된다. Eliminated alternative,
unknown identity, outside-scope interaction을 material commitment authority로 사용하면 No-new를
유지하지 않고 같은 atomic inspect에서 `new_material_outcome`으로 전환해 scope를 제거한다.
Source-settled interaction은 fixed result와 current Source를 사용하며 별도 Question을 요구하지 않는다.
각 planned commitment의 required `temporal_effect`는 existing `temporal_and_lifetime` outcome의
exact fixed result identity에 bind된 `no_temporal_change`와 bounded rationale 또는
`reviewed_temporal_outcome`의 exact outcome/result identity를 가진다. Concrete timestamp/lifetime
preservation/reset/renewal은 후자를 사용한다. Temporal reference는 current `temporal_and_lifetime`
axis의 applicable result여야 하고 primary `outcome_binding`과 동일 result를 요구한다. Choice binding은
그 alternative의 atomic temporal comparison이 같은 result를 보존해야 한다. Source-settled result와
모순, unknown/wrong-axis/outside-scope reference, temporal commitment를 private label로 대체하거나
applicable temporal choice를 no-change로 생략하면 No-new를 `NewMaterialOutcome`으로 바꾸고 기존
rediscovery → new Materiality Review를 요구한다. Private equivalence는 전체 reviewed graph의 결과를
보존한다는 기존 contract이며 새로운 temporal result의 authority가 아니다. Later authority는 기존
prospective chronology를 그대로 따르며 earlier writes를 소급 authorize하지 않는다. Temporal relevance,
scenario completeness와 cited Source가 실제로 preservation을 요구하는지는 active-agent/independent-human
review에 남는다. Production은 prose keyword로 temporal consequence나 user ownership을 추론하지 않는다.
`outside_affected_scope`의 fixed temporal result는 실제 temporal selection이 없는 commitment가
그 result를 보존한다는 basis로만 사용할 수 있다. 새 maximum age, expiry 또는 lifetime policy를
authorize하지 않으며 그런 commitment는 applicable reviewed result가 없으면 rediscovery가 필요하다.

모든 planned path는 commitment 또는 explicit `private_equivalent` assertion으로 account한다.
Private equivalence는 entire current server-bound review graph의 모든 material result를 보존한다는
bounded assertion이며 새 observable/durable branch를 정하는 authority가 아니다. Server가 exact
review/discovery/current dimension/Source identity를 bind하므로 별도 private authority certificate는 없다.
Active agent는 concrete plan의 실제 observable 결과가 선택한 identity에 대응하는지 판단하고,
private라는 label로 material commitment를 숨길 수 없다. Production은 text similarity로 이 semantic
truth를 추론하지 않고 current graph identity/alternative compatibility, exact plan scope와 chronology를 검증한다. New는 새 independent `outcomes`와 발견 rationale를 요구한다. Free-text-only
reassessment decoder는 없다. Inspect의 단일 atomic transition은 exact normalized path/component/
work-context scope와 여섯 artifact assessment, current dimension set, review identity/revision,
Discovery identity, current repository inspection snapshot 및 current review/discovery/inspection Source
basis를 하나의 retained binding에 보존한다. 별도 detached closure certificate나 authority를 caller가
발급하지 않는다. 같은 request에 붙인 typed assertion은 그 exact plan에만 적용된다.
Authority/readiness meaning revision은 binding을 invalidate하므로 current authority에서 다시 inspect한다.
New-outcome report는 기존 binding을 제거하고 pending pre-write reassessment를 restart 뒤에도 보존한다.
그 review를 no-new prose나 ordinary revise로 clear하지 못하며 maintained Engineering Choice Discovery
record → Materiality draft/record → 필요한 authority resolution → inspect로 되돌아간다.
Draft는 현재 review의 inspect prefilled identities/skeleton과 양쪽 closure variant를 제공하며
full nested input schema는 기존 `tools/list`에서 읽는다. Normal caller는 malformed probe 없이 draft → record/revise → draft → inspect한다.
Pending report는 executable scope가 아니며 host output도 둘을 구분한다.
Predictable coupled artifact는 first write 전에 포함해야 하며 나중에 발견한 artifact는 그 artifact의
first write 전 prospective rebind만 허용한다. 새 material product outcome을 발견하면 path-only expansion이
아니라 Materiality를 먼저 재평가한다. Repository root는 편의를 위한 scope가 아니다.
Repository-relative parent path는 descendant를 cover하지만 component와 work context는 exact match다.
Material dimension/scope expansion은 binding을 invalidate하며 baseline 뒤 이미 변경된 path를 뒤늦게
추가해 earlier work를 authorize할 수 없다.
Checkpoint scope evaluation은 deterministically 알 수 있는 uncovered changed path, component와 work
context를 모두 수집하고 current executable scope, review/binding basis와 maintained next action을 한
번에 반환한다. Scope mismatch를 수집해도 Goal/baseline, Decision applicability, chronology, revisit,
verification과 truthful work-state 검사는 생략하거나 success로 바꾸지 않는다.
이 result는 일반 file/command admission이 아니다.

Fresh resume baseline에서 새 material choice가 발견되지 않았다는 이유만으로 기존 choices를
`choices=[]`로 지우지 않는다. Host workflow는 retained Candidate inspection을 먼저 가리킨다. Continued bounded work가 있으면
caller는 prior stable choice identities를 fresh Goal/baseline/repository Source와 current scope에 대해
재평가하고, prior non-empty choices가 그대로 applicable하며 additional choice가 없다는 결론을 current
evidence로 한 번 record한 뒤 Materiality draft/review로 진행한다. Completed state를 read-only로
inspection/verification할 뿐 bounded work가 계속되지 않으면 Discovery나 Checkpoint를 제조하지 않는다.
처음부터 Source-grounded no-fork였던 Goal은 같은 완전한 category/interaction 검토를 fresh
basis에 대해 수행할 수 있다. 모든 경로는 empty payload를 success로 인정하지 않으며 기존
inspect/record/read-only operation을 사용한다.

### Learning participation, assessment와 Deliberation

Materiality Review는 bounded work/session에 `inactive` 또는 `active` learning participation을
보존한다. Active는 exact current-host user-turn Source와 그 turn에 포함된 non-empty verbatim
statement가 필요하고, 그 statement와 일치하는 canonical Learning 또는 Preference Context identity를
Review의 behavioral Context basis에 함께 bind한다. Authority, Question behavior, learning interruption
또는 bounded work를 바꾸는 Constraint도 같은 basis에 포함한다. Basis는 exact Context identity들과
completeness rationale를 보존하며 Goal role은 받을 수 없다. 따라서 한 turn의 전체 text를 두 번째
broad Goal로 복제해 Learning/Preference/Constraint 의미를 보존하는 것은 supported decomposition이
아니다. Proficiency, behavior, conversation style, prior choice나 explanation depth로 추론하지 않는다.
Review revision은 state를 바꿀 수 있지만 Project/Goal/baseline 밖의 영구 preference로 승격하지 않는다.

Explicit participation은 `Learning`이라는 단어의 사용 여부가 아니라 current request 전체의
의미로 평가한다. 중요한 대안과 trade-off를 함께 검토하고 판단 과정을 이해하려는 bounded
요청은 그 exact Source/statement와 일치하는 Learning 또는 Preference Context로 보존한다.
일반 code/tests/docs 전달이나 결과·한계 보고만의 요청에서 participation을 추론하지 않는다.
Active participation과 각 dimension의 learning value는 독립적이며, 모든 dimension이 routine인
경우에도 명시된 participation과 재개 시 복구할 Context를 없애지 않는다.

Active participation의 각 dimension은 `learning_authority.assessed`로 learning request가 없어도
해당 material outcome이 independently user-owned인지를 명시적으로 판단한다. Closed assessment는
independent-user-authority boolean, exact current choice identities와 material outcomes, non-empty
Source-grounded counterfactual rationale와 current ownership Sources를 보존한다. Ownership assessment와
모순되거나 다른 choice/outcome의 assessment를 재사용하면 review를 거부한다. Inactive participation은
`inactive`를 사용할 수 있고 withdrawal 뒤 기존 assessed basis를 audit용으로 유지할 수 있다.
Independent authority가 false면 learning selection은 canonical product Decision authority가 될 수 없다.
해당 dimension의 Question binding, current identity-linked Question response와 Decision-based authority를
거부한다. Agent discretion, exact current-task delegation, repository fact 또는 accepted contract는 각자의
기존 contract로 검증한다. Separate public product policy가 independently user-owned이면 별도 dimension의
normal Question/current-host Decision lifecycle을 유지하며 learning response가 이를 대신하지 않는다.
"help me choose", "teach me", "think through" 같은 문구는 ownership evidence나 classifier가 아니다.
Assessment의 Source/choice/outcome/ownership 변경도 기존 prospective authority chronology를 따른다.
MCP judgment의 `learning_authority`는 state와 semantic boolean/rationale/Source만 받으며 current
choice/outcome binding은 같은 judgment에서 server가 파생한다. Compact draft는 같은 inputSchema에서
`learning_authority_input_alternatives` field table을 한 번 투영하며 full review를 반복하지 않는다.

각 discovered dimension은 authority와 별도로 `routine` 또는 `deliberation-worthy` learning value를
가진다. Deliberation-worthy는 consequence significance, future engineering problem에 대한
transferability와 non-obvious trade-off의 bounded evidence를 모두 요구한다. 또한 active agent는
"user가 이 choice에 참여하지 않으면 user가 요청한 어떤 meaningful transferable understanding을
잃는가?"라는 interruption counterfactual과 full current Goal/Source에 있는 bounded learning 및
non-interruption scope와의 일치를 명시한다. 두 credible alternatives가 존재하거나 설명할 수 있다는
사실만으로 deliberation-worthy가 되지 않는다. Small wording, test fixture/synchronization, private
naming/helper detail은 requested learning scope 안에서 consequence와 transferable/non-obvious trade-off를
실제로 만족하지 않으면 routine이다. Credible alternatives는 Engineering Choice Discovery에서 온다.
User-owned dimension은 learning value와 무관하게 기존
Question/Decision path를 사용한다. Settled fact/contract와 routine detail은 learning blocker를 만들지
않는다.

검증을 시작하기 전에 사용자의 요청 전체에서 대안 비교, 판단 위임, 직접 참여의 범위를 각각 확인한다.
설명과 관측 결과의 대조로 요청한 이해를 제공할 수 있으면 위임 범위에서 작업을 이어가고, 근거가 되는
차이를 설명한다. 예를 들어 기존 구현이 이미 요청한 동작을 제공하면 추가 구현 선택을 만들지 않고
검증할 수 있다. 직접 참여를 기다릴 만큼 중요한 미해결 선택은 어떤 학습이 사전 참여 없이는
충족되지 않는지 근거와 함께 명시한다. 위임된 범위 안에 그런 선택이 실제로 있으면 기존 Learning
Deliberation 경로를 사용한다.

한 번 `deliberation-worthy`로 기록된 dimension은 agent가 implementation을 선택했다는 이유만으로
`routine`으로 낮출 수 없다. Downgrade는 exact dimension에 bind된 supported revision basis를 요구하고
prior/current assessment와 revision Analysis Snapshot을 Candidate에 보존한다. Supported basis는 current
Source-backed repository/research evidence가 credible trade-off를 제거한 경우, current Source-backed
prototype evidence가 uncertainty를 routine fact로 해소한 경우, 또는 exact current-host user-turn의
verbatim statement로 user가 learning participation을 withdraw/narrow한 경우다. 이 revision은 user
Decision을 만들지 않으며 agent preference, selected implementation이나 Learning Deliberation 회피는
basis가 아니다. Unsupported revision은 mutation 전에 거부하므로 prior deliberation-worthy state와
pending Learning Deliberation route가 유지된다.

같은 Project/Goal/retained pre-work baseline에서 Review Candidate를 재생성해도 이 경계는
유지된다. Inquiry는 retained Review/Discovery의 stable dimension과 discovered-choice identity
set, 실제 Engineering Choice/alternative identity 및 consequence, decomposition, Source,
effect category, relationship와 evidence state를 결정적으로 비교한다. Dimension의 material
outcome/consequence와 ownership도 일치해야 하며 dimension ID만으로 동등성을 추론하지 않는다.
표현용 summary와 descriptive affected path는 identity가 아니다. 나머지 evidence의 차이 또는
누락은 동등한 completion의 증거가 아니며 narrative similarity를 사용하지 않는다.
동등한 최신 retained Review의 deliberation-worthy dimension을 routine/inactive로 초기화하는
새 submission은 거부한다. Supported downgrade는 기존 `learning_value_revision_bases`를 가진
prior Review revise로 먼저 보존하고 successor가 effective state를 이어받는다. Active learning
requirement를 inactive로 바꾸는 revise도 exact current-user withdrawal을 요구하며 research나
agent preference만으로 participation을 끄지 않는다. 새 submit field나 별도 history schema는 없다.

Materiality draft와 workflow guidance는 이 독립성을 `authority_learning_routing`으로 기계 판독
가능하게 노출한다. Learn, alternatives 비교, implementation 전 reasoning 또는 학습을 위한
implementation approach 선택 요청 자체는 user-owned product authority의 증거가 아니다. Active
agent가 credible alternatives의 material-consequence counterfactual과 exact authority를 의미적으로
평가한다. Production은 typed provenance, identity, scope, freshness, lifecycle과 allowed transition만
결정적으로 검증하며 keyword/regular-expression ownership detection, prompt classifier 또는 provider
semantic classifier를 사용하지 않는다.

Materiality draft는 현재 Goal 원문에 연결되는 사용자 턴 Source와 Learning 또는 Preference
원문을 실제로 포함하는 사용자 턴 Source를 정확히 표시한다. Discovery의 선택별 범위와 대안
식별자를 함께 제공한다. 이 정보는 입력 근거이며 위임 여부와 결과 소유권은 별도로 판단한다.
Record 및 revise에서 의미 검증이 실패하면 검사한 제출 필드 경로와 같은 Discovery의 draft
호출에 필요한 식별자를 반환한다.

When a user-visible default is a material dimension, compare the existing
default with viable changed defaults and the explicit path to alternate
behavior. Account for caller compatibility and measured evidence limits before
presentation. A response that adds a new alternative retains its exact user
statement and triggers reassessment of the affected scope. Its text cannot map
to a different presented alternative. Separately assess meaningful agent-owned
learning opportunities even when the same Work needs a public-contract Question.

Active participation에서 agent-owned 또는 explicitly delegated agent choice가
deliberation-worthy일 때만 exact review dimension에 bind된 `Learning Deliberation` Session
Candidate가 필요하다. 최초 `awaiting_initial_response` state는 problem, established facts, discovered
choices, alternatives와 consequences를 제공하지만 round나 agent recommendation을 포함하지 않는다.
이 stage의 workflow guidance는 learner selection을 bounded learning/implementation basis이자
`canonical_decision: false`로 표시하고, 그 selection만 기록하기 위해
`candidate_manage.submit_question_from_materiality` 또는 `decision_record`를 사용하지 말라고
명시한다. 반대로 genuine user-owned material outcome은 active learning 여부와 무관하게 처음부터
Question/current-host Decision path에 남는다.
Transition은 다음 ordering을 따른다.

1. current-host user가 select, delegate, skip 또는 research/prototype를 요청하고 rationale를 선택적으로 남긴다.
2. select 뒤에만 agent feedback과 recommendation을 기록할 수 있다.
3. feedback 뒤 selected alternatives를 current bounded implementation basis로 complete하거나 explicit
   current-host reconsideration으로 다시 연다.

Delegate와 skip은 즉시 terminal non-Decision state이며 research/prototype request는 evidence-required
state다. 어느 learning-only state도 canonical Decision을 만들거나 user-owned authority blocker를
해결하지 않는다. Pending/feedback/reconsideration state는 restart 뒤에도 learning blocker이고,
completed/delegated/skipped만 affected work를 해제한다. Durable lesson이 Recall에 필요하면 별도 explicit
user Source를 가진 기존 `Context Item` role `Learning`을 사용하며 Candidate content에서 permanent
learner profile을 추론하지 않는다.

Learning interaction state와 explanation-basis availability는 서로 다른 사실이다. Selection,
delegate 또는 skip이 기록되었거나 terminal state가 되었다는 사실은 그 자체로 useful explanation
basis가 available하다는 뜻이 아니다. Read projection은 retained problem, established facts, actual
choice/alternative와 technical consequence, affected code/design scope, Source와 Analysis Snapshot,
selected/delegated/skipped outcome, user rationale, agent feedback/recommendation 및 remaining uncertainty를
별도 `available`/`degraded`/`unavailable` explanation basis로 노출한다. 이 basis는 source-grounded
material이며 generated interpretation이나 canonical Decision이 아니다. Volicord는 identity,
grounding, completeness gap과 typed availability를 검증하지만 arbitrary final prose의 교육 품질이나
사용자의 실제 이해를 deterministic하게 판정하지 않는다. 그 basis를 목적과 요청 깊이에 맞는 설명으로
구성하는 일은 active agent의 책임이다.

동등한 successor Review는 retained prior Learning Deliberation의 completed/delegated/skipped
state를 기존 satisfied requirement와 learning Candidate identity로 재사용할 수 있다. 현재
Discovery, prior retained Review/Discovery와 Deliberation에 보존한 실제 choices 모두 위의
동등성 검사를 통과해야 한다. Current participation은 current user Source로 검증하되 같은 학습 참여를 다시 기록한 Source ID
변화 자체는 새 requirement가 아니다. Learning assessment의 requested principle, trade-off,
counterfactual와 scope alignment는 같아야 한다. Pending/research/reconsideration branch가 하나라도 남아 있으면
older terminal completion으로 덮지 않는다. Current Review의 직접 연결된 learning도 실제
current choices를 다시 검증한다. 재사용은 non-Decision learning satisfaction이며 독립적인
user-owned outcome을 해제하지 않는다.

같은 stable choice의 predictable coupled test/document/artifact path 확장은 그 자체로 새
학습 outcome이 아니다. Descriptive path 비교를 completion identity에 넣지 않되 executable
scope는 기존 prospective artifact/materiality closure를 다시 통과해야 한다. 새로운 material
outcome, typed choice/alternative 또는 consequence는 기존 Discovery/Materiality 계약으로
표현하며 old learning completion을 상속하지 않는다.

User-owned dimension을 Question Candidate로 옮길 때 review의 Source와 affected scope를 재사용하고
stable dimension scope token을 추가할 수 있다. 그 helper는 Candidate만 만들며 research,
duplicate/materiality readiness, promotion, frontier, explicit current-host response와 Decision
invariant를 우회하지 않는다. Resolution Decision은 same dimension token과 current applicability,
exact current-host response provenance를 모두 만족해야 한다.

MCP `question_candidate`는 질문 후보 제출, research 추가, 준비 완료, 승격에 쓰는
출처 검증이 유지되는 추가·전이 경로다. 삭제, dismiss와 기존 Question의 supersession은
승인이 필요한 `candidate_manage`에서 수행한다. 기존 호출의 receipt와 workflow 의미는
유지하며, 캠페인 수집기는 양쪽의 같은 질문 후보 동작을 같은 근거로 해석한다.

`DelegatedImplementationChoice` label만으로는 authority가 생기지 않는다. Current-task
경로는 unrelated 또는 stale user turn, Goal basis에 없는 Source, agent-authored Context,
recommendation, convention과 implementation preference를 거부한다. Inquiry-time 경로는
delegation Decision과 exact response provenance를 계속 요구한다. Accepted contract나
일반 Decision으로 이미 정해진 outcome은 `SettledAuthority`로 남으며 delegated
disposition으로 재분류하지 않는다.

Current-task explicit-delegation evidence는 Goal Context identity, exact current-host user-turn
Source identity, non-empty bounded verbatim statement와 bounded affected scope를 하나의 typed
meaning으로 보존한다. 같은 statement가 여러 dimension을 실제로 포괄하면 각 dimension이 그
shared evidence와 포괄 scope를 inspectable하게 연결하고, 그렇지 않으면 dimension마다 별도
evidence가 필요하다. Research/prototype evidence, accepted contract, applicable Decision,
agent recommendation, library/convention과 implementation preference는 이 evidence를 대신하지
않는다. Inquiry-time delegation Decision과 current-task evidence를 같은 dimension authority로
혼합하지 않는다.

Production은 exact current user provenance, verbatim inclusion, current Goal identity,
freshness, dimension/work scope containment과 상충 authority representation 부재를 결정적으로
검사한다. 이 검사는 arbitrary natural-language prose가 semantic하게 진짜 위임인지 판정하는
classifier가 아니다. Provider call, keyword/regular-expression grammar, English-only heuristic 또는
숨은 semantic inference를 authority로 사용하지 않는다. Frozen task의 해당 문구가 실제로 그
choice를 위임하는지에 대한 semantic quality는 naturalistic Phase 8 evaluator가 관찰한다.

## 5. Question presentation

Frontier의 각 Question은 최소 다음을 함께 표시한다.

- Question identity와 displayed revision
- why it matters now와 material scope
- established facts와 Source/capability/freshness
- displayed alternatives와 각 consequence
- trade-offs, uncertainty, known limits와 omitted evidence
- prerequisite/outcome context와 answer가 여는 다음 branch
- 선택 외의 가능한 disposition: delegation, research, prototype, deferment 또는
  out-of-scope

Initial MCP Frontier는 현재 QuestionPresentation의 material scope, Source/capability/freshness를
가진 established facts, alternatives, trade-offs, uncertainty, known limits, exact prerequisite
revision/outcome/Source context, allowed non-choice dispositions와 answer-unlocks를 모두 전달한다.
Recommendation/rationale는 여기에 포함하지 않는다.

Current host adapter는 실제 Frontier 결과를 표시할 때 Question identity/revision, exact alternative
keys, Project와 host session을 묶은 opaque session-local presentation receipt를
만든다. 이 receipt는 canonical Question/Decision state가 아니며 Frontier의 read semantics를 바꾸지
않는다. Current-host response path는 caller가 다시 조립한 displayed basis가 아니라 이 receipt를
요구한다. Receipt가 없거나 다른 Question/Project/revision에 쓰였거나 canonical Question이 그 뒤
stale, superseded 또는 terminal이 되면 Decision transition은 실패한다. Frontier batch의 각 Question은
독립 receipt를 가지며 한 user turn이 여러 Question에 답하는 기존 batch semantics는 유지한다.

`Agent Recommendation`은 Question revision에 연결된 agent-authored basis이며 user choice와
별개다. Canonical Question은 이 basis를 보존하지만 initial Frontier presentation은 recommendation과
recommendation rationale를 user의 첫 reasoning/choice 전에는 노출하지 않는다. Exact current-host
response가 Decision으로 성공한 뒤에만 같은 canonical recommendation을 post-choice feedback으로
표시할 수 있다. Displayed alternative 또는 stored recommendation이 바뀌면 response가 참조할
revision도 바뀐다. Recommendation batch adoption은 각 Question identity/revision과 명시적으로
연결된 user response일 때만 개별 Decision transition으로 해석한다.

## 6. Current-host User Response Source

`User Response Source`는 현재 active host interaction의 explicit user turn을 가리키는
canonical Source다. Inquiry response로 인정하려면 다음을 확인할 수 있어야 한다.

- Project, host와 active session context
- exact user-turn identity
- 응답 대상 exact Question identity와 displayed revision
- user가 실제로 제출한 bounded response basis
- response time/order와 adapter observation provenance

Past conversation, inferred preference, agent paraphrase, 다른 interface의 미연결 input,
provider output과 일반적인 “좋아요”는 이 Source를 대신하지 않는다. 같은 user turn이
여러 Question에 명시적으로 답할 수는 있지만 각 Question identity/revision linkage를
독립적으로 확인한다.

### Host selected-answer input

For MCP `decision_record`, `user_turn` is the exact selected user's answer:
plain response text, or the selected `request_user_input_async` reply's `answer`.
The caller must select by the actual `questionItemId` request call identity and
question index, and supply those coordinates as `async_reply`. It must verify
request acceptance, Question linkage, same raw session and temporal order before
recording. An accepted request may precede its reply in a different actual host
turn. Preserve both turn identities; the unique latest reply must belong to the
current Decision invocation's turn. A complete reply envelope may have only terminal
ASCII space/tab/CR/LF transport suffixes; preserve its original bytes and report
suffix removal separately from answer-text comparison. Missing, duplicate,
malformed, stale, replayed, ambiguous or cross-request
responses leave authority unresolved. Host rejects XML-like envelopes in this
answer field; it does not parse caller envelopes into authenticated responses.

MCP has no authenticated raw-event channel. The returned `user_response_host_session`
binds server-generated session correlation to the persisted answer Source; it is
separate from raw host session/task identity. The returned `async_reply` reference
is explicitly caller-supplied correlation, not user-authority attestation. The
canonical response Source contains exactly `user_turn`; response relation, Decision
and history witness use that same Source identity. The original envelope stays
inspectable in the original host rollout, separately from canonical selected-answer
content. No new canonical entity, transport parser in the kernel, reconstructed
answer, recommendation, or inferred consent is introduced. An independent evaluator
must prove the actual request/reply and all persisted canonical bindings.

## 7. Response Interpretation과 Decision 생성

`Response Interpretation`은 user-turn Source를 Question의 displayed alternatives 또는
terminal disposition에 mapping하는 bounded inquiry meaning이다. 새 core entity가
아니며 user text를 rewrite하거나 user rationale를 생성하는 authority가 아니다.

### Decision이 되기 위한 조건

User response가 canonical `Decision`을 만들려면 다음을 모두 만족한다.

- exact current-host User Response Source가 존재함
- 같은 host session의 maintained Inquiry presentation receipt가 exact Question revision과 displayed
  alternative basis를 증명함
- Source가 exact current Question identity와 displayed revision을 가리킴
- Question이 아직 response를 받을 수 있고 Project/scope가 일치함
- explicit choice 또는 explicit delegation을 모호하지 않게 mapping할 수 있음
- user rationale가 있다면 응답과 구분하여 그대로 Source-linked basis로 보존함
- 당시 displayed alternatives, canonical Agent Recommendation, uncertainty와 Source basis를
  추적할 수 있음
- resulting Decision applicability와 Question outcome이 일치함
- Decision의 work scope가 `project_wide`, exact current Goal Context identity의
  `work_item`, 또는 명시적 `unresolved`로 기록됨

Explicit choice는 Question outcome `answered`와 `answers` relation을 만든다. Explicit
delegation은 delegation Decision과 `delegated` outcome을 만들 수 있다. Research,
prototype 필요, deferment, scope exclusion과 supersession은 Question을 terminal로
만들 수 있지만 user choice/delegation 조건이 없으면 Decision으로 위조하지 않는다.

### Rejection

다음 input은 canonical transition 없이 거부하거나 clarification Candidate로 남긴다.

- displayed revision보다 오래된 stale response
- Question identity가 없거나 다른 Project를 가리키는 response
- 여러 alternative/outcome으로 해석 가능한 ambiguous response
- 이미 terminal/superseded된 revision에 대한 response
- agent recommendation을 user response로 재전송한 input
- host/session/user-turn provenance를 확인할 수 없는 input

Rejection은 Source/Decision/Question 일부만 성공한 것처럼 보고하지 않는다. 새 current
revision을 다시 표시하거나 ambiguity를 명확히 해 달라고 요청할 수 있지만 기존
Question의 의미를 추측으로 바꾸지 않는다.

Required Question Candidate submission/promotion, Frontier presentation 또는 Decision
transition이 rejected, unavailable 또는 failed이면 해당 material authority는 계속 unresolved이고
`question_required`/blocking이다. Host는 exact failed action과 retry 가능한 canonical next action을
보고한다. 일반 prose/chat, 별도 Context Item, agent가 요약한 선택, Guarded confirmation 또는 작업을
진행했다는 사실은 `Question Candidate → Question → current Frontier presentation receipt →
current-host response → Decision`을 대신하지 않는다. 정상 복구는 실패 지점의 supported action을
재시도한 뒤 canonical Decision을 Materiality Review에 적용하며, 그 전에는 ready-for-work나
Checkpoint success를 만들지 않는다.

## 8. Abstract atomic response boundary

한 response가 Decision을 만드는 logical operation은 최소 다음 네 meaning을 하나의
atomic boundary로 취급한다.

1. current-host User Response Source의 존재와 linkage
2. exact Question revision에 대한 Response Interpretation
3. provenance/applicability를 가진 Decision 생성
4. Question의 `answered` 또는 `delegated` transition

모두 관찰 가능하게 성공하거나 어느 것도 canonical success로 남지 않아야 한다.
Crash/retry 뒤 같은 response가 duplicate Decision을 만들거나 Question만 terminal로
남아서는 안 된다. User turn 하나가 여러 Question에 답하면 각 Question 단위의
atomic meaning과 전체 결과를 구분해 보고한다.

이 요구는 transaction, API, storage, event, lock 또는 idempotency mechanism을
선택하지 않는다. Production implementation은 이 invariant를 atomic commit 또는
동등하게 검증된 repair/idempotency behavior로 만족하고 later failure validation에
근거를 남겨야 한다.

### Canonical forgetting 중 Candidate boundary

Canonical Source 또는 Question forgetting이 commit되면 Inquiry owner는 전달받은
`CanonicalInvalidation`과 관련된 Candidate content를 idempotently cleanup한다. Cleanup과
destructive residue post-check가 아직 완료되지 않았으면 Candidate Inspection read basis는
관련 Candidate identity를 explicit withholding으로 표시하고 content, question research
basis와 bounded summary를 반환하지 않는다. 이 read barrier는 Candidate disposition을
조용히 바꾸지 않는다. 관련 Question Candidate promotion은 repair가 끝날 때까지
차단되며 unrelated Candidate lifecycle과 content는 유지된다.

## 9. Terminal outcome

Canonical Question의 terminal outcome vocabulary는 다음과 같다.

| Outcome | 의미 | Decision requirement |
|---|---|---|
| `answered` | user가 exact current revision에 명시적 choice를 제공함 | user Decision 필수 |
| `delegated` | user가 bounded choice를 agent/implementation owner에게 명시적으로 위임함 | delegation Decision 필수 |
| `resolved_by_research` | repository/environment Source가 선택 질문 없이 필요한 fact를 해결함 | user Decision을 만들지 않음 |
| `requires_prototype` | 대화/현재 evidence로 결정할 수 없어 prototype evidence branch로 전환함 | user Decision을 자동 생성하지 않음 |
| `deferred` | 이유, scope와 revisit basis를 보존하고 현재 답변을 의도적으로 미룸 | user Decision을 자동 생성하지 않음 |
| `out_of_scope` | 현재 Project/work scope에서 다루지 않기로 branch를 닫음 | user Decision을 자동 생성하지 않음 |
| `superseded` | upstream outcome, 동일 material meaning 또는 후속 Question/Decision이 이 branch를 대체함 | 대체 basis가 필요하며 user Decision을 자동 생성하지 않음 |

`answered`는 accepted Q1의 decision branch를 canonical Question outcome vocabulary로
표현한 이름이며 새 product choice가 아니다. Terminal outcome은 Question이 현재
답변을 기다리지 않는 이유다. 모든 outcome이 같은 dependent branch를 열거나 모든
outcome이 Decision을 만든다는 뜻이 아니다.

## 10. Inquiry round, persistence와 pause/resume

한 Inquiry round는 같은 frontier에서 표시한 independent Question들과 그 response,
research 또는 disposition 처리의 bounded unit이다.

- 다음 frontier를 표시하기 전에 각 accepted transition과 Source basis를 canonical로
  보존한다.
- Partial round는 성공한 Question과 실패/거부된 Question을 구분하며 전체 성공으로
  표현하지 않는다.
- Required transition failure는 open Question requirement를 유지하고 ordinary 대화의 후속 문장을
  terminal response로 추론하지 않는다.
- User가 pause하면 current canonical Question/Decision state를 먼저 보존한다.
- 사용자의 답이 기존 대안에 포함되지 않아 질문을 다시 구성했다면 새 질문과 답변을
  그 자체의 기록으로 남긴다. 후속 Decision이 같은 Work에 속하고 이전 질문을 완전히
  대체할 때 호스트는 `candidate_manage`의 `supersede_question`으로 이전 revision과
  근거를 명시한다. 새 Decision의 실제 응답 Source가 대체 전이의 근거다. 독립된 다른
  질문은 열린 상태를 유지한다. 재시도는 같은 질문·revision·근거의 전이를 재생한다.
- Resume은 persisted frontier list를 replay하지 않고 current canonical state에서
  frontier를 deterministic하게 재계산한다.
- Already `answered`, `delegated` 또는 다른 terminal outcome인 material meaning을
  wording만 바꾸어 다시 묻지 않는다.
- Question/round 수에는 고정 상한을 두지 않는다. 모든 material branch가 terminal이
  되거나 explicit pause할 때까지 진행할 수 있다.

Process/session 종료 뒤에도 exact Question revisions, Source linkage, Decisions,
terminal outcomes와 unresolved dependencies를 읽어 같은 frontier를 복구할 수 있어야
한다.

## 11. Decision applicability

Inquiry는 `domain-model.md`의 Decision identity와 validity를 사용하며 다음 basis를
함께 평가한다.

- Project
- explicit Decision work scope; `work_item`이면 exact Goal Context identity
- path, component 또는 work context scope
- explicit assumptions
- Source basis와 freshness/availability
- 당시 alternatives, Agent Recommendation과 user rationale
- expected consequence, known uncertainty와 known limit
- revisit trigger
- `supersedes`/`superseded_by`, contradiction과 `review_due` state

Projection omission, access frequency, 오래된 display time와 cache eviction은 Decision
validity를 바꾸지 않는다. Source가 stale/unavailable한 경우 historical Decision을
rewrite하지 않고 applicability uncertainty 또는 `review_due` basis로 제시한다.

## 12. Decision reuse와 re-questioning

Active Decision은 같은 Project, declared scope와 assumptions가 유지되고 Source basis에
unresolved conflict가 없으며 revisit trigger가 충족되지 않았을 때 재사용한다. 이미
선택한 방향의 직접적인 구현 세부사항을 다른 표현으로 다시 묻지 않는다.

다음 경우에는 reason과 changed basis를 제시한 새 Question으로 재검토할 수 있다.

- user가 explicit review를 요청함
- Project, path, component 또는 work context scope가 material하게 달라짐
- assumption 또는 Source basis/freshness가 material하게 달라짐
- declared revisit trigger가 충족됨
- repository/Context evidence와 Decision이 충돌함
- 후속 conflicting Decision 또는 supersession이 존재함
- 실제 consequence가 중요한 expected consequence와 다름

Preference inference, model change, access frequency와 새 agent session만으로 다시
묻지 않는다. Re-questioning이 user choice를 바꾸면 새 Decision이 기존 Decision을
supersede하며 in-place correction으로 숨기지 않는다.

## 13. Checkpoint interaction

명시적으로 이어가는 Work는 같은 Goal에 대한 유일한 retained pre-write Review
baseline을 복구한다. 새 repository 분석은 현재 상태를 관찰한다. 기존 Work의
Checkpoint와 권한 판정에는 원래 pre-write baseline을 사용한다. 여러 retained
baseline이 있으면 해당 Review의 범위를 확인하고 정확한 기준을 선택한다.

Checkpoint는 pause/handoff에서 다음을 관찰해 기록할 수 있다.

- 해당 시점의 open Question identities/revisions
- 당시 계산된 frontier와 blocked dependency summary
- applied Decisions, research/prototype branch와 next meaningful step
- exact Work Item identity가 있는 경우 그 Goal Context identity

이 목록은 `records_state_of` observation이며 Inquiry frontier의 두 번째 authority가
아니다. Resume은 Checkpoint의 frontier를 그대로 활성화하지 않고 canonical
Question/Decision/dependency에서 재계산한다. Checkpoint와 recomputed state가 다르면
Checkpoint를 rewrite하지 않고 snapshot/freshness 차이를 설명한다.

Inquiry round persistence는 Checkpoint 생성 여부에 의존하지 않는다. 단순 질문
표시나 response rejection만으로 meaningful work Checkpoint를 만들지 않는다.

Grounded Checkpoint가 repository change를 기록할 때 exact retained pre-write Analysis
Snapshot의 `Included` file fingerprint와 current compatible Analysis Snapshot을 비교한
bounded repository delta를 사용한다. 일반 파일의 내용 해시와 소유자 실행 비트를 비교한다.
관측 범위의 파일 내용, 파일 모드 또는 디렉터리 열거가 불완전하면 변경 귀속을 보류한다.
실제 삭제가 관측된 파일은 변경 경로에 포함한다. Baseline dirty path는 별도 pre-existing evidence이며,
그 path가 baseline 뒤 다시 바뀌면 delta에 포함될 수 있고 바뀌지 않으면 포함되지 않는다.
Materiality와 Checkpoint는 기준 Analysis Snapshot에 저장된 worktree 관측에서 이 경로를 읽는다.
Git worktree 관측을 확인할 수 없는 경우에는 파일 변경 귀속을 확정할 수 없다.
이 관찰은 actor/process의 exclusive ownership을 주장하지 않는다. Exact baseline이
missing, stale, freshness-unknown, wrong-Project 또는 incompatible-source이면 attribution을
거부하며 current state나 post-work snapshot으로 추정하지 않는다.
변경 경로가 있으면 current snapshot의 canonical Source를 Checkpoint의
`changed_basis`로 기록한다. `checkpoint_record` 응답은 이 관찰을 대조할 수 있도록
current Analysis Snapshot과 Repository Snapshot의 ID 및 `current_repository_source_id`를 함께 반환한다.

Inventory-based attribution과 Work authority 검증은 exact retained Analysis Snapshot의
identity, Source, inventory, repository worktree와 freshness를 보존한 typed change view를
받을 수 있다. Full snapshot과 이 view는 같은 판정을 제공하며, view는 graph completeness나
semantic resolution을 인증하지 않는다. Storage reader는 original manifest/blob integrity와
binding을 먼저 확인한다. 이는 baseline 교체, freshness 추정, evidence omission 또는
Checkpoint admission 완화를 허용하지 않는다.

같은 operation은 current Goal과 exact baseline에 bind된 retained Materiality Review를 찾아
current changed path/Decision applicability로 work authority를 다시 평가한다. Missing review,
wrong Goal/baseline, late first review, unresolved user-owned dimension, active pending Learning
Deliberation 또는 unfinished research/prototype는 Checkpoint publication 전에 거부한다. Resolved user-owned outcome과
Inquiry-time explicit delegation에 사용된 applicable Decision은 Checkpoint의 applied Decision
목록에도 명시되어야 한다. Current Goal의 exact user-turn Source와 typed verbatim/scope
evidence로 이미 주어진 bounded implementation delegation은 새 Decision을 제조하지 않고
explicit-delegation satisfied requirement로 남는다. Settled contract/repository fact/research
basis는 Decision이나 delegation으로 가장하지 않고 각자의
satisfied requirement로 남는다. Restart 뒤에도 Candidate revision과 canonical state에서 같은
evaluation을 재구성하므로 pause나 prior attempt가 unresolved authority를 완료로 바꾸지 않는다.
Decision 이유를 추가하기 위해 사용자가 같은 선택을 다시 명시한 경우, 시스템은 retained
supersession 관계의 각 단계에서 Question/revision, 당시 선택지와 권고, 선택,
Work/scope, assumptions와 revisit triggers가 모두 같고 원래 응답 근거가 현행일 때에만
현행 Decision으로 연결한다. 기존 Review의 변경 전 근거는 보존하고 새 Checkpoint에는
현행 Decision ID를 기록한다. 중간 단계의 권한 변경, 재검토 상태, 모순이나 누락된
근거를 건너뛰어 앞선 변경을 인증하지 않는다.
같은 evaluation은 learning Candidate revision/state도 읽으므로 restart나 Checkpoint attempt가 pending
learning opportunity를 ready로 바꾸지 않는다. Completed selection은 bounded implementation basis로,
delegate/skip은 non-Decision terminal state로 구분한다.

Executed verification fact는 existing `source_id`로 정확히 하나의 Command Source에
연결된다. Current host가 보낸 bounded label은 presentation이고 exact transient invocation은
trusted operation 안에서 SHA-256 fingerprint를 derive하는 input이다. Checkpoint나 Inquiry는
label을 execution correlation key로 사용하지 않으며 raw invocation을 canonical record,
Candidate 또는 resume state로 보존하지 않는다. `not_run`은 이 execution input이나 Source를
가질 수 없고, `passed`는 같은 Source의 `exited`/numeric `0` outcome을 요구한다.
Scoped check를 인용하는 종료 Checkpoint는 exact same-Work `captured_source_id`로
`{program,args}`와 관측된 종료 종류·숫자 값의 일치를 검증한다. `work check` 영수증에
프로세스 종료와 자식 정리 상태를 함께 표시한다. 정리 미확인은 관측된 종료값을 바꾸지 않는다.

Behavior-preserving/refactor completion은 `verification_basis.behavior_preserving`으로 exact
compatibility surface review를 제출한다. Discovery가 `compatibility` effect를 표시한 completed
Checkpoint도 이 review를 요구한다. Active agent는 repository evidence에 실제로 관련된 direct
caller, public return/error contract, subclass/override hook, default propagation,
serialization/persistence 또는 기존 compatibility tests를 식별한다. 모든 category를 기계적으로
요구하거나 Goal prose를 keyword/classifier로 분류하지 않는다.

각 surface는 stable local identity, baseline/current Included inspected file paths, 보존할 exact
contract, 이를 실제로 exercise한 Checkpoint verification index와 coverage rationale를 갖는다.
Terminal preservation은 모든 surface가 같은 request의 `passed` command evidence에 연결되고
전체 preservation rationale가 있을 때만 가능하다. Known override/default surface를 exercise하지
않는 generic base test만으로 해당 surface를 covered라고 주장하지 않는다. Failed/partial evidence는
completion을 통과시키지 않으며 명시적인 pause는 실제 상태를 유지한다. Operations는 typed review를
검증한 뒤 기존 Command Source-linked verification outcome에 surface, inspected paths, coverage와
preservation rationale를 보존한다. Transient array index는 durable identity가 아니고 기존 Source ID와
invocation fingerprint가 execution identity다. 새 canonical schema나 QA subsystem을 만들지 않는다.
Semantic relevance와 test coverage truth는 active agent가 판단하고 maintained compatibility fixture가
그 판단 실패를 검증한다. Raw command와 provider output retention 경계는 그대로다.

## 14. Later-validation hooks

### V09 — Recall과 Checkpoint 정확성

V09는 최소 다음을 검증해야 한다.

- fresh session에서 canonical state로 frontier/Decision basis 복구
- terminal/answered Question 비반복과 deterministic ordering
- Checkpoint frontier listing과 current recomputation의 authority 분리
- stale Source, superseded Decision과 unresolved prerequisite 표시
- pause/handoff persistence와 unrelated greeting에서 inquiry/Recall 비개입
- work/verification/review/acceptance와 Question outcome의 독립성

### V11 — Combined journey

V11은 실제 repository task에서 다음을 결합 검증해야 한다.

- repository/environment fact research before ask
- Question Candidate와 canonical Question promotion boundary
- material Question이 실제 발생한 경우의 multi-round dependency frontier와 관련
  terminal outcome
- exact current-host turn/revision response와 stale/ambiguous rejection
- response Source/interpretation/Decision/Question atomicity와 retry behavior
- Decision applicability reuse와 evidence-driven re-questioning
- session/process restart 뒤 pause/resume와 Checkpoint non-authority
- Question 없음, research resolution, already-delegated choice reuse,
  prototype/research/deferment와 genuine user-owned Decision이 각각 적절한 task에서
  나타나는 behavior-class qualification; 모든 cycle에 동일 Question/Decision을 요구하지 않음

Automatic discovery와 materiality quality를 검증하지 않은 상태에서 완전한 Question
coverage를 주장하지 않는다.

## 15. Non-goals

이 문서는 Question generation model, materiality ranking algorithm, parser, provider,
database, serialized field, transaction mechanism, API, MCP method, host UI와 wire
representation을 선택하지 않는다. Portable conflict/merge, generated-document
rendering과 legacy workflow도 정의하지 않는다. General failure/recovery matrix는
[Failure와 Recovery 계약](failure-and-recovery.md)이 소유한다.


Work reading은 permitted Learning Deliberation의 exact Goal association에서 기존
Candidate Inspection을 관련 학습 카드로 표시할 수 있다. Problem/alternatives/response/feedback와
terminal selection은 같은 Work의 user-owned Decision/Question과 구분되는 Session
Candidate 의미와 출처를 유지한다. Inspection availability나 generated prose가
selection을 canonical Decision으로 바꾸거나 없는 user rationale를 복원하지 않는다.

Explicit Work file/command observation does not classify task instructions as
Learning participation. The current Host `context_record` preserves the supplied
bounded role and verbatim statement; it performs no text-based automatic Learning
classification. Conditional investigation instructions recorded as Goal remain
Goal through scoped inspection and Recall. Genuine Learning still requires its
separate current-user basis and existing participation/withdrawal operations.
The ordinary host handoff explicitly keeps implementation/test/documentation
delivery and result/remaining-limit explanations inactive unless the user separately
opts into Learning participation. Those ordinary instructions cannot themselves
supply a Learning Context. The handoff also routes requested check reports through
the existing declared-run/record operations with observed assertions and exact
prior-run links when comparable; a later pass or narrative repair claim alone
does not establish retest equivalence. This is host guidance, not a text classifier
or automatic participation transition.
Command test observations supply no user choice, recommendation or Decision;
Candidate research/learning content remains within named Candidate Inspection.

### Recorded recommendation reason in reader explanations

[Reader AC-18](reader-experience-design.md) reads the actual retained recommended
alternative and evidence.recommendation_rationale separately from user_rationale,
user choice and generated consequences. DecisionReading already exposes
recommendation_rationale; no extra user-reason field is required. Absent user reason
stays absent. A retained contemporaneous recommendation reason remains readable
when its technical Source is unavailable, with that independent verification limit.
A fresh explanation of code cannot become the original agent's or user's intent.
An authorized externally supplied response is explained through its substantive
choice and reason, separately from the working agent's recommendation. Relay,
transmission permission and instructions about assumed authorship are production
context, not reasons for that technical choice. Exact originals and provenance
remain inspectable in support; the primary narrative does not turn that context
into a choice rationale or infer actual human authorship or comprehension.
The original Question revision, post-choice recommendation visibility and authentic
current-host Decision response contracts above remain authoritative.

An operator explicitly delegated to answer within a bounded test may identify
that role in the current response. The interactive adapter accepts the optional
`response_origin=delegated_test_operator` declaration for that exact Decision or
initial Learning response. The immutable current-host Source records the declared
principal alongside the verbatim answer. It uses the existing current-host
provenance class and leaves Question presentation and applicability checks intact.
The declaration provides neither authenticated identity nor authority beyond the
response. When the exact Source is available, Work reading and Decision Report
show the campaign scope separately from the technical rationale. Learning
responses remain Candidate context under their existing privacy and retention
boundaries. An undeclared role remains unspecified, including in earlier records.

When the current answer explicitly gives a technical choice reason, the host
preserves its bounded verbatim reason in `user_rationale` as well as the complete
exact `user_turn`. A missing reason remains absent; the server does not extract or
infer one from the answer, an agent recommendation or relay instructions. This
prospective capture guidance does not repair omitted historical reason fields.

### Source-bound local check Checkpoints

An explicitly requested local check can be reported through `record_work_check`,
independently of generated prose and without a new inquiry/Decision or ordinary-edit
ceremony. A verification-only Checkpoint records its observed boundary. Work state,
review and acceptance remain the latest explicitly recorded ones; a check may supply
its own next direction and never establishes changed paths.
The existing grounded completion producer retains its original quotation-only
verification meaning unless actual scoped evidence is supplied through the explicit
capture path. Domain owns the scoped run and exact retest references; readers evaluate
comparability without changing original facts or deciding user acceptance.
