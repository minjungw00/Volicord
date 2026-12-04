# Volicord

Volicord는 저장소를 이해하고 작업의 이유와 근거를 남긴 뒤 다른 세션에서
그 맥락을 이어가는 로컬 도구입니다. 첫 공식 환경은 Linux와 Codex CLI 및
IDE 확장입니다. [English](README.md)

## 설치

저장소 루트에서 `./install.sh`를 실행합니다. 소스 설치에는 Rust와 Cargo,
C 컴파일러, Python 3.11 이상이 필요합니다. 기본 설치 위치는
`$HOME/.local/bin`이며, `--prefix`로 바꿀 수 있습니다.
[Linux 설치와 Codex 설정](docs/linux-codex-setup.md)

## 저장소에서 시작

```sh
volicord init "내 프로젝트"
volicord analyze
volicord status
volicord recall
volicord viewer open
```

`volicord codex enable`로 해당 저장소의 통합을 설정한 뒤, Codex에서
저장소와 SessionStart 훅을 검토하고 신뢰를 승인합니다.

Runtime Home은 프로젝트 맥락과 근거를 보존합니다. `--runtime /절대/경로`나
`VOLICORD_RUNTIME_DIR`로 위치를 지정할 수 있습니다. 새 Runtime Home은
새로 초기화합니다. 실행 파일을 제거해도 Runtime 데이터는 유지됩니다.

## 작업 읽기와 인수

Viewer에서 저장소 설명, 작업, 결정과 학습, 검증과 원문 근거를 읽을 수 있습니다.
`volicord viewer export --output /절대/viewer.html`로 오프라인 HTML을 생성할
수 있습니다. 인수 문서는 `volicord document preview handoff-resume`, 이식용
맥락 번들은 `volicord context export --output /절대/project.volicord.json`으로
만듭니다. [Viewer](crates/volicord-viewer/README.md)

로컬 분석을 기본으로 사용할 수 있습니다. 외부 의미 분석은 프로젝트의 선택과
전송할 소스에 대한 명시적 확인이 필요합니다.
[개인정보와 외부 제공자 경계](docs/design/privacy-and-provider-boundary.md)

## 개발과 검증

루트 Cargo 워크스페이스에서 빌드와 테스트를 실행합니다. 전체 Rust 테스트는
`cargo test --locked --workspace --all-targets --all-features`입니다.
[검증과 릴리스 근거](validation/README.md)
