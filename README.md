# Atlassian CLI

[![CI](https://github.com/junyeong-ai/atlassian-cli/workflows/CI/badge.svg)](https://github.com/junyeong-ai/atlassian-cli/actions/workflows/ci.yml)
[![Security](https://github.com/junyeong-ai/atlassian-cli/workflows/Security/badge.svg)](https://github.com/junyeong-ai/atlassian-cli/actions/workflows/security.yml)
[![Rust](https://img.shields.io/badge/rust-1.101.0%2B%20(2024%20edition)-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![Version](https://img.shields.io/badge/version-0.19.0-blue?style=flat-square)](https://github.com/junyeong-ai/atlassian-cli/releases)
[![DeepWiki](https://img.shields.io/badge/DeepWiki-junyeong--ai%2Fatlassian--cli-blue.svg?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACwAAAAyCAYAAAAnWDnqAAAAAXNSR0IArs4c6QAAA05JREFUaEPtmUtyEzEQhtWTQyQLHNak2AB7ZnyXZMEjXMGeK/AIi+QuHrMnbChYY7MIh8g01fJoopFb0uhhEqqcbWTp06/uv1saEDv4O3n3dV60RfP947Mm9/SQc0ICFQgzfc4CYZoTPAswgSJCCUJUnAAoRHOAUOcATwbmVLWdGoH//PB8mnKqScAhsD0kYP3j/Yt5LPQe2KvcXmGvRHcDnpxfL2zOYJ1mFwrryWTz0advv1Ut4CJgf5uhDuDj5eUcAUoahrdY/56ebRWeraTjMt/00Sh3UDtjgHtQNHwcRGOC98BJEAEymycmYcWwOprTgcB6VZ5JK5TAJ+fXGLBm3FDAmn6oPPjR4rKCAoJCal2eAiQp2x0vxTPB3ALO2CRkwmDy5WohzBDwSEFKRwPbknEggCPB/imwrycgxX2NzoMCHhPkDwqYMr9tRcP5qNrMZHkVnOjRMWwLCcr8ohBVb1OMjxLwGCvjTikrsBOiA6fNyCrm8V1rP93iVPpwaE+gO0SsWmPiXB+jikdf6SizrT5qKasx5j8ABbHpFTx+vFXp9EnYQmLx02h1QTTrl6eDqxLnGjporxl3NL3agEvXdT0WmEost648sQOYAeJS9Q7bfUVoMGnjo4AZdUMQku50McDcMWcBPvr0SzbTAFDfvJqwLzgxwATnCgnp4wDl6Aa+Ax283gghmj+vj7feE2KBBRMW3FzOpLOADl0Isb5587h/U4gGvkt5v60Z1VLG8BhYjbzRwyQZemwAd6cCR5/XFWLYZRIMpX39AR0tjaGGiGzLVyhse5C9RKC6ai42ppWPKiBagOvaYk8lO7DajerabOZP46Lby5wKjw1HCRx7p9sVMOWGzb/vA1hwiWc6jm3MvQDTogQkiqIhJV0nBQBTU+3okKCFDy9WwferkHjtxib7t3xIUQtHxnIwtx4mpg26/HfwVNVDb4oI9RHmx5WGelRVlrtiw43zboCLaxv46AZeB3IlTkwouebTr1y2NjSpHz68WNFjHvupy3q8TFn3Hos2IAk4Ju5dCo8B3wP7VPr/FGaKiG+T+v+TQqIrOqMTL1VdWV1DdmcbO8KXBz6esmYWYKPwDL5b5FA1a0hwapHiom0r/cKaoqr+27/XcrS5UwSMbQAAAABJRU5ErkJggg==)](https://deepwiki.com/junyeong-ai/atlassian-cli)

> **🌐 한국어** | **[English](README.en.md)**

**Jira와 Confluence Cloud를 터미널과 AI 에이전트에서 다루는 단일 Rust 바이너리입니다.**

- **JSON 출력** — 결과는 stdout에 JSON으로, 실패는 stderr에 JSON 객체 하나와 안정된 종료 코드로 나옵니다.
- **Markdown 입출력** — 서식 있는 본문을 Markdown으로 읽고 씁니다.
- **에이전트 친화적** — 긴 본문을 표준 입력으로 받고, `jira-confluence` Claude Code 스킬을 함께 배포합니다.
- **네 가지 인증** — OAuth 2.0 (3LO), 서비스 계정, scoped API 토큰, classic API 토큰을 지원합니다.

```mermaid
flowchart TD
    person["사람 · 스크립트"] --> cli(["atlassian-cli"])
    agent["AI 에이전트"] -- "jira-confluence 스킬" --> cli
    cli <--> cloud["Jira Cloud<br/>Confluence Cloud"]
    cli -- "stdout" --> result["결과 JSON"]
    cli -- "stderr" --> error["오류 JSON"]
```

[빠른 시작](#빠른-시작) · [사용법](#사용법) · [설치](#설치) · [인증](#인증) · [설정](#설정) · [오류와 종료 코드](#오류와-종료-코드) · [문제 해결](#문제-해결) · [CLI 참조](docs/cli.md)

---

## 빠른 시작

```bash
# 1. 설치
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | bash
export PATH="${INSTALL_DIR:-$HOME/.local/bin}:$PATH"

# 2. 설정을 만들고 인증 방식을 고릅니다 ("인증" 참고)
atlassian-cli config init --global
atlassian-cli config edit --global

# 3. 로그인합니다 (oauth만 해당)
atlassian-cli auth login

# 4. 자격 증명을 확인하고 첫 검색을 실행합니다
atlassian-cli config validate
atlassian-cli jira search "assignee = currentUser()" --limit 5
```

---

## 사용법

| 명령 | 다루는 대상 |
|---|---|
| `jira` | 이슈, 댓글, 상태 전이, 링크, 작업 시간, 와처, 보드, 스프린트, 에픽, 사용자, 첨부 파일 |
| `confluence` | 페이지, 댓글, 레이블, 속성, 스페이스, 첨부 파일 |
| `config` | 설정 파일 생성, 조회, 검증 |
| `auth` | OAuth 로그인, 로그아웃, 세션 상태와 갱신 |
| `self` | 설치 상태, 업데이트, 스킬 배포, 제거 |
| `completions` | 셸 자동 완성 스크립트 |

모든 인자와 기본값은 [CLI 참조](docs/cli.md)나 `atlassian-cli <명령> --help`에서 확인합니다.

### Jira

```bash
# 읽기
atlassian-cli jira get PROJ-123 --format markdown
atlassian-cli jira search "assignee = currentUser() AND statusCategory != Done" --format markdown --limit 20
atlassian-cli jira search "project = PROJ" --all --stream > issues.jsonl
atlassian-cli jira comment list PROJ-123 --format markdown
atlassian-cli jira get PROJ-123 --fields attachment    # 첨부 파일 ID
atlassian-cli jira attachment download 10001 ./screenshot.png

# 쓰기 (`-`는 본문을 표준 입력에서 읽습니다)
atlassian-cli jira create PROJ "Safari에서 로그인 실패" Bug --format markdown --description - < report.md
atlassian-cli jira comment add PROJ-123 "**staging**에서 재현" --format markdown
atlassian-cli jira user search "Kim"                   # 담당자 필드·JQL·CQL에 쓰는 accountId
atlassian-cli jira update PROJ-123 '{"assignee": {"accountId": "5b10a2844c20165700ede21g"}}'
atlassian-cli jira transition list PROJ-123
atlassian-cli jira transition apply PROJ-123 31
atlassian-cli jira delete PROJ-123 --yes               # 영구 삭제

# 링크·작업 시간·와처·애자일
atlassian-cli jira link add PROJ-1 PROJ-2 --type Blocks
atlassian-cli jira worklog add PROJ-123 "2h 30m" --comment "조사"
atlassian-cli jira watcher add PROJ-123
atlassian-cli jira sprint list --project PROJ
atlassian-cli jira sprint move 55 PROJ-1 PROJ-2
atlassian-cli jira epic assign EPIC-1 PROJ-1 PROJ-2    # 각 이슈의 parent를 설정
```

### Confluence

```bash
# 읽기
atlassian-cli confluence search "space = TEAM AND type = page" --format markdown --limit 10
atlassian-cli confluence get 123456 --format markdown
atlassian-cli confluence children 123456               # 페이지·폴더·화이트보드·데이터베이스·임베드
atlassian-cli confluence comment list 123456 --format markdown
atlassian-cli confluence attachment list 123456
atlassian-cli confluence attachment download att67890 ./report.xlsx

# 쓰기
atlassian-cli confluence create TEAM "설계 노트" - --format markdown --parent 123456 < notes.md
atlassian-cli confluence edit 123456 '[{"old":"초안","new":"확정"}]'
atlassian-cli confluence update 123456 "설계 노트" - --format markdown --base-version 7 < notes.md
atlassian-cli confluence comment add 123456 "**좋습니다**" --format markdown
atlassian-cli confluence attachment upload 123456 ./diagram.png
atlassian-cli confluence label add 123456 needs-review
atlassian-cli confluence property set 123456 review '{"status":"done"}'
atlassian-cli confluence delete 123456 --yes           # 페이지를 휴지통으로 이동
```

- **`edit`** — 페이지의 저장 형식(storage) 안에서 글자를 바꾸고, 매크로를 포함한 나머지는 그대로 둡니다. `old`는 페이지에 정확히 한 번 나와야 합니다. 여러 개를 주면 한 버전으로 함께 저장하고, 하나라도 맞지 않으면 아무것도 저장하지 않습니다.
- **`update`** — 본문 전체를 바꿉니다. `--base-version`에는 읽어 온 `version.number`를 넣습니다.
- 그 사이에 다른 사람이 저장했다면 둘 다 덮어쓰지 않고 409로 거부합니다.

### 입력과 출력

| 항목 | 규칙 |
|---|---|
| 결과 | stdout에 JSON. `config show`(TOML)와 `completions`(셸 스크립트)만 예외 |
| 목록 | `{"items": [...]}` |
| 페이지·댓글 본문 | 요청한 형식의 문자열 `body` |
| 새 이슈·페이지 | 식별자와 브라우저 주소 `url`. `confluence get`도 `url`을 반환 |
| 긴 본문 | 본문 인자에 `-`를 주면 표준 입력에서 읽음. `<<'EOF'` heredoc은 이스케이프가 필요 없고 크기 제한도 없음. 빈 입력은 거부 |
| 루트 옵션 | `--pretty`, `--profile`, `--config`는 하위 명령 앞에 둠 |

**검색 결과를 받는 방법**

| 범위 | 옵션 | 결과 |
|---|---|---|
| 한 페이지 | `--limit <개수>` | 다음 페이지를 가리키는 `nextPageToken`. 마지막 페이지는 `null` |
| 이어서 한 페이지 | `--page-token <토큰>` | 위와 같음 |
| 전체 | `--all` | 모든 페이지를 모은 JSON |
| 전체를 도착하는 대로 | `--all --stream` | stdout에 JSONL, stderr에 진행 상황 |

- **`jira search`의 `warnings`** — Jira는 없는 프로젝트·상태·필드와 지원하지 않는 연산자를 거부하지 않고 무시합니다. `warnings`가 있으면 결과가 비었거나 잘못 걸러졌을 수 있으므로 쿼리를 먼저 고칩니다. `--stream`에서는 stderr로 알립니다.
- **`confluence search`의 본문** — 기본 결과는 발췌와 URL입니다. 본문은 `--format markdown`이나 `--expand body.storage`를 줄 때 포함됩니다.

### 본문 형식

| `--format` | Jira | Confluence |
|---|---|---|
| 생략 | `adf` | `storage` |
| `markdown` | Markdown ↔ ADF 변환 | Markdown ↔ storage format 변환 |

- 쓰기는 CommonMark에 GitHub 표와 취소선을 더한 문법을 따르며, 원시 HTML은 글자 그대로 남습니다.
- Jira는 목록 항목이나 인용 안의 제목·인용·표·구분선을 저장할 수 없어, 그런 Markdown을 위치와 함께 거부합니다.
- Confluence 매크로는 `--format storage`로 씁니다.

> [!CAUTION]
> Markdown으로 읽은 본문은 보기용입니다. 매크로·멘션·레이아웃은 자리 표시 텍스트로 바뀌며, 그대로 다시 쓰면 원래 요소가 그 텍스트로 대체됩니다. 페이지의 일부는 `confluence edit`로 바꾸고, 이런 Jira 본문은 `adf`로 편집합니다.

---

## 설치

```bash
# 최신 릴리스. 함께 들어 있는 스킬을 ~/.claude/skills에 배포합니다
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | bash

# 특정 릴리스나 다른 디렉터리
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | ATLASSIAN_CLI_VERSION=v0.19.0 bash
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | INSTALL_DIR="$HOME/bin" bash

# 셸 자동 완성 (bash, fish, elvish, powershell도 지원)
atlassian-cli completions zsh > "${fpath[1]}/_atlassian-cli"
```

| 플랫폼 | 아키텍처 | `install.sh` | `self update` |
|---|---|:---:|:---:|
| Linux (정적 링크, glibc·musl 무관) | x86_64, aarch64 | ✅ | ✅ |
| macOS | Intel, Apple Silicon | ✅ | ✅ |
| Windows | x86_64 | 수동 설치 | ✅ |

<details>
<summary><b>수동 설치</b></summary>

1. [Releases](https://github.com/junyeong-ai/atlassian-cli/releases)에서 플랫폼에 맞는 압축 파일과 `.sha256`을 받습니다.
2. `sha256sum -c`(Linux)나 `shasum -a 256 -c`(macOS)로 검증합니다.
3. `tar -xzf`로 푼 `atlassian-cli`를 `PATH`에 있는 디렉터리로 옮깁니다. Windows에서는 `.zip`에서 `atlassian-cli.exe`를 꺼냅니다.
4. `atlassian-cli self skill install`로 스킬을 배포합니다.

</details>

<details>
<summary><b>소스 빌드</b></summary>

Rust 1.101.0 이상이 필요합니다. `rust-toolchain.toml`이 이 버전을 고정합니다.

```bash
git clone https://github.com/junyeong-ai/atlassian-cli
cd atlassian-cli
cargo install --path . --locked --root "$HOME/.local" --target "$(rustc --print host-tuple)"
```

다른 방식으로 설치한 바이너리를 교체하려면 `--force`를 더합니다.

</details>

### 설치 관리

```bash
atlassian-cli self status                          # 버전·경로·스킬 상태·토큰을 가진 프로파일 (네트워크 없음)
atlassian-cli self update                          # 최신 릴리스로 교체
atlassian-cli self update --version 0.13.9         # 특정 릴리스. 이전 버전으로 돌아갈 때도 사용
atlassian-cli self update --verify-attestations    # GitHub 빌드 출처 증명까지 검증 (gh CLI 필요)
atlassian-cli self update --force                  # 같은 버전이어도 교체
atlassian-cli self skill install                   # 이 바이너리에 든 스킬을 다시 배포
atlassian-cli self skill remove --yes
atlassian-cli self uninstall --yes [--keep-skill] [--keep-credentials] [--purge-config]
```

- **업데이트** — 내려받은 바이너리를 실행해 버전을 확인한 뒤 교체합니다. 실행되지 않으면 기존 설치를 그대로 둡니다.
- **스킬** — 바이너리에 들어 있습니다. 배포된 사본이 바이너리의 것과 다르면 `self status`가 `stale`로 표시합니다. Claude Code가 이 스킬을 쓰는 동안 조회 명령은 묻지 않고 실행하고, 쓰기와 내려받기는 권한 설정을 따릅니다.
- **제거** — 바이너리와 스킬, 저장된 OAuth 토큰을 지웁니다. `--purge-config`는 전역 설정 파일도 지우며, 프로젝트의 `.atlassian.toml`은 건드리지 않습니다.
- **제거 거부** — 키체인이 응답하지 않거나 `ATLASSIAN_NO_KEYCHAIN`이 설정되어 있으면, 토큰이 키체인에 남을 수 있어 `credentials.json`만 지우고 멈춥니다. 원인을 해결하고 다시 실행하거나, `--keep-credentials`로 키체인의 토큰을 남기고 마칩니다.

---

## 인증

```mermaid
flowchart TD
    who{{"누구의 권한으로 실행합니까?"}}
    who -- "서비스 계정" --> service["service_account"]
    who -- "내 계정" --> browser{{"브라우저로 로그인할 수 있습니까?"}}
    browser -- "예" --> oauth["oauth (권장)"]
    browser -- "아니요, API 토큰 사용" --> scope{{"토큰에 scope가 있습니까?"}}
    scope -- "있음" --> scoped["scoped_token"]
    scope -- "없음" --> basic["basic"]
```

| `method` | 행위자 | 요청 호스트 | 필요한 값 |
|---|---|---|---|
| `oauth` ⭐ | 로그인한 사용자 | `api.atlassian.com` | `client_id`, `client_secret`, 브라우저 로그인 |
| `service_account` | 서비스 계정 | `api.atlassian.com` | `client_id`, `client_secret` |
| `scoped_token` | 토큰 소유자 (토큰의 scope로 제한) | `api.atlassian.com` | `email`, `token`, `domain` 또는 `cloud_id` |
| `basic` | 토큰 소유자 | `{domain}` | `email`, `token`, `domain` |

- 방식은 추측하지 않으므로 `method`를 반드시 지정합니다.
- scope가 있는 토큰은 `scoped_token`에서만 동작합니다. `basic`과 `scoped_token`의 401에는 확인할 원인을 알려 주는 `hint`가 붙습니다.
- API 토큰은 [Atlassian 계정](https://id.atlassian.com/manage-profile/security/api-tokens)에서 만들며 [최대 1년 뒤 만료됩니다](https://support.atlassian.com/atlassian-account/docs/manage-api-tokens-for-your-atlassian-account/). Atlassian은 scope가 있는 토큰을 권장합니다.

### OAuth 2.0 (3LO) — 권장

1. [개발자 콘솔](https://developer.atlassian.com/console/myapps/)에서 OAuth 2.0 (3LO) 앱을 만듭니다.
2. callback URL로 `http://127.0.0.1:8976/callback`을 등록하고, 프로파일이 요청할 scope를 부여합니다.
3. client ID와 secret을 프로파일에 넣습니다.

   ```toml
   # ~/.config/atlassian-cli/config.toml
   [default.auth]
   method = "oauth"
   client_id = "..."
   client_secret = "..."      # ATLASSIAN_CLIENT_SECRET 환경 변수 권장
   redirect_port = 8976       # 앱의 callback URL과 일치해야 함
   # scopes 기본값: ["read:jira-user", "read:jira-work", "write:jira-work", "offline_access"]
   # cloud_id = "..."         # 계정이 여러 사이트에 접근할 때 하나로 고정
   ```

4. 로그인합니다.

   ```bash
   atlassian-cli auth login       # 브라우저 로그인을 최대 5분 기다림. --no-browser면 URL을 출력
   atlassian-cli auth status      # 설정된 방식, 저장된 세션의 만료·scope·저장소
   atlassian-cli auth refresh     # 강제 갱신 (평소에는 만료 5분 전에 자동 갱신)
   atlassian-cli auth logout      # 저장된 세션 삭제
   ```

- **원격 기기** — 로그인하는 브라우저가 CLI를 실행하는 기기의 `127.0.0.1:8976`에 접속할 수 있어야 합니다. `ssh -L 8976:127.0.0.1:8976 <host>`로 포트를 전달한 뒤 `auth login --no-browser`를 실행합니다.
- **scope 추가** — 기본 scope에는 Confluence와 보드·스프린트 권한이 없습니다. 앱에 scope를 허용하고 프로파일의 `scopes`에 추가한 뒤 `auth login`을 다시 실행합니다. 기존 토큰에는 새 scope가 붙지 않습니다.

<details>
<summary><b>명령별로 추가할 scope</b></summary>

| Jira 명령 | 추가 scope |
|---|---|
| `board list`, `sprint list --project` | `read:board-scope:jira-software`, `read:project:jira` |
| `sprint list` | `read:sprint:jira-software` |
| `sprint move` | `write:sprint:jira-software` |
| `sprint backlog` | `write:board-scope:jira-software` |

| Confluence 명령 | 추가 scope |
|---|---|
| `search` | `search:confluence` (본문 확장이 거부되면 `read:confluence-content.all` 추가) |
| `get`, `label list`, `property list` | `read:page:confluence` |
| `create` | `write:page:confluence`, `read:space:confluence` |
| `edit` | `read:page:confluence`, `write:page:confluence` |
| `update` | `write:page:confluence` |
| `delete` | `delete:page:confluence` |
| `children` | `read:hierarchical-content:confluence` |
| `space` | `read:space:confluence` |
| `comment list`, `comment get`, `comment replies` | `read:comment:confluence` |
| `comment add` | `write:comment:confluence` |
| `comment update` | `write:comment:confluence`, `read:comment:confluence` |
| `comment delete` | `delete:comment:confluence` |
| `label add`, `label remove` | `write:confluence-content` |
| `property set`, `property delete` | `read:page:confluence`, `write:page:confluence` |
| `attachment list` | `read:attachment:confluence` |
| `attachment download` | `read:attachment:confluence`, `readonly:content.attachment:confluence` |
| `attachment upload` | `write:confluence-file` |

API별 scope는 Atlassian의 [Jira Software](https://developer.atlassian.com/cloud/jira/software/rest/), [Confluence v2](https://developer.atlassian.com/cloud/confluence/rest/v2/intro/), [Confluence v1](https://developer.atlassian.com/cloud/confluence/rest/v1/intro/) 문서에 있습니다. v1을 쓰는 명령은 `search`, `label add`, `label remove`, `attachment upload`이고, `attachment download`는 일부만 v1을 씁니다.

</details>

> [!IMPORTANT]
> **헤드리스와 AI 에이전트** — 데스크톱 OS의 키체인은 GUI 프롬프트에서 멈출 수 있습니다. `ATLASSIAN_NO_KEYCHAIN=1`을 계속 설정해 두면 세션을 0600 파일에 저장합니다. 키체인으로 로그인한 적이 있다면 이 값을 설정하기 전에 `auth logout`을 실행합니다. 키체인에 남은 세션은 이 값을 해제할 때마다 다시 쓰입니다.

### 서비스 계정과 API 토큰

```bash
# 서비스 계정
export ATLASSIAN_AUTH_METHOD=service_account
export ATLASSIAN_CLIENT_ID="..."
export ATLASSIAN_CLIENT_SECRET="..."

# API 토큰
export ATLASSIAN_AUTH_METHOD=scoped_token          # scope가 없는 classic 토큰이면 basic
export ATLASSIAN_DOMAIN="company.atlassian.net"
export ATLASSIAN_EMAIL="user@example.com"
export ATLASSIAN_API_TOKEN="..."
```

- **cloud ID** — 자동으로 찾습니다. 찾지 못하거나 자격 증명이 여러 사이트에 접근하면 `ATLASSIAN_CLOUD_ID`를 지정합니다. `scoped_token`은 이 값을 지정하면 `domain`이 필요 없습니다.
- **Confluence 전용 토큰** — `config validate`는 Jira로 신원을 확인하므로, Confluence scope만 있는 토큰은 정상이어도 실패합니다. `confluence space list`로 확인합니다.
- **설정 파일** — 같은 값을 `domain`과 `[auth]`의 `method`, `email`, `token`, `client_id`, `client_secret`, `cloud_id`로 줄 수 있습니다.

---

## 설정

### 파일과 프로파일

계정·사이트·권한이 다르면 프로파일을 나누고 `atlassian-cli --profile work ...`로 고릅니다.

```toml
[default.auth]
method = "oauth"
client_id = "..."

[work]
domain = "work.atlassian.net"

[work.auth]
method = "basic"
email = "user@example.com"
token = "..."
```

```bash
atlassian-cli config init --global       # 시작 파일 작성. 기존 파일은 덮어쓰지 않음
atlassian-cli config edit --global       # EDITOR로 열기
atlassian-cli config path                # 사용 중인 파일의 경로
atlassian-cli config list                # 읽은 파일(우선순위 순), 프로파일, 인증 환경 변수
atlassian-cli config show                # 최종 적용된 프로파일 (비밀 값은 가림)
atlassian-cli config validate            # 자격 증명을 Atlassian에 확인
```

- `init`, `edit`, `path`는 `--global`이면 전역 파일을, `--config <파일>`이면 그 파일을 대상으로 합니다. 둘 다 없으면 `init`은 `./.atlassian.toml`을 만들고, `edit`와 `path`는 프로젝트 파일, 전역 파일 순으로 찾습니다.
- `EDITOR`에는 `code --wait`처럼 인자를 붙일 수 있습니다. 공백이나 역슬래시가 있는 경로는 값 안에서 따옴표로 감쌉니다: `'C:\Program Files\Microsoft VS Code\Code.exe' --wait`.

### 우선순위

| 순위 | 출처 | 위치 |
|:---:|---|---|
| 1 | CLI 플래그 | `--domain`, `--email` 등 |
| 2 | 환경 변수 | 빈 값은 설정하지 않은 것으로 봄 |
| 3 | 지정한 파일 | `--config <파일>` |
| 4 | 프로젝트 파일 | 작업 디렉터리에서 위로 올라가며 찾는 `.atlassian.toml` 또는 `.atlassian/config.toml` |
| 5 | 전역 파일 | `~/.config/atlassian-cli/config.toml` |

- **일반 설정은 항목별로 상속합니다.** 생략한 항목은 다음 파일에서 가져오고, `[]`를 명시하면 상속된 목록을 비웁니다.
- **`[auth]`는 섹션 단위로 상속합니다.** 이 섹션이 있는 파일 중 순위가 가장 높은 파일의 섹션만 사용하며, 빠진 자격 증명을 다른 파일에서 채우지 않습니다.
- **`ATLASSIAN_AUTH_METHOD`로 방식을 바꾸면** 파일의 자격 증명은 쓰지 않습니다. 새 방식에 필요한 값은 플래그나 환경 변수로 줍니다.

### 검색 범위와 응답 크기

```toml
[default.jira]
projects_filter = ["PROJ1", "PROJ2"]
search_custom_fields = ["customfield_10015"]

[default.confluence]
spaces_filter = ["TEAM"]

[default.performance]
request_timeout_ms = 30000
```

| 설정과 환경 변수 | 기본값 | 효과 |
|---|---|---|
| `jira.projects_filter`<br>`JIRA_PROJECTS_FILTER` | 없음 | project를 지정하지 않은 JQL에 주입 |
| `confluence.spaces_filter`<br>`CONFLUENCE_SPACES_FILTER` | 없음 | space를 지정하지 않은 CQL에 주입 |
| `jira.search_default_fields`<br>`JIRA_SEARCH_DEFAULT_FIELDS` | 기본 필드 17개 | `--fields`가 없을 때 요청할 필드를 대체 |
| `jira.search_custom_fields`<br>`JIRA_SEARCH_CUSTOM_FIELDS` | 없음 | 기본 필드 17개에 추가. `search_default_fields`가 있으면 무시 |
| `optimization.response_exclude_fields`<br>`RESPONSE_EXCLUDE_FIELDS` | `self`, `avatarUrls` 등 내장 목록 | 응답에서 뺄 필드. 본문과 속성 값 안에서는 빼지 않음. 지정하면 내장 목록을 대체 |
| `performance.request_timeout_ms`<br>`REQUEST_TIMEOUT_MS` | `30000` | 요청 제한 시간(ms), 100~600000 |
| `performance.rate_limit_delay_ms` | `200` | 여러 페이지를 받을 때 요청 사이의 간격(ms). 환경 변수 없음 |

목록을 환경 변수로 줄 때는 쉼표로 구분합니다. 위 예시에서 `status = Open`은 `project IN ("PROJ1","PROJ2") AND (status = Open)`으로 실행되고, project를 이미 지정한 쿼리는 그대로 실행됩니다.

---

## 오류와 종료 코드

실행 중 실패하면 stderr에 JSON 객체 하나를 한 줄로 출력합니다. 아래는 줄을 나눈 예입니다.

```json
{
  "error": {
    "message": "Failed to get issue (404 Not Found)",
    "status": 404,
    "operation": "get issue",
    "details": {
      "errorMessages": ["Issue does not exist or you do not have permission to see it."],
      "errors": {}
    }
  }
}
```

| 종료 코드 | 의미 |
|:---:|---|
| `0` | 성공 |
| `1` | 일반 실패 |
| `2` | 사용법 오류 (JSON이 아닌 텍스트로 출력) |
| `3` | 인증 또는 권한 (401, 403), 또는 쓸 수 있는 자격 증명이 없음 |
| `4` | 대상 없음 (404) |
| `5` | rate limit (429) |
| `6` | 서버 오류 (5xx) |

| 오류 필드 | 포함되는 경우 | 내용 |
|---|---|---|
| `message` | 항상 | 실패 설명 |
| `status`, `operation` | API 실패 | HTTP 상태와 실패한 작업 |
| `details` | Atlassian이 JSON으로 답한 경우 | 오류 본문. Jira의 `details.errors`는 거부된 필드와 이유 |
| `hint` | 알려진 해결책이 있는 경우 | 다음에 할 일 |
| `retryAfterSeconds`, `rateLimitReason` | 429에 Atlassian이 보낸 경우 | 기다릴 시간과 도달한 제한 |

성공 여부는 출력이 아니라 종료 코드로 판단합니다. `--stream`은 페이지가 도착하는 대로 쓰므로 출력한 뒤에도 실패할 수 있습니다.

### 429 재시도

- **자동 재시도** — 읽기와 멱등 요청만 최대 3번 합니다. 서버가 요청한 시간과 2초부터 두 배씩 늘어나는 시간 중 긴 쪽만큼 기다리며, 그 시간이 60초를 넘으면 바로 종료 코드 `5`로 끝냅니다.
- **재시도하지 않은 쓰기** — 이미 적용되었을 수 있으므로, 다시 보내기 전에 확인합니다.
- **첨부 업로드** — 본문을 다시 보낼 수 없어 재시도하지 않습니다. 다시 실행하면 같은 파일의 새 버전이 됩니다.
- **제한 정책** — Atlassian의 [Jira](https://developer.atlassian.com/cloud/jira/platform/rate-limiting/)와 [Confluence](https://developer.atlassian.com/cloud/confluence/rate-limiting/) 문서를 참고합니다.

---

## 문제 해결

| 증상 | 원인 | 해결 |
|---|---|---|
| `basic`이나 `scoped_token`에서 401 | 토큰 만료, scope가 있는 토큰을 `basic`으로 사용, scope 부족 | `hint`를 확인. scope가 있는 토큰은 `scoped_token`으로 사용 |
| 401 `scope does not match` | OAuth 토큰에 이 명령의 scope가 없음 | [scope를 추가](#oauth-20-3lo--권장)하고 `auth login`을 다시 실행 |
| IP allowlist를 언급하는 403 | 사이트가 정해진 네트워크만 허용 | 허용된 네트워크로 접속. `HTTPS_PROXY`를 따름 |
| API 토큰에서 403 | 관리자가 API 토큰을 막았을 수 있음 | 서비스 계정 사용 |
| `Failed to resolve cloud_id` | `_edge/tenant_info`를 읽지 못함 | `cloud_id` 지정 |
| 서비스 계정의 `invalid_client` | client ID나 secret이 틀림 | 값을 고치고 `config validate`로 확인 |
| `Multiple Atlassian sites found` | 자격 증명이 여러 사이트에 접근 | `cloud_id` 지정 |
| `No accessible Atlassian sites found` | 서비스 계정의 사이트 탐색 결과가 비어 있음 | `https://<site>.atlassian.net/_edge/tenant_info`가 알려 주는 `cloud_id` 지정 |
| `Invalid Atlassian domain` | domain이 `.atlassian.net`으로 끝나지 않음 | `company.atlassian.net` 형식으로 지정 |
| `Profile 'X' not found` | 읽은 파일에 그 프로파일이 없음 | `config list`로 확인 |

---

## 개발

개발 명령과 호환성 계약은 [AGENTS.md](AGENTS.md)에 있습니다. 문제는 [GitHub Issues](https://github.com/junyeong-ai/atlassian-cli/issues)에 알려 주십시오.

---

<div align="center">

**🌐 한국어** | **[English](README.en.md)**

**Version 0.19.0** • Rust 2024 Edition

</div>
