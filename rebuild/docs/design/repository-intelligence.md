# Repository Intelligence 계약

- 상태: active specialized architecture owner
- 소유 범위: Repository Snapshot과 Analysis Snapshot, inventory, normalized code
  entity/relation, capability·coverage·freshness, analysis provenance, language와
  semantic adapter boundary, invalidation category
- 상위 architecture 기준: [논리 아키텍처](architecture.md)
- core domain 기준: [핵심 도메인 모델](domain-model.md)
- evidence 기준: [architecture 입력 계약](architecture-inputs.md),
  [V01 보고서](../../validation/repository-intelligence/polyglot-structural/report.md),
  [Production structural analyzer qualification](../../validation/repository-intelligence/production-structural-qualification/report.md),
  [Semantic adapter qualification](../../validation/repository-intelligence/semantic-qualification/report.md)
- privacy 기준: [Privacy와 provider 경계](privacy-and-provider-boundary.md)
- 비소유 범위: user judgment, canonical persistence, parser·indexer·provider 선택,
  production schema/API, invalidation algorithm과 automatic Question discovery

이 문서는 Repository Intelligence subsystem의 specialized contract를 정의한다.
`architecture.md`의 dependency direction과 `domain-model.md`의 information class,
canonical identity, provenance와 lifecycle 의미를 구체화할 뿐 재정의하지 않는다.
아래 표와 envelope는 semantic obligation이며 serialized field나 Rust type layout이
아니다.

A native filename that cannot be represented as a repository-relative UTF-8
locator contributes its original bytes to the Git worktree fingerprint. Inventory
reports the individual unavailable path at its portable parent scope and keeps
the rest of the repository usable. Native names are never converted to lossy
locators that could address a different file.


## 1. Authority와 information class

Repository Intelligence는 repository-wide 이해를 위한 first-party subsystem이다.
다음 authority boundary를 유지한다.

- Repository와 analyzer에서 관찰한 결과를 snapshot에 bound된 `Derived State`로
  만들 수 있다.
- Canonical `Source`, `Decision`, `Context Item`과 `Checkpoint` identity를 읽고
  analysis entity에 reference할 수 있다.
- Canonical로 보존할 가치가 있는 observation은 provenance-bearing `Session
  Candidate`로 제출할 수 있다.
- `Question`이나 `Decision`을 생성·해결·수정·supersede·forget하지 않는다.
- Analysis, semantic result, annotation 또는 generated interpretation은 user
  judgment를 소유하지 않으며 user correction을 자동으로 되돌리지 않는다.

Analysis identity가 안정적이고 결과가 정확해 보여도 canonical identity나
authority를 얻지는 않는다. Candidate promotion과 explicit adoption은 Canonical
Context Kernel의 별도 domain operation이다.

## 2. Snapshot identity

### 2.1 Repository Snapshot

`Repository Snapshot`은 한 Project에 연결된 repository source를 특정 관찰
시점으로 고정하는 analysis basis다. 최소 다음 의미를 가진다.

- stable Project identity와 현재 local binding을 혼동하지 않는 repository basis
- commit, content fingerprint 또는 동등한 observed revision basis
- 포함 대상으로 관찰한 root와 source boundary
- included, excluded와 unavailable area
- observation time과 repository Source provenance
- 동일 source state의 반복 관찰과 다른 state를 구분하는 identity

Repository Snapshot identity는 local absolute path가 아니다. 같은 snapshot을 다른
binding에서 다시 확인할 수 있고, 반대로 같은 path의 content가 바뀌면 새 snapshot
basis가 된다. Identity나 fingerprint의 concrete algorithm은 이 문서가 선택하지
않는다.

Current mutable repository를 읽는 analyze, repair와 reindex는 각각 그 scan을 위한
fresh repository observation `Source`를 먼저 canonical로 기록하고, 성공한 Repository
Snapshot과 Analysis Snapshot은 모두 그 exact Source를 참조한다. Source 기록이
실패하면 해당 scan을 current Derived State로 publish하지 않는다.

### Repository observation equivalence

Repository Intelligence owns `repository_observation_basis`, an optional bounded local
Derived fingerprint exposed by the production `repository_analyze` result. Its wire value is
`sha256:` followed by 64 lowercase hexadecimal digits. Equal values prove equality only within
the maintained observation boundary: Project identity, portable source boundary, inventory content
fingerprint and included/excluded areas, Git HEAD/reference, typed worktree status fingerprint and
dirty paths, and analysis format/capability/language/area/coverage/adapter/analyzer boundaries.
The fingerprint is domain-separated and derived from those already observed typed values; it
contains no absolute path, source body or credentials. Source identity, Source-bound Repository/
Analysis Snapshot identities, observation time, and refresh-versus-reuse bookkeeping are excluded.
Fresh canonical repository Sources and Source-bound snapshot identities remain unchanged.

Incomplete inventory or missing Git observation for a Git worktree yields no equivalence basis
(`null`), even if the same incomplete result is repeated. Analyzer limitations remain explicit in
the capability boundary and do not turn unsupported languages into failed inventory. Equality
covers observed included content and maintained metadata, not excluded/unavailable contents,
unobserved external state, exclusive actor attribution or an atomic filesystem snapshot. A
consumer must still check its own Project/Goal, Source grounding, typed semantics and intervening
mutation evidence. Missing/invalid/different values cannot establish equivalence; absence of
observed writes never substitutes for this basis. This is equality evidence, not canonical Source
identity, Decision applicability, or a second analysis path.

The local Git observation uses the physical file type and Git's owner-executable
mode even when repository configuration suppresses these in ordinary status output. For assume-unchanged and
skip-worktree entries it checks the physical file or link against the indexed mode
and blob identity without running a conversion filter for this comparison.
Confirmed differences join the snapshot's dirty paths. Missing files, possible
normalization of differing bytes, concurrent changes to the checked inputs, or an
exceeded observation budget yield an unavailable worktree observation and no
equivalence fingerprint. The inventory and its file hashes remain usable.

### 2.2 Analysis Snapshot

`Analysis Snapshot`은 정확히 하나의 Repository Snapshot에 대해 수행한 capability
별 analysis basis다. 다음을 함께 식별한다.

- 분석 대상 Repository Snapshot identity
- 요청된 capability, language와 area scope
- 실제 실행된 adapter/analyzer와 그 identity
- covered, excluded, unsupported와 failed scope
- diagnostics, generation/observation time와 freshness 판정 basis
- 이 snapshot에 속한 entity, relation, result와 annotation 집합

하나의 Repository Snapshot은 capability, language, area 또는 analyzer가 다른 여러
Analysis Snapshot을 가질 수 있다. Analysis Snapshot이 새로 생겨도 이전 snapshot의
historical result를 rewrite하지 않는다. Repository Snapshot이 달라지면 이전 result는
새 source의 current fact가 아니며 `stale` 판정 대상이다.

## 3. Inventory는 analyzer availability와 독립적이다

`inventory`는 repository registration과 source boundary 이해의 기본 capability다.
텍스트 repository라면 structural 또는 semantic analyzer가 없어도 다음을 관찰할 수
있어야 한다.

- file과 directory boundary
- detected language와 보조 text format
- manifest, configuration, document와 Git observation
- binary, vendor, generated, ignored와 excluded classification
- candidate package, component와 entry-point basis
- 각 관찰의 Source와 Repository Snapshot binding

Included regular-file observations record the content hash and Git-compatible
owner execute bit from the same open file. Both contribute to the inventory
fingerprint. An unreadable file, incomplete directory enumeration, or unavailable
ignore rules retain unavailable scope so file-change consumers can withhold a
complete comparison. Observed symlinks remain outside regular-file content coverage.

Explanation admission and reader comparison reuse the exact stored Analysis
Snapshot and check the current Git observation, file identities and included
content. An empty ignored or included directory with no diagnostics may appear
only in one host's filesystem view. These directory-only differences do not
make the explanation stale. Explicit exclusions, diagnostic-bearing areas and
directories containing material observations remain part of the comparison.
Exact Repository and Analysis Snapshot identities still retain every observation.

Inventory failure는 해당 observation scope에 표시한다. Structural adapter가
`unavailable`, `unsupported` 또는 `failed`여도 이미 성공한 inventory를 삭제하거나
빈 결과로 바꾸지 않는다. 반대로 inventory만으로 parser-confirmed entity나 semantic
relation을 주장하지 않는다.

Current Production inventory는 실제 작업에서 관찰된 Python environment/cache root인
`.venv`와 `.ruff_cache`를 existing generated classification으로 분류한다. 이 directory의
descendant는 `Included` inventory, Structural Fact 또는 meaningful changed-path basis가
되지 않는다. 이 bounded 목록은 기존 generated, ignored, excluded, vendor와 binary
classification을 대체하거나 모든 tool artifact를 추측해 제외하는 일반 규칙이 아니다.

## 4. Accepted capability와 상태

Inventory는 source boundary 안의 root와 하위 directory `.gitignore`를 계층적으로
적용한다. Negation, directory pruning과 directory-relative pattern scope를 유지하며
sibling directory에 하위 규칙을 적용하지 않는다. Ignore된 file은 content와 Structural
Fact를 만들지 않는다. 읽거나 해석할 수 없는 규칙은 explicit partial diagnostic으로
남긴다. 외부 사용자/global Git 설정은 이 repository-local observation에 포함하지 않는다.

### 4.1 Capability vocabulary

| Capability | 소유하는 의미 |
|---|---|
| `inventory` | file, language, manifest, config, document, Git와 analysis boundary 관찰 |
| `agent_assisted` | Source-grounded explanation, 질의응답과 architecture interpretation; 구조적으로 확인되지 않은 부분은 interpretation으로 표시 |
| `structural` | parser 또는 동등한 structural analyzer가 확인한 entity, source range와 syntax relation |
| `semantic` | semantic analyzer가 확인한 definition, reference, type, implementation과 resolved symbol relation |
| `ecosystem` | build, package, workspace, dependency와 toolchain context를 반영한 analysis |

Capability는 repository-wide boolean이 아니다. 모든 report는 최소한 Repository
Snapshot × language × area × capability 조합별 상태와 coverage를 표현한다.

### 4.2 State vocabulary

| State | 의미 |
|---|---|
| `available` | 선언된 scope에서 capability 결과를 현재 사용할 수 있고 coverage basis를 확인할 수 있음 |
| `unavailable` | capability가 알려져 있지만 현재 environment, dependency, source 또는 analyzer 부재로 실행할 수 없음 |
| `unsupported` | 해당 language, construct 또는 area에 capability 계약이 제공되지 않음 |
| `partial` | 일부 결과는 유효하지만 포함 scope의 일부가 누락되거나 제한됨 |
| `failed` | 실행을 시도했으나 오류 또는 비정상 종료로 해당 scope의 결과를 완료하지 못함 |
| `stale` | 결과가 존재하지만 현재 Repository Snapshot과 다르거나 freshness 조건을 만족하지 않음 |

`unsupported`는 시도 실패가 아니고 `unavailable`은 지원하지 않는다는 뜻이 아니다.
`partial`, `unavailable`, `unsupported`, `failed`와 `stale`에는 reason, affected scope,
usable remainder와 user-visible consequence를 함께 제시한다. 하나의 state를 다른
language나 area에 일반화하지 않는다.

### 4.3 Coverage report

Capability report는 최소 다음 축을 분해한다.

- Project와 Repository/Analysis Snapshot identity
- language와 language detection uncertainty
- area: path, package, component, workspace 또는 동등한 bounded scope
- requested capability와 observed state
- 대상/covered file, entity와 relation 수 또는 inspectable manifest
- excluded, unsupported, unavailable, failed와 stale scope
- diagnostics와 known construct limit
- adapter/analyzer/provider identity와 provenance class
- observed/generated time, source freshness와 uncertainty

Repository summary는 이 matrix의 projection일 뿐 독립적인 completeness authority가
아니다. 높은 coverage의 한 language나 area를 전체 repository의 지원으로 표현하지
않는다.

User-facing consumer는 `Repository Observation`, `Structural Fact`, `Semantic Result`를
verified basis로, `Semantic Annotation`과 `Agent Interpretation`을 generated
interpretation으로 구분한다. 둘은 같은 Source를 참조할 수 있지만 badge,
statement role, producer, coverage와 uncertainty를 통해 사용자가 어느 부분이
확인된 구조/의미이고 어느 부분이 생성된 해석인지 판별할 수 있게 한다.

## 5. 첫 structural gate와 language extension

첫 structural gate는 다음 일곱 language를 모두 포함한다.

- Java
- Python
- JavaScript
- TypeScript
- C
- C++
- Rust

이 목록은 parser technology 선택이 아니다. 모든 language adapter는 공통 envelope와
상태 계약을 지키면서 각 language에 실제로 존재하는 entity, relation, diagnostic과
limit만 보고한다. JavaScript와 TypeScript, C와 C++처럼 가까운 language도 capability
또는 build context 차이를 숨기지 않는다.

첫 목록 밖의 text language도 inventory와 가능한 `agent_assisted`를 제공하며,
제공하지 않는 structural, semantic 또는 ecosystem capability를 `unsupported` 또는
상황에 맞는 state로 명시한다. Analyzer 부재를 Project 등록 거부로 확대하지 않는다.

### Language-specific extension point

공통 envelope로 의미 손실 없이 표현할 수 없는 language construct는 extension을
사용한다.

- extension은 language와 owning adapter가 명확한 namespace를 가진다.
- 공통 field를 비슷해 보이는 다른 의미로 overload하지 않는다.
- extension의 Source range, snapshot, provenance, coverage와 diagnostic 의무는 공통
  envelope와 같다.
- 공통 consumer가 extension을 이해하지 못해도 core entity identity와 base relation,
  capability state와 limitation을 읽을 수 있다.
- extension 부재를 construct 부재나 analysis 성공으로 해석하지 않는다.

Macro expansion, generated source, conditional compilation, dynamic dispatch,
reflection, runtime-only state와 external service behavior는 실제 capability가
확인한 범위만 표현한다.

## 6. Normalized Code Entity와 relation envelope

### 6.1 Code Entity

`Code Entity`는 Analysis Snapshot 안에서 source-bound code 또는 repository
structure를 가리키는 Derived identity다. 공통 envelope는 다음 의미를 보존한다.

- Analysis Snapshot과 Repository Snapshot binding
- language, owning area와 entity kind
- portable Source identity, locator와 source range
- stable entity identity basis와 optional display/qualified name
- structural/semantic provenance와 producing adapter
- capability state, diagnostics, uncertainty와 freshness
- language-specific extension과 unsupported construct marker
- 연결된 canonical identity reference

Entity kind는 repository, package, module/namespace, file, class/interface/trait,
struct/enum/type, function/method, field, test, configuration와 document처럼 공통
소비자가 이해할 수 있는 작은 vocabulary를 사용한다. Language에 없는 concept을
채우지 않으며 필요한 세부 의미는 extension이 소유한다.

Stable identity는 같은 Repository Snapshot과 같은 semantic source entity를 반복
분석했을 때 재현되어야 한다. Display text, traversal order나 analyzer process-local
ID만으로 identity를 만들지 않는다. 다른 Repository Snapshot 사이의 continuity는
근거가 있을 때 별도 correspondence로 표현하며 동일성을 조용히 가정하지 않는다.

### 6.2 Source range

Source range는 Source identity와 snapshot에 bound되고 다음을 구분할 수 있어야 한다.

- file 또는 equivalent source locator
- start와 end location의 coordinate convention
- whole-file/entity/symbol range의 의미
- range를 제공한 adapter와 precision/known limit

Range를 알 수 없는 entity는 fabricated coordinate를 만들지 않고 unavailable 또는
partial reason을 보존한다. Current file content가 snapshot과 다르면 historical range를
current navigation guarantee로 제시하지 않는다.

### 6.3 Relation

Normalized relation은 다음 의미를 가진다.

- relation identity와 owning Analysis Snapshot
- source entity와 target entity 또는 unresolved external target
- typed relation kind
- supporting Source/range와 evidence class
- producing capability와 adapter/analyzer
- diagnostics, uncertainty, freshness와 resolution state
- optional language-specific extension

Common structural relation은 `contains`, `declares`, `imports`, `includes`, `exports`,
`inherits`, `implements`, `calls_syntactically`, `tests`와 `configures`를 표현할 수
있다. Semantic relation은 `defines`, `references`, `resolves_to`, `type_of`,
`implements`, `overrides`와 `instantiated_by` 등을 별도 provenance로 표현할 수
있다. 같은 label이 양쪽에 존재해도 structural syntax와 semantic resolution을
합치지 않는다.

Unresolved target, cross-process boundary와 architecture inference를 confirmed direct
call relation으로 만들지 않는다. Relation vocabulary의 확장은 capability와 evidence
class를 함께 정의해야 한다.

## 7. Fact, result, annotation, interpretation과 correction provenance

같은 Source를 사용해도 다음 analysis statement class는 서로 대체할 수 없다.

| Class | Authority와 필수 basis | Information class |
|---|---|---|
| `Repository Observation` | file/Git/manifest/config를 직접 관찰한 observer, Repository Snapshot, scope와 observation diagnostic | Derived; explicit promotion 시 `observed_fact` provenance 유지 |
| `Structural Fact` | parser 또는 structural analyzer identity, Analysis Snapshot, Source/range, supported construct와 diagnostic | Derived `observed_fact` basis; parser-confirmed 범위만 사실 |
| `Semantic Result` | semantic analyzer identity, Analysis Snapshot, Source/range, resolution/build context와 diagnostic | Derived `semantic_result` |
| `Semantic Annotation` | provider/model, purpose, included source scope, Analysis Snapshot, generated time, uncertainty와 retention state | Derived `semantic_result` 또는 `generated_interpretation`; structural fact가 아님 |
| `Agent Interpretation` | agent/host/session, 사용한 Source·Decision·Context·analysis basis, generated time, known gap와 uncertainty | Candidate 또는 Derived `generated_interpretation` |
| `User Correction` | explicit current-host user Source, correction/adoption 대상 identity, 의도와 적용 scope | Kernel이 허용한 canonical correction/supersession/Context operation; 원 provenance를 rewrite하지 않음 |

Semantic analyzer가 계산한 resolved relation과 provider가 생성한 natural-language
annotation을 구분한다. Agent가 Structural Fact를 설명할 수는 있지만 설명이 fact의
producer가 되지는 않는다. User Correction은 analyzer output을 과거부터 거짓으로
만드는 것이 아니라 canonical user authority와 적용 boundary를 기록한다.

Analysis refresh와 reanalysis는 User Correction, explicit adoption, Decision 또는
canonical Context를 수정하지 않는다. 새 결과가 correction과 충돌하면 새 Derived
result와 contradiction/review Candidate를 만들 수 있지만 어느 쪽도 조용히
overwrite하지 않는다.

## 8. Adapter와 common core 책임

### 8.1 Language/analysis adapter

각 adapter는 다음을 소유한다.

- 입력 Repository Snapshot과 requested area/capability 해석
- language/ecosystem-specific analyzer invocation 또는 local observation
- native output을 common entity/relation envelope로 normalize
- native coordinate와 diagnostic을 손실 없이 translate
- unsupported construct, build prerequisite, partial result와 failure 보고
- language-specific extension과 그 version-independent meaning
- produced result가 어떤 file/source/dependency에 근거했는지 보고
- 한 adapter failure가 다른 adapter result로 전파되지 않게 bounded result 반환

Adapter는 canonical identity를 발급하거나 Question/Decision을 해결하지 않는다.
Analyzer가 내놓지 않은 relation을 보완하기 위해 agent interpretation을 structural
또는 semantic fact로 삽입하지 않는다.

### 8.2 Repository Intelligence common core

Common core는 다음을 소유한다.

- Repository/Analysis Snapshot identity와 binding invariant
- analyzer와 독립적인 inventory
- normalized envelope와 stable identity validation
- capability/state/coverage aggregation과 honest degradation
- adapter result composition과 failure isolation
- freshness, diagnostics와 invalidation category propagation
- canonical IDs에 대한 read-only reference와 Candidate submission

Common core는 language grammar나 provider-specific output 의미를 발명하지 않는다.
공통 graph를 만들기 위해 provenance가 다른 relation을 합치거나 unsupported area를
empty success로 채우지 않는다.

### 8.3 Current Production structural responsibility

현재 Production 구현은 qualification evidence가 선택한 local Tree-sitter grammar를
일곱 gate language adapter 뒤에 둔다. 이 선택은 공통 envelope의 parser-independent
meaning을 바꾸지 않으며 parser framework 자체를 이 문서의 영구 product contract로
만들지 않는다. Production Repository Intelligence는 다음 구현 책임을 가진다.

- parser-owned declaration/range와 syntax relation만 normalize하고 unsupported 또는
  partial construct diagnostic을 함께 보존한다.
- source range를 Repository Snapshot에 bind된 half-open, zero-based line/UTF-8-byte
  column으로 기록한다.
- 같은 snapshot, adapter contract와 source basis에서 entity/relation identity와
  canonical serialization을 재현한다.
- file content, declared dependency, recognized build context와 adapter contract basis를
  기록하고 `file_content`, `dependency`, `build_context`, `adapter_contract`,
  `prior_failure` 등 명시적 category로 bounded refresh 또는 reuse를 설명한다.
- Local Operations가 Analysis 생성 시점에 machine-readable Git status로 관찰한
  repository-relative dirty path와 status fingerprint를 exact Analysis Snapshot의
  Derived repository observation으로 보존한다. Non-Git repository에는 Git metadata를
  요구하지 않으며 Checkpoint는 이후 current state에서 baseline dirty set을 재계산하지
  않는다.
- Grounded Checkpoint의 repository change basis는 같은 Project와 compatible repository
  source를 가리키는 exact current pre-write Analysis Snapshot과 current Analysis Snapshot의
  `Included` file content fingerprint delta다. Baseline에서 dirty였지만 fingerprint가
  그대로인 path는 current `changed_paths`가 아니며, baseline 이후 fingerprint가 바뀐
  tracked/untracked path는 baseline dirty 여부와 무관하게 bounded delta에 포함될 수 있다.
  Baseline dirty set은 별도 evidence로 유지한다. 이 delta는 어느 process 또는 actor가
  변경을 독점적으로 수행했다는 ownership 증명이 아니다.
- 첫 typed Materiality Review도 retained pre-work Analysis Snapshot과 별도의 fresh current
  Analysis Snapshot의 같은 `Included` fingerprint delta를 사용한다. Delta가 비어 있지 않으면
  first authoritative review를 late backfill로 거부한다. Timely first review 뒤 research/prototype
  evidence에 따른 revision은 새 Analysis Snapshot identity를 보존하되 baseline history를
  rewrite하지 않는다.
- local search result에 Source/range, capability, coverage, diagnostic, provenance와
  freshness를 포함하고 historical range를 current navigation으로 표시하지 않는다.
- parser execution과 search를 process 내부 local operation으로 유지하며 repository
  source를 external service로 전송하지 않는다.

이 책임은 semantic resolution, compiler/LSP child process, provider annotation 또는
canonical mutation을 포함하지 않는다. Analysis Snapshot current writer는 structural과
semantic basis, invalidation, refresh metadata와 Project-scoped canonical target basis가 포함된
format version 5만 생성하며 이 derived
format은 source basis에서 rebuild하는 책임을 가진다. Maintained V01 report는 이 Production
boundary에서 seven-language structural gate를 passed로 판정하며 large-repository scaling과
complete macro/generated coverage는 주장하지 않는다.

### 8.4 Current Production semantic responsibility

V02 qualification evidence에 따라 현재 Production semantic path는 Java/Maven,
TypeScript/Node와 Rust/Cargo의 qualified Tree-sitter structural result 위에 별도의
in-process source-semantic symbol index를 둔다. 이 선택은 compiler/LSP completeness를
주장하지 않으며 다음 책임을 가진다.

- local declaration, qualified scope, declared arity/type, explicit implementation과 local
  module path로 확인 가능한 `defines`, `references`, `resolves_to`, `type_of`,
  `implements`와 `overrides` relation만 semantic provenance로 publish한다.
- 같은 이름 또는 overload 후보는 declared/call arity와 scope로 하나만 확인될 때
  resolve하고, 남은 ambiguity는 unresolved target과 diagnostic으로 보존한다.
  Source-semantic analyzer version `2`는 이름/type/override 후보의 첫 항목을
  임의로 선택하지 않는다. Observation-bound identity의 정렬 순서는 해석 근거가
  아니며, 중복 override 후보로는 확정된 override relation을 만들지 않는다.
- Source-semantic analyzer version `7`는 같은 파일의 parser-owned lexical namespace,
  receiver owner와 exact declaration identity를 binding 근거로 확인한다. 이름·유일성·
  arity·existing entity·valid envelope만으로 다른 scope/module/package target을 확정하지 않는다.
  TypeScript의 bare lexical function, instance `this`/class-static member, Java의
  class method namespace와 explicit local static owner, Rust의 lexical item, inline
  public module member와 bound local impl receiver/associated function을 구분한다.
  Object-literal method는 lexical declaration이 아니며 named function/class expression의
  own scope와 `this`의 실제 enclosing class body를 구분한다. Unsupported object receiver는
  바깥 class나 같은 이름의 function으로 승격하지 않는다.
  Version `8`은 Java anonymous class body(객체 생성과 enum constant body)에서
  unsupported owner traversal을 멈춘다. 그 안의 `this` call은 named enclosing class의
  member로 fallback하지 않고 unresolved reason, diagnostic과 high uncertainty를 유지한다.
  Lambda는 새 `this` owner가 아니므로 주변 owner를 유지하며, anonymous body 안에
  선언된 named class는 자기 member를 사용할 수 있다. Constructor argument는
  anonymous body 밖이므로 그 안의 lambda까지 차단하지 않는다. Anonymous identity와
  inherited member resolution을 새로 주장하지 않는다.
  명시적인 Java package import는 verified local file의 유일한 public top-level type과
  그 type이 직접 선언한 public static member에만 연결한다. TypeScript named import는
  정규화된 유일 local `.ts` module의 직접 exported declaration에만 연결한다.
  두 경로 모두 실제 lexical import binding과 shadowing, namespace, access, arity를
  확인하며 type-only import는 value call authority가 아니다. 다른 package의 같은 이름,
  중복 qualified type, non-exported/private declaration이나 competing runtime/TSX file은
  target을 만들지 않는다. Import alias, namespace/default/re-export, external receiver,
  inferred receiver type, 나머지 cross-file lookup, wildcard와 지원하지 않는 pattern은
  unresolved reason/diagnostic/uncertainty로 남는다.
  JPMS와 inherited/custom TypeScript lookup context는 현재 import binding 범위 밖이다.
  Observed tsconfig bytes/hash를 확인할 수 없거나 configuration이 해석 불가능하면,
  또는 `extends`, project references, module suffix/root/path overrides나 unknown
  resolver가 있으면 symbol과 relative module edge 모두 unresolved로 남긴다. 기존
  같은 파일 lexical binding은 계속 사용할 수 있다.
  Relative TypeScript module edge는 정규화된 유일 `.ts` file basis와 competing runtime/
  TSX file 부재를 요구하며, module edge가 imported symbol binding을 증명하지 않는다.
  Override는 bound owner의 supported parameter/return signature가 일치할 때만 publish한다.
  동일 target을 부르는 서로 다른 call site는 각각 Source range/identity를 보존한다.
  Parser-recovered declaration은 유지하되 잘못된 syntax의 binding을 추측하지 않는다.
- Source-semantic analyzer version `3`의 file basis는 해당 파일의 structural 및
  semantic diagnostic ID만 보유한다. 언어/repository 전체 진단은 shared diagnostic
  catalog와 capability report가 보존하며, 다른 파일의 진단을 모든 file basis에
  복제하지 않는다. File capability state는 local failure/partial basis를 보존한다.
- Java package/Maven manifest, TypeScript relative module/Node·`tsconfig`, Rust
  module/Cargo·explicit trait impl evidence를 build context로 기록하되 external package
  body, generated source와 compiler-only resolution을 current fact로 만들지 않는다.
- analyzer identity/version, zero-based UTF-8 source range, Analysis/Repository Snapshot,
  coverage, diagnostic, freshness와 usable remainder를 bounded result에 보존한다.
- missing dependency, recoverable structural gap와 ambiguous target은 `partial`, adapter
  미실행은 `unavailable`, 실행 실패는 `failed`로 보고하고 analyzer가 publish하지 않은
  semantic fact를 만들지 않는다.
- semantic failure 또는 cache rebuild는 inventory, structural fact, canonical record와 user
  correction을 삭제·수정하지 않는다. Source basis에서 deterministic rebuild한다.
- search와 explanation basis는 repository observation, structural fact, semantic result와
  agent interpretation을 서로 다른 statement/provenance class로 노출한다. Analysis
  entity의 Source/Decision/Context Item/Checkpoint link는 typed read-only reference이며
  canonical write authority가 아니다.

세 adapter는 local library call만 사용하므로 Production child process를 추가하지 않고
V10을 trigger하거나 완료했다고 주장하지 않는다. LSP, SCIP 또는 compiler-native
subprocess path를 나중에 선택하면 active Failure와 Recovery 계약의 V10 gate를 먼저
통과해야 한다.

## 9. Failure isolation과 degradation

Analysis는 language, area와 capability 단위의 bounded result다.

- 한 adapter crash 또는 malformed source는 영향 scope를 `failed` 또는 `partial`로
  만들되 unaffected inventory, language, area와 prior historical snapshot을 지우지
  않는다.
- Provider가 unavailable/failed이면 provider-backed semantic/annotation scope만
  degrade하고 local inventory와 지원되는 structural/ecosystem result를 유지한다.
- Empty result는 실제로 분석된 empty scope일 때만 success다. Spawn failure,
  unsupported construct, timeout과 parse failure를 empty success로 바꾸지 않는다.
- Diagnostic은 adapter/analyzer identity, affected scope, outcome과 usable remainder를
  보존한다.
- Partial result를 소비하는 projection은 coverage와 omission을 함께 표시한다.

Cross-subsystem failure/recovery matrix, process termination과 repair 절차는 active
[Failure와 Recovery 계약](failure-and-recovery.md)이 소유한다. 이 문서는 analysis
result가 failure를 숨기지 않고 격리해야 한다는 normal contract만 소유한다.

## 10. Freshness와 invalidation category

모든 result는 Repository Snapshot에 bound된다. Current repository observation이
달라지면 result를 current로 계속 제시하지 않는다. 최소 다음 contract category를
구분한다.

### File-level invalidation

Stored Analysis를 Recall, Viewer 또는 document에 사용할 때 Local Operations는 같은
canonical repository Source와 explicit exclusion boundary로 current inventory를 read-only
관찰한다. Snapshot이 다르면 read-side entity/relation/capability는 `stale`, 관찰할 수
없거나 incomplete하면 freshness `unknown`과 unavailable capability를 표시한다.
이 비교는 canonical Source나 분석 cache를 새로 저장하지 않고 historical identity와
range를 유지한다. Analyzer가 직접 반환한 observation-time result와 이후 read를 구분한다.

한 file의 content, classification, availability 또는 analysis-relevant setting이
바뀌어 그 file에서 직접 생산된 entity, range, relation, diagnostics와 annotation의
freshness를 재평가해야 한다.

### Dependency-level invalidation

Manifest, build context, import/include/export, symbol resolution, generated-source input
또는 다른 declared dependency 변화가 dependent area의 semantic/ecosystem result와
관련 interpretation에 영향을 줄 수 있어 freshness를 재평가해야 한다.

이 두 category는 algorithm을 선택하지 않는다. 모든 file을 항상 재분석하는지,
dependency graph를 어떻게 계산하는지, cache key와 scheduling을 어떻게 구현하는지는
later production choice다. 구현은 최소한 어떤 category와 basis가 result를 stale로
만들었는지 설명할 수 있어야 한다.

## 11. Canonical identity linkage

Analysis entity, relation, result와 interpretation은 다음 canonical identity를
read-only reference할 수 있다.

- `Source`: repository snapshot, file, symbol, commit, manifest, command 또는 document
  basis
- `Decision`: 분석하거나 설명하는 architecture/implementation choice와 applicability
- `Context Item`: goal, constraint, fact, assumption, risk와 known limit
- `Checkpoint`: analysis snapshot이 관련된 meaningful work/pause/handoff state

Reference에는 target identity와 relevant revision/snapshot basis가 포함되고 대상의
ownership을 이전하지 않는다. Checkpoint link가 analysis freshness를 결정하거나,
Decision link가 analyzer result를 사용자 judgment로 만들거나, analysis가 canonical
record를 side effect로 수정해서는 안 된다.

## 12. Later-validation hooks

### V02 — Semantic adapter normalization

Maintained V02 report는 Java/Maven, TypeScript/Node와 Rust/Cargo의 Production
source-semantic boundary를 passed로 판정한다. 그 evidence는 다음을 검증한다.

- Semantic Result와 Structural Fact의 provenance 분리
- source range와 Analysis Snapshot binding
- definition/reference/type/implementation relation normalization
- overload와 동일 이름 target 구분, unresolved target 표현
- incomplete build와 dependency 부재의 `partial`/`unavailable`/`failed` degradation
- adapter diagnostic과 incremental freshness input
- Linux와 local-only journey에서 adapter 현실성

V02가 provider나 analyzer technology를 선택하더라도 이 문서의 accepted language
set과 common envelope를 조용히 축소할 수 없다.

### V11 — Combined multi-repository journey

V11은 Volicord repository, single-language application과 polyglot repository에서
다음을 결합 검증해야 한다.

- Single-language application은 trivial arithmetic/example edit가 아닌 여러 production-like
  source/test/config 파일을 이어 이해하고 변경·검증하는 meaningful application work를
  포함한다.
- Polyglot repository은 최소 세 언어와 문서/config, component boundary,
  cross-language request/data flow가 있는 현실적인 중간 규모 work를 포함한다.
- per-snapshot/per-language/per-area capability와 coverage honesty
- first structural gate 전체와 non-gate inventory fallback
- stable entity/range와 cross-component source grounding
- analyzer/provider partial failure isolation
- file/dependency change 뒤 stale/current 구분
- Canonical Source/Decision/Context/Checkpoint link의 identity 보존
- analysis와 generated interpretation이 user judgment를 mutate하지 않는 성질
- Project Understanding에서 verified structural/semantic fact와 generated interpretation을
  사용자가 구분하고, component/flow diagram의 node·edge를 inspectable relation으로
  추적할 수 있는 comprehension

V01의 small fixture 결과만으로 production accuracy, practical usefulness나
generalization completeness를 주장하지 않는다. 위 두 현실적 repository work의
machine evidence와 human analysis-usefulness/polyglot-comprehension review가 첫 replacement
qualification에 필요하다.

## 13. Non-goals

이 문서는 parser framework, compiler frontend, language service, index format,
database, serialization, embedding, ranking, scheduler, cache key, API, MCP method와
process topology를 선택하지 않는다. Portable bundle content·merge, general
failure/recovery policy, generated-document rendering과 legacy data path도 정의하지
않는다.

### Local snapshot selection and storage resource boundary

Local snapshot selection은 Project/format/filename identity와 observation-time ordering을
검사하는 작은 header를 먼저 읽고, 최신 snapshot graph 하나만 decode한다. Header read는
큰 graph blob을 건드리지 않고 manifest syntax를 검사한다. 헤더 캐시는 현재 Project의
매니페스트에 대해 파일 식별 정보와 헤더를 보관하며 이력에서 빠진 항목은 제거한다.
선택된 payload는 다시 full
schema/identity 검사를 통과해야 한다. 명시적 health/repair 진단은 historical snapshot도
하나씩 full decode하여 corruption을 보고한다. 최신 graph를 읽는 projection과 전체
store 진단은 다른 책임이며, 최신 payload 실패를 과거 graph의 current 판정으로 숨기지
않는다. 순서를 판단하는 공통 헤더는 매니페스트 종류, Project와 파일명에 연결된
스냅샷 식별자, 관찰 시각을 확인한다. 이 필드가 검증되는 과거 형식은 순서 비교에
참여할 수 있다. 선택된 본문을 읽거나 전체 이력을 진단할 때 정확한 스키마 버전과
저장 코덱을 검사한다. 최신 항목이 지원되지 않거나 항목의 순서를 확인할 수 없으면
가용성 진단을 표시한다. 지원되지 않는 본문과 현재 형식의 손상은 health 및 repair에서
구분한다.
Graph read는 manifest가 지목한 durable blob의 content identity를 확인한다.
매니페스트에 기록된 해시와 열린 일반 파일의 해시가 일치하는 rebuildable cache만 사용할 수
있다. Decode에 사용된 바이트도 같은 해시로 검증한다. 캐시는 newest snapshot과 earliest
retained baseline의 매니페스트가 지정한 정확한 파일만 유지한다. 캐시가 없거나 손상되면
durable payload를 직접 읽는다. 캐시 쓰기와 정리 실패에도 영구 분석은 게시할 수 있다.
본문을 읽을 수 없는 매니페스트가 남으면 공유 blob 정리를 보류하고 해당 식별자의
캐시를 보존한다. 다른 식별자의 읽기 캐시는 검증된 순서와 파일명으로 독립적으로
정리한다. 원본 blob과 읽기 캐시의 정리 문제가 함께 발생하면 게시 결과에 두 진단을
모두 표시한다.
Normal request의 cache miss와 explicit health/repair는 같은 verified normalized
shape/value reader를 사용한다. Container punctuation과 scalar references를 직접
순회하고 기존 typed domain decoder에 값을 전달하며, 전체 JSON 복사본을 만들지 않는다.
Plain UTF-8 string은 immutable symbol별로 한 번 검증한다. Escaped string과 숫자의
lexical/type checks는 기존 JSON decoder에 위임한다. 이 symbol index는 요청 동안만
존재하고 authority receipt나 요청 간 body cache가 아니다. Manifest의 exact logical
length/EOF, 모든 scalar reference, container depth, blob identity와 typed payload
binding은 계속 검사한다. Health/repair는 historical snapshot도 하나씩 완전히 decode하며
Derived read cache로 durable validation을 대체하지 않는다. Wire format, schema와
complete graph는 그대로이며 historical compatibility 경로가 아니다.
진단은 일반 읽기와 같은 wire schema와 graph element decoder를 사용한다. 진단에 필요한
binding을 반환할 때 structural fact와 semantic result는 항목별로 검증한 뒤 해제한다.
읽기에 성공했을 때와 실패했을 때 모두 관찰한 파일을 다시 확인한다. Repair는 새
분석을 게시한 뒤에도 동일한 저장소 관찰이 유효할 때만 손상되거나 지원되지 않는
매니페스트를 분리한다. 확인된 디렉터리에서 참조 파일이 계속 누락된 경우도 여기에
포함된다. 접근할 수 없거나 검사 중 변경된 파일은 가용성 문제로 보고하고 보존한다.
Value delta는 검증된 raw/compressed envelope에서 직접 적용한다. Decoded complete
base와 복원 value stream은 필요하지만, 전체 decoded delta는 별도로 보유하지 않는다.
Literal scratch는 64 KiB이며 operation/copy/literal/output bounds, envelope의 exact
decoded length와 EOF를 검사한다. Cache miss와 durable inspection은 같은 reader를
쓰며 bulk delta decoder는 differential test oracle에만 남는다.
Storage footprint 진단은 한 번에 하나의 전체 Analysis Snapshot을 검증하고 집계한다.
인접 스냅샷의 재사용 비교에는 이전 inventory와 정렬된 manifest만 보관한다.
Cache의 streamed MessagePack을 압축 수준 3과 bounded 8 MiB 긴 거리 매칭으로
무손실 압축하여 section 사이의 먼 반복도 재사용한다. Cache header/schema, exact
snapshot 검증과 두 항목 retention은 바뀌지 않는다.
Snapshot publication은 normalized JSON shape 조각, value stream, typed capability metadata를
각각 content identity의 압축 blob으로 먼저 no-replace 게시한 뒤 lightweight manifest를
마지막에 atomic/no-replace 게시하고 sync 책임을 보존한다. Metadata blob의 hash와
Project/Analysis identity를 확인한 뒤 Recall 및 V11 capability evidence에 사용한다. 동일 shape blob과 complete value base는 snapshot 사이에서
공유하고, 이후 value stream은 complete base에 대한 bounded delta가 더 작을 때만 delta로
게시한다. Publication은 shape chunk 압축 후 원본 shape allocation을 해제하고,
value reconstruction은 packed input과 complete-base scratch를 JSON/typed graph
복원 전에 해제한다. Full graph와 durable wire bytes, content identity 및 corruption
검사는 그대로 보존한다. Manifest는 exact Analysis Snapshot identity/history와 payload blob identity를
보존한다. Writer와 Reader는 manifest 메타데이터에 16 MiB 상한을 적용한다. Reader는 열린 일반
파일에서 manifest를 읽고, 별도 blob에 저장된 그래프의 content identity를 확인한다. 원래 JSON
token stream을 복원한 뒤 exact current Analysis Snapshot schema를 검사한다.
Blob 재사용도 열린 일반 파일에서 확인한다. Shape는 32 KiB 조각과 해당 저장 헤더 크기로
제한한다. 64 MiB 이하의 packed value와 metadata는 한 번 읽어 실제 바이트를 해시로
검증한다. 더 큰 blob은 고정 크기 버퍼로 해시를 선검증한 뒤 읽기에 사용한 바이트의
해시를 다시 확인한다.
Git 상태 명령을 실행하기 전에 설정, 인덱스, HEAD 및 참조 파일의 유형을 검사한다.
필요한 파일을 읽을 수 없거나 Git 상태 명령이 유효한 결과를 내지 못하면 작업 트리 상태를
unavailable로 기록하고 파일 분석을 계속한다. 이 상태는 관측 동등성이나 변경 귀속을
뒷받침할 수 없다.
Pretty-printing과 physical blob partition은 durable domain meaning의 일부가 아니다.
Metadata는 full graph/value보다 작은 별도 payload이며, normalization scratch를 해제한
뒤 압축 수준 3과 bounded 8 MiB 긴 거리 매칭으로 전체 inventory/capability coverage의
반복을 재사용한다. 최대 32 KiB인
shape 조각은 수준 9로 압축하고, 큰 complete value/delta stream은 수준 1과 같은 delta
계산을 유지한다. 작은 조각의 압축 비용과 큰 stream의 CPU/메모리 비용을 구분한다.
Metadata의 필드, 복원 bytes, blob envelope,
content 검증과 historical root는 줄이거나 바꾸지 않는다.

새 게시의 shape chunk는 요청 안에서 최신 retained manifest의 검증된 packed chunk와
대조할 수 있다. Complete value base가 더 오래되었어도 최신 shape layout을 별도로
선택한다. Packed hash와 복원된 모든 raw bytes가 현재 chunk와 같을 때만 기존 packed
bytes를 재사용한다. 손상·불일치·새 chunk는 기존 수준 9로 새로 압축한다. 요청 간 cache나
semantic/graph 재사용이 아니며, 전체 새 graph의 계산·직렬화와 모든 history root를 유지한다.
Scalar-slot 계획의 field tag/category도 immutable interned token별로 요청 안에서 한 번
계산할 수 있다. Container 위치와 첫 occurrence는 매번 추적하며 exact reference mapping은
변하지 않는다. 이 분류는 domain identity나 capability를 추론하지 않는다.

Graph collection의 직렬화 순서는 새 observation의 hashed identity로 전체 graph를
재배열하지 않는다. Structural facts는 area/language와 source 위치, kind, 이름을,
relations는 kind, supporting 위치와 target entity의 같은 위치 순서를 사용한다.
Semantic results도 source/target entity의 이 순서를 따른다. 같은 위치의 구별되지
않는 항목만 exact identity로 tie-break한다. 이는 모든 entity/relation과 새 Source,
snapshot, range/provenance binding을 보존하면서 반복 observation의 shape/value
locality를 유지한다. Historical manifest와 payload bytes를 다시 정렬하거나
덮어쓰지 않으며 identity, freshness, schema 또는 analysis coverage를 줄이지 않는다.

Shape/value blob은 content identity 게시 전에 blob별로 무손실 압축할 수 있으며 reader는
저장 bytes의 identity를 먼저 검증한 뒤 원래 token stream을 복원한다. Value delta가 최신
complete base의 압축 representation보다 작지 않으면 writer는 그 snapshot을 새
complete base로 게시하고, 후속 snapshot은 가장 최신의 검증 가능한 complete base를
선택한다. 따라서 작은 source 변화가 장기 history에서 full-value copy 누적으로 확대되지
않으며, 압축 방식과 base 회전은 Analysis Snapshot domain schema나 identity 의미를 바꾸지
않는다.

Blob collection root는 성공적으로 게시된 모든 retained Analysis manifest가 명시한 shape,
value, metadata 및 complete-value base다. Candidate, Checkpoint-derived work authority, provider request,
managed derived evidence가 명시한 historical Analysis identity는 그 immutable manifest가
retained되는 동안 계속 reachable하다. Ordinary analysis와 forced reindex는 readable history를
삭제하지 않는다. Repair는 새 complete root를 먼저 게시하고 이미 unreadable한 manifest만
detach한 뒤 어떤 retained manifest에서도 reachable하지 않은 crash residue blob만 삭제한다.
손상이 확인된 매니페스트만 제거한다. 접근 권한, 파일 유형, 일시적 I/O 및 검사 중 변경으로
검증할 수 없는 경로는 보존하고 unavailable 진단을 반환한다. 매니페스트 제거의 디렉터리 변경을
동기화한 뒤 연결이 끊긴 blob을 회수한다.
공유 blob이 손상된 경우 명시적 Repair는 검증한 대체 파일을 먼저 준비하고 손상본을
격리한 뒤 교체한다. 다시 읽을 수 있게 된 역사적 매니페스트는 유지한다. 게시 후 정리에
실패하면 새 분석과 정리 진단을 함께 반환한다. 파일 이름과 유형이 확인된 관리 파일만 회수한다.
관리 매니페스트 이름은 소문자 64자리 Analysis Snapshot 식별자와 `.json` 확장자로 구성된다.
다른 파일 이름은 검색, 상태 진단 및 정리 대상에서 제외한다. Repair와 reindex의 `discarded_entries`는
해당 작업이 실제로 제거한 매니페스트 수다. 일부 정리가 실패해도 성공한 제거 수와 진단을 함께 반환한다.
상태 검사, 저장 공간 집계, blob 회수 및 재사용은 매니페스트의 Project 연결을 확인한다.
최신 읽기는 Project의 헤더 인덱스를 재사용하며 전체 내구성 검사는 별도로 수행한다.
검증 기록은 파일의 유형, 장치, inode, 크기, mtime 및 ctime을 검사 전후에 확인한 뒤 재사용한다.
검증 기록 캐시는 최근에 확인한 64개 항목을 보관한다. 전체 진단 중 새 기록의 삽입은 기존 기록의
조회가 끝난 뒤 수행한다. 저장 공간 집계와 정리는 관리 파일 이름 판별 기준을 공유한다.
집계의 바이트에는 관리 캐시와 격리 파일도 포함하며 `blob_count`는 관리 blob만 센다.
불명확하거나 읽을 수 없는 manifest가 있으면 ordinary collection은 fail closed한다. 따라서
canonical context는 blob 생존에 의존하지 않으며 orphan Derived blob은 실제 회수 가능하다.

이미 retained된 base에
대한 delta는 complete representation보다 작으면 선택한다. 추가 절반 절감 조건으로 더
큰 complete base를 게시하지 않으며 모든 retained history의 content root를 보존한다.
Delta 계산용 decoded base는 competing complete 표현의 압축 전에 해제한다.
전체 표현의 압축 결과가 이미 계산한 delta보다 커지는 시점에 비교를 끝낸다. 전체
표현이 더 작거나 같은 경우의 선택과 envelope 바이트는 기존과 동일하다. Streaming
base 순회는 이전 읽기의 rolling window를 이어 붙이며, 읽기 경계를 넘는 청크만
scratch에 복사한다. 입력 길이, EOF, 청크 경계와 후보 바이트 비교는 그대로 검증한다.
정규화 중 scalar 참조는 요청 소유의 압축된 메모리 scratch에 기록하고, writer buffer는
64 KiB로 제한한다. Shape를 먼저 같은 chunk/blob으로 압축하고 raw shape를 해제한 뒤
symbol prefix와 전체 little-endian 참조를 최종 value stream으로 복원한다. 최종 크기는
prefix를 쓰기 전에 정확히 예약하여 prefix 재할당 사본도 만들지 않는다. 이 scratch는
새 파일, durable sidecar, cache 또는 history 정책이 아니다. 복원 JSON/scalar 순서,
publisher bytes와 모든 identity는 그대로 유지한다.

Semantic Analysis identity의 immutable JSON basis는 첫 순회에서 byte 길이를 세고,
두 번째 순회에서 64 KiB buffer로 같은 length-framed digest에 전달한다. 전체 JSON
복사본을 보유하지 않으며 domain prefix, field 순서, length framing과 identity는
기존 전체 byte 직렬화와 동일하다. 두 순회의 길이가 다르거나 직렬화가 실패하면
identity를 게시하지 않는다. 순회 사이에 변하는 serializer는 이 내부 basis가 될 수 없다.

Snapshot digest identity는 32-byte value를 같은 lowercase 64-digit hexadecimal
string으로 직렬화한다. Bounded stack buffer와 borrowed string decoding으로 반복
formatting/임시 allocation을 줄여도 JSON 및 MessagePack bytes, identity와 scalar
순서는 유지한다. Reader는 uppercase hexadecimal도 같은 identity로 읽지만 부호,
공백, non-ASCII 또는 non-hexadecimal 문자를 digit으로 허용하지 않는다. Normalizer는
string 안의 quote/escape 없는 fragment를 한 번에 복사할 수 있으며 임의의 write
분할에서도 escapes, UTF-8, exact token stream과 corruption 검사를 보존해야 한다.

기존 symbol slot에 맞추는 경우 ordinal 매핑을 계산해 두고 최종 value stream을 복원할
때 64 KiB 블록 단위로 적용한다. 처음 작성한 압축 reference scratch를 한 번 해제하면서
정확한 길이, ordinal 범위와 EOF를 검사한다. Graph 인코딩과 선택적 읽기 캐시의 임시
파일 준비는 동일한 immutable snapshot을 읽으며 최대 하나의 보조 스레드에서 함께
진행할 수 있다. 캐시 파일은 필수 blob 게시 이후에만 설치하고, 마지막에 게시되는
manifest에 검증된 캐시 hash를 기록한다. 필수 blob 게시가 실패하면 임시 캐시를 정리한다.
캐시를 준비할 수 없으면 같은 검증을 거친 durable graph로 읽는다.

Bounded Work의 Discovery, Materiality Review/revision, executable scope와 Checkpoint는
exact retained snapshot의 `RepositoryChangeBasis`를 사용할 수 있다. 이 ephemeral typed
view는 Project/Analysis/Repository/Source identity, complete inventory, original Git/worktree
observation과 freshness를 보존하며 graph content나 structural/semantic coverage를 인증하지
않는다. Original manifest와 referenced blob integrity, exact-current format과 identity binding은
계속 검증한다. Scoped view를 empty-graph Analysis Snapshot으로 가장하지 않는다.

이 경로의 새 observation은 complete supported analysis를 계산·게시한다. Optional structural
reuse만을 위해 pre-work graph 전체를 두 번째 graph의 분석·인코딩 동안 유지하지 않는다.
Graph가 이미 필요한 explicit structural-refresh caller는 previous input을 재사용할 수 있으며,
현재 inventory와 content/build/adapter/dependency invalidation 검사, fresh semantic resolution,
새 Source/entity/range/provenance와 repository/analysis identity rebinding 및 같은 observation의
full rebuild와 결과 동등성을 유지한다. 이름/파일별 lookup index는 후보 검색 비용만 줄이며
ambiguity를 임의 선택으로 해소하지 않는다.
Semantic lookup은 source line 경계를 한 번 index하고 declaration arity를 fact마다 한 번
계산하여 같은 이름의 후보를 반복 검사할 때 재사용한다. CRLF/Unicode/빈 줄 및 unknown
arity와 ambiguity의 의미는 바뀌지 않는다. 이 index는 해당 analysis 실행 안에서만 산다.

### User-facing stored analysis state

The MCP `repository_analyze` receipt carries the exact Project, operation,
repository and analysis identities and the local observation Source. Its structured
receipt is bounded to 24 KiB independently from the larger read envelopes, so
callers and host captures can retain this binding when repository diagnostics grow.
Bounded detail uses explicit whole-field or suffix omission and points to the
same stored analysis. Full stored analysis is independent of the receipt size.

`RepositoryAnalysisReading` is a read projection over existing Analysis Snapshot or
AnalysisMetadata, capability coverage and current repository comparison. `Absent`
means no stored analysis; `Unavailable` means its stored basis could not be read.
`Current` means compared source basis is current and observed capability scopes are
available; `Partial` retains current comparison with limited coverage. `Stale` and
`FreshnessUnknown` come from existing content/inventory/Git/worktree comparison,
never elapsed time or Git HEAD alone. `Failed` means an observed capability failure
or a recorded later failed explicit attempt. Freshness, capability states and
`retained_prior_result` remain separate even when the overall state is Failed.

Coverage is classified before its 32-entry display bound with an exact omitted
count. Full capability/audit inspection remains separate. Local Operations records
bounded immutable local analysis-attempt receipts after explicit `analyze`; receipts
carry operation identity, completion time and outcome, not code or canonical Work.
Unknown/malformed receipt history is an explicit `latest_attempt_error`, never a
successful latest attempt. Historical snapshots predate receipts and cannot prove
an unrecorded attempt. `refresh_command` exposes existing `volicord analyze` (or
`volicord doctor repair` for unreadable storage); it grants no Viewer mutation or
background transmission authority. Read paths compare repository observations and
read receipts but never run analyzers, record Sources or mutate canonical state.

Analysis publication and attempt-receipt recording have separate outcomes. A receipt
storage failure cannot replace the original analysis error or erase a published
snapshot. The response distinguishes primary failure from a published result with a
missing receipt, preserves operation/snapshot identity and publication state when
available, and directs read-only inspection before retry. No receipt-format,
analyzer identity, capability meaning or historical snapshot is changed by this
diagnostic distinction.

CLI analysis receipts distinguish the analyzer's unchanged operation state from the
human summary's relevant observed source-language coverage. Human limits retain
representative affected areas, reason, consequence, usable remainder and exact
additional-scope counts; analyzer/audit detail remains in the full `--json` result.
`complete_repository_analysis_json` preserves existing machine fields and adds exact
coverage scopes while returning all diagnostics (`diagnostics_omitted_count = 0`).
The existing bounded host projection stays separate; this is output formatting, not
analysis recomputation, a new capability or a background transmission path.

### Bounded function-body source observations

The existing structural parser additionally records bounded body observations in
its language-owned syntax extension (`body_observations`). Rust, Python,
JavaScript and TypeScript callable declarations with a body can expose exact
parameter, condition, call, binding/assignment and return expressions; Python
leading docstrings preserve source-authored responsibility wording. Rust's
supported simple tail expressions are return syntax. Nested callables/classes
are separate scopes. Other languages retain their existing capabilities; absence
of this extension supplies no behavior claim and does not narrow structural support.

Each expression carries half-open zero-based UTF-8 positions within the existing
entity/extension Source range, retaining canonical Source, Repository/Analysis
identity and owning adapter. At most 16 expressions of at most 256 UTF-8 bytes
are retained per callable; oversized/excess observations have an exact omission
count. Expressions are never truncated into a different claim. The adapter
contract identity changes so incremental reuse cannot silently reuse observations
from an earlier producer. These optional language-owned values use the existing
Analysis format 5 extension envelope, without a parallel explanation store.

These observations establish source syntax only. A call expression supplies no
callee outcome, external effect, observed branch execution or runtime/data flow.
They add no graph edge. Parser diagnostics, omissions and source freshness remain
independent constraints on consumer explanations. Source bodies are observed only
during explicit local analysis, never fetched or transmitted by projection reads.

Structural source reads compare the actual parser input bytes with the inventory
content hash before publishing any declaration or body observations. A changed or
missing observation basis fails that file with diagnostics and preserves unaffected
languages/files. Source-semantic analyzer `4` similarly withholds source text and
results for changed/unavailable file bytes, recording file failure rather than using
new text with old structural coordinates. Incremental rebind retains exact local
body positions only when content and adapter/analyzer bases permit reuse.

Body observations also retain parser-confirmed control context: a direct conditional
branch references its retained condition, and continuation after a single direct
conditional return references both condition and return. Nested branching, loops,
else paths and other unsupported control structures keep unspecified relationships;
a flattened expression order never establishes a guard/result relationship. Value
kind and byte offsets into an existing expression distinguish a call result,
calculation or value without duplicating source text. References stay within the
16-observation bound; missing/oversized evidence cannot supply control context.
Callable values containing nested bodies are omitted rather than attributed to their
enclosing callable, with partial state and omission accounting. Compound updates
retain the update syntax without treating the right operand as the stored result.
The existing extension carries this evidence; adapter contract invalidation requires
local reanalysis of prior observations, without a legacy decoder or another store.

### Product evidence capability map

The smallest local evidence path uses existing owners rather than an archive
reader or a universal Source store. Times below are recorded observation times,
not inferred ordering from titles or paths.

| Required fact | Actual Product producer | Identity/revision and time | Available state/bytes and scoped read owner | Retention/deletion and remaining gap |
|---|---|---|---|---|
| Original bounded direction | Host `context_record` / Operations `transition_work` | Project, Goal-backed Work revision, exact user Source, record time | Canonical Context statement via exact-field inspection; full supplied turn remains policy-withheld | Kernel correction/forgetting; caller-supplied turn is not authenticated raw host capture |
| Repository state | Operations `analyze` | Fresh repository Source, Repository and Analysis Snapshot, scan time | Inventory hashes, Git/dirty observation, capability/coverage; existing analysis reader | Disposable analysis; missing/incomplete inventory is explicit, not a reconstructed tree |
| Observed file bytes | Operations `observe_work_file` | Exact Project/Work revision and new File Source revision 1; selected snapshot identities and actual body observation time | Explicit included inventory path, SHA-256 equality against that snapshot; whole UTF-8 file at most 16,384 bytes, or explicitly selected UTF-8 byte region of at most 16,384 bytes from a full-file verified basis at most 16 MiB, in privacy-owned SourceObservation copy | Explicit 1..604800 second local retention; managed deletion/forgetting/expiry. Files beyond the verification bound, missing, binary and excluded bodies unavailable; no reconstruction producer |
| Before/after or no-change investigation | Repeated `observe_work_file` with explicit `before_source_id` | Same Work/path, distinct Sources, strictly earlier observed time | Comparison of two actually observed hashes; dirty before bytes preserved if observed | Earlier Source must remain permitted; missing/expired/deleted before-state cannot be reconstructed. Equality is file-byte equality, not whole-Work no-change proof |
| Actual command/test evidence | Operations `run_work_command` executes through `run_child` | Work, Source revision 1, operation identity, argv-framed invocation fingerprint, start/end and numeric exit/termination | Real bounded stdout/stderr copies (8,192 bytes each), explicit capture completeness and omitted byte counts; selected analysis is not asserted to be execution-time state | Transient full stream artifacts removed before body publication; retained copies expire/delete through Privacy. No broad command execution Host tool; incomplete capture never proves complete output |
| Work report/verification | `record_grounded_checkpoint` | Explicit Work, Checkpoint revision/time, exact command/repository Sources | Existing exact-field Checkpoint inspection; current-host-reported command metadata is distinct from locally executed observation | Kernel lifecycle; this producer supplies no historical raw output and no Checkpoint is required for investigation capture |
| User choice/rationale versus recommendation | Host `decision_record` / Inquiry atomic response | Exact Question/displayed revision, user Source, Decision Work scope/revision/time | Existing Decision field inspection separates rationale and recommendation | Kernel correction/supersession/forgetting; absent rationale stays absent |
| Candidate investigation/Learning | Discovery, Materiality, research attachment, Learning operations | Candidate revision, retained Goal and Source/snapshot basis, observation time | Existing named Candidate Inspection only; typed research/learning state and bounded authored basis | Candidate opt-out/expiry/deletion/forget barrier; not general explanation evidence or raw investigation bytes |

File observation uses descriptor-relative regular-file opens with no symlink
traversal on Linux. A missing hash, changed hash, foreign Work/Project, scope
escape or unavailable body fails before Source/body publication. Unsupported
structural languages retain inventory/body eligibility; no Rust-only restriction
is introduced. A file's hash equality covers that file only; other files and the
Git observation were recorded by the selected scan and are not rechecked by this
bounded capture. The observed copy is historical, never a current-file fallback.
Callers, helpers and tests require separate explicit included-path observations.

No Product producer currently supplies unobserved original dirty bytes, verified
historical reconstruction, arbitrary historical stdout or archive investigation
answers. For any affected Work those are named repository/operations evidence
blockers: exact Source metadata may survive, but required body read is unavailable.
The canonical-only explanation plan still lacks automatic selection/incorporation
of these bodies; this capability does not choose a generation architecture.

Source body capture also refuses a bound repository root that canonicalizes to
another path. Descriptor-relative opening pins every canonical root ancestor
without following symlinks before opening the selected relative file. Redirected
roots/ancestors remain denied even when their bytes match the expected hash;
matching bytes alone cannot authorize a different repository boundary.

Explicit file excerpts reuse `observe_work_file` with optional `byte_range`
(`start_byte`, `end_byte`, half-open); absence preserves whole-file observation.
The no-follow descriptor reader streams the entire file through SHA-256 and strict
UTF-8 validation, retaining only that requested range. Both boundaries must be
UTF-8 character boundaries within the file. One request authorizes one included
path and at most 16,384 retained bytes, with full verification limited to 16 MiB
(plus one overflow sentinel byte). A full-file hash mismatch rejects publication,
even if the selected range is unchanged. No Git reconstruction or analyzer-language
requirement is introduced.

`bounded_excerpt` records the full-file hash/size, exact retained excerpt hash,
absolute zero-based byte interval, measured one-based start/end lines, retained
and omitted byte counts. Lines count LF bytes from file start; a final LF belongs
to its preceding line. The canonical File Source's opaque snapshot basis binds
these measurements and the excerpt hash alongside the full-file hash, and a digest
of Project/Work revision, selected snapshots/repository Source and observation time; retained
content cannot change its own bytes or claim different coordinates. Whole-file
Sources retain their existing full-file hash basis. Excerpts remain incomplete
observations: missing surrounding code is not retained or inferred. Explicit
before/after pairs require the same representation and byte interval as well as
the existing Work and path compatibility. When the wall-clock sample equals or
precedes the already retained before-state, the new observation uses the earliest
representable time after that state and retains the raw capture sample.
The retention deadline stays based on the raw sample. A clock change that puts
the ordered time at or past that deadline rejects the new observation.
Comparison uses full-file identity;
changed file identity does not claim every retained line changed.

### Repository explanation evidence boundary

Repository-scoped explanation selection names an exact retained Analysis Snapshot,
Project and local binding. Its complete included/excluded/unavailable area basis,
observed revision, inventory path/classification scope, capability matrix, freshness
and Source provenance remain inspectable. Partial or unsupported structural/semantic
coverage permits inventory and explicit included hashed-file investigation; it does
not establish complete semantic understanding. Observation and current explanation
admission compare the selected repository basis; missing/foreign snapshots, changed
files, symlinks and redirected roots reject. Historical retained Source reading can
return exact previous permitted bytes but cannot assert current repository equality.

Explanation preparation retains bounded scope commitments rather than duplicating
all inventory and capability paths. Complete classifications, included/excluded/
unsupported/unavailable/failed/stale sets and diagnostic details remain owned by
the exact immutable analysis evidence operation. Counts and hashes describe all
members, with explicit omission of the lists from the reader; they are not sampled
coverage or inferred architecture. Capability/language state and producer identity
remain present even when no Source in that area has been investigated. Explicit
Source observation still checks included hashed inventory and exact snapshot;
neither a scope digest nor a read grants Source access or semantic completeness.

### Reader question-to-source responsibility ledger

This extends the capability map above for [reader AC-17–25](reader-experience-design.md).
All reads require exact Project/subject association; a field's existence does not
prove a caller collected it during the task. Canonical revision/time and Source
availability survive independently of disposable body retention. “Not observed” is
an acquisition gap, “inaccessible” is a current permission/retention/deletion barrier,
“unsupported” lacks a typed capability, and “absent” is a confirmed missing optional
record. None means another by default.

| Reader question | Actual field / producer | Permitted read and downstream method | Snapshot, revision, lifetime / assessment |
| --- | --- | --- | --- |
| Background / requested problem | Goal Context.statement/source_basis via context_record or transition_work | exact canonical field; Work prepare goal → host article | Goal revision and original user Source; Kernel lifecycle; raw turn policy-withheld, not authenticated from caller text |
| Cause / mechanism | File SourceObservation.detail.body/region; inventory and graph via analyze + observe_work_file/repository file observation | exact scoped Source read → compose citations → article | included hash, Analysis/Repository Snapshot, observation time, Source/Work revision; explicit expiry ≤7 days; cause not observed until substantiated, static edges are not runtime |
| Attempted fix / investigation | Checkpoint.state_change/changed paths and complete course/change evidence; explicit file observations | exact Checkpoint inspection and Work prepare; selected body reads | same Work Checkpoint revisions/times; Kernel history plus expiring bodies; no Checkpoint means not observed, not proof no attempt occurred |
| Comparison | SourceObservation.detail.before_source_id/comparison from repeated explicit observe_work_file | exact earlier/later Source reads → cited comparison | same Work/path/region, strictly ordered original observations; both permitted bodies required; missing-before vs expired/deleted-before distinct; current code/Git is no substitute |
| Result | Checkpoint.state_change/work_state | selected independent facts and chronological Work prepare change/course | exact Checkpoint/time/Source; Kernel lifecycle; report not verified success; absent report stays unrecorded |
| Test verification | Checkpoint.verification[source_id,state,outcome] or local run_work_command CommandExecution + detail.operation_id/start/end/exit/termination/stdout/stderr | exact canonical verification and scoped command Source read; Work manifest → host read/compose → retained explanation | selected snapshot is not rechecked execution tree; explicit 8 KiB/stream retention/omitted counts; exit zero alone proves no assertions/coverage; no observation ≠ NotRun |
| Retry / recovery | distinct Command Source/operation identities and original outcomes; Checkpoint course | full exact history + separate scoped reads, qualified host comparison | no typed retest/coverage relation currently supplied; unsupported comparison cannot be deduced from labels/fingerprints; later pass never erases failure |
| Decision reason | Question recommendation + Decision.evidence.recommendation_rationale, user_rationale, selected alternative and scope via atomic Inquiry response | DecisionReading / Decision prepare and exact retained field inspection → host explanation | exact Question/Decision revision/Source; Kernel lifecycle; retained recommendation can exist with inaccessible supporting Source and genuinely absent user reason |
| Source / verification basis | canonical Source payload, actor/observer/recorded_at/availability plus managed association, expiry and hashes | manifest metadata → exact scoped read; retained citation read; evidence index | original identity/revision/snapshots/time; deletion/expiry gates bytes; reads never reacquire or renew; wrong Project/Work/snapshot is denied |

Current callers: MCP work_source observes files and canonical_inspect reads retained
bodies; Operations run_work_command executes only for a local explicit caller.
CLI `work source observe/run/list/read/delete` now wires that local gap through the
existing Operations capabilities. This proves no current-session activation. Work preparation supplies canonical course/verification; a separate exact-Work
Source manifest enumerates copies. The authorized host explicitly reads them and composition
binds ranges. Repository preparation uses a separate Work-less exact analysis subject.
Decision preparation reads recorded reasons; it does not borrow Work body authority.
No new canonical Attempt/Verification schema is needed for bounded observed state
and process facts. Independent typed report/execution reading now consumes these existing producers; explicit comparable retest/coverage remains unsupported without retained relationships.

### Repository-wide reader purpose

[Reader D-36 / AC-34](reader-experience-design.md) requires system purpose, major
responsibilities/cooperation and representative complete flows independently of
Work. One investigated subsystem is partial narrative coverage, even with complete
inventory. Keep short scope and important unresolved failure visible; routine
Source/coverage/inventory/capability details belong to deliberate inspection.
Exact snapshot-bound CLI/MCP diagnostics and polyglot unsupported/degraded
capabilities retain their authority. Presentation changes no analysis or citation
admission and cannot qualify missing semantic breadth.

Repository preparation routes discovery through exact analysis evidence and explicit
Source observation/read. Its inventory/capability commitments are not an independently
selected subsystem-question list. The current host identifies material responsibilities
from actual entry points/configuration, follows important relations and distinct flows
with bounded Sources, and reports investigated/explained/unknown areas independently
of inventory or analyzed topology. This adds no graph authority or generic file reader.
