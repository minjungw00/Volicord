# Volicord

Volicord는 저장소를 이해하고 작업의 이유와 근거를 남긴 뒤 다른 세션에서
그 맥락을 이어가는 로컬 도구입니다. 첫 공식 환경은 Linux와 Codex CLI 및
IDE 확장입니다. [English](README.md)

## Linux에서 설치

### 릴리스 아카이브로 설치

`uname -m`으로 시스템 아키텍처를 확인한 뒤, 해당 Linux 아카이브와
`validation-evidence.tar.gz`, `SHA256SUMS`를 같은 디렉터리에 받습니다.
아카이브에는 CLI, Viewer, Codex MCP 서버가 포함되어 있습니다. Git, Rust,
Cargo, C 컴파일러, Python 없이 설치할 수 있습니다.
[GitHub Releases](https://github.com/minjungw00/Volicord/releases)

다운로드한 디렉터리에서 체크섬을 확인합니다. 두 아카이브의 검사가 모두
통과하면 압축을 풉니다.

```sh
sha256sum --check SHA256SUMS
```

첫 줄에는 실제로 받은 Linux 아카이브의 파일명을 넣습니다.

```sh
archive=volicord-0.1.1-x86_64-linux.tar.gz
mkdir -p "$HOME/.local/opt"
tar -xzf "$archive" -C "$HOME/.local/opt"
export PATH="$HOME/.local/opt/${archive%.tar.gz}/bin:$PATH"
volicord doctor check
```

실행 파일 세 개는 압축을 푼 `bin/` 디렉터리에 함께 둡니다. 새 터미널에서도
이 설치본을 쓰려면 셸 시작 파일의 `PATH`에 해당 디렉터리를 추가합니다.

### 소스에서 빌드

소스 설치에는 Rust와 Cargo, C 컴파일러, Python 3.11 이상이 필요합니다.
Volicord 소스 저장소의 루트에서 실행합니다.

```sh
./install.sh
export PATH="$HOME/.local/bin:$PATH"
volicord doctor check
```

설치 위치를 바꾸는 `--prefix` 옵션과 Codex 신뢰 설정은 설치 안내를
참고하세요. [Linux 설치와 Codex 설정](docs/linux-codex-setup.md)

## 저장소에서 시작

추적할 체크아웃에서 새 프로젝트를 만들고 로컬 분석을 실행합니다. `status`와
Viewer에서 결과를 읽고, 작업을 다시 시작할 때 `recall`을 사용합니다.

```sh
volicord init "내 프로젝트"
volicord analyze
volicord status
volicord recall
volicord viewer open
```

`analyze`는 저장소의 구조 분석 결과와 분석 범위를 기록합니다. Viewer에서 읽을
저장소 설명이 필요하면 Codex 통합을 활성화한 뒤 Codex에 작성을 요청하세요.

`volicord codex enable`로 해당 저장소의 통합을 설정합니다. Git 작업 트리에서는
이 명령을 실행할 때 `git`이 `PATH`에 있어야 합니다. Codex에서 저장소와
SessionStart 훅을 검토하고 신뢰를 승인합니다. Volicord를 사용할 저장소에서
이 통합을 활성화합니다.

Runtime Home은 프로젝트 맥락과 근거를 보존합니다. `--runtime /절대/경로`나
`VOLICORD_RUNTIME_DIR`로 위치를 지정할 수 있습니다. 실행 파일을 제거해도 Runtime
데이터는 유지됩니다.

## 작업 읽기와 인수

Viewer에서 저장소 설명, 작업, 결정과 학습, 검증과 원문 근거를 읽을 수 있습니다.
`volicord viewer export --output /절대/viewer.html`로 오프라인 HTML을 생성할
수 있습니다. 인수 문서는 `volicord document preview handoff-resume`, 이식용
맥락 번들은 `volicord context export --output /절대/project.volicord.json`으로
만듭니다. [Viewer](crates/volicord-viewer/README.md)

번들에서 프로젝트를 복원하려면 새 체크아웃에서 다음 명령을 실행하세요. 가져오기
결과에 표시된 프로젝트 ID를 사용하고, 모든 명령에서 같은 Runtime Home을 선택하세요.

```sh
volicord context import --input /절대/project.volicord.json
volicord --project PROJECT_ID bind
volicord recall
```

로컬 분석을 기본으로 사용할 수 있습니다. 외부 의미 분석은 프로젝트의 선택과
전송할 소스에 대한 명시적 확인이 필요합니다.
[개인정보와 외부 제공자 경계](docs/design/privacy-and-provider-boundary.md)

## 개발과 검증

루트 Cargo 워크스페이스에서 빌드와 테스트를 실행합니다. 전체 Rust 테스트는
`cargo test --locked --workspace --all-targets --all-features`입니다.
[검증과 릴리스 근거](validation/README.md)
