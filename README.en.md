# Atlassian CLI

[![CI](https://github.com/junyeong-ai/atlassian-cli/workflows/CI/badge.svg)](https://github.com/junyeong-ai/atlassian-cli/actions/workflows/ci.yml)
[![Security](https://github.com/junyeong-ai/atlassian-cli/workflows/Security/badge.svg)](https://github.com/junyeong-ai/atlassian-cli/actions/workflows/security.yml)
[![Rust](https://img.shields.io/badge/rust-1.101.0%2B%20(2024%20edition)-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![Version](https://img.shields.io/badge/version-0.18.0-blue?style=flat-square)](https://github.com/junyeong-ai/atlassian-cli/releases)
[![DeepWiki](https://img.shields.io/badge/DeepWiki-junyeong--ai%2Fatlassian--cli-blue.svg?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACwAAAAyCAYAAAAnWDnqAAAAAXNSR0IArs4c6QAAA05JREFUaEPtmUtyEzEQhtWTQyQLHNak2AB7ZnyXZMEjXMGeK/AIi+QuHrMnbChYY7MIh8g01fJoopFb0uhhEqqcbWTp06/uv1saEDv4O3n3dV60RfP947Mm9/SQc0ICFQgzfc4CYZoTPAswgSJCCUJUnAAoRHOAUOcATwbmVLWdGoH//PB8mnKqScAhsD0kYP3j/Yt5LPQe2KvcXmGvRHcDnpxfL2zOYJ1mFwrryWTz0advv1Ut4CJgf5uhDuDj5eUcAUoahrdY/56ebRWeraTjMt/00Sh3UDtjgHtQNHwcRGOC98BJEAEymycmYcWwOprTgcB6VZ5JK5TAJ+fXGLBm3FDAmn6oPPjR4rKCAoJCal2eAiQp2x0vxTPB3ALO2CRkwmDy5WohzBDwSEFKRwPbknEggCPB/imwrycgxX2NzoMCHhPkDwqYMr9tRcP5qNrMZHkVnOjRMWwLCcr8ohBVb1OMjxLwGCvjTikrsBOiA6fNyCrm8V1rP93iVPpwaE+gO0SsWmPiXB+jikdf6SizrT5qKasx5j8ABbHpFTx+vFXp9EnYQmLx02h1QTTrl6eDqxLnGjporxl3NL3agEvXdT0WmEost648sQOYAeJS9Q7bfUVoMGnjo4AZdUMQku50McDcMWcBPvr0SzbTAFDfvJqwLzgxwATnCgnp4wDl6Aa+Ax283gghmj+vj7feE2KBBRMW3FzOpLOADl0Isb5587h/U4gGvkt5v60Z1VLG8BhYjbzRwyQZemwAd6cCR5/XFWLYZRIMpX39AR0tjaGGiGzLVyhse5C9RKC6ai42ppWPKiBagOvaYk8lO7DajerabOZP46Lby5wKjw1HCRx7p9sVMOWGzb/vA1hwiWc6jm3MvQDTogQkiqIhJV0nBQBTU+3okKCFDy9WwferkHjtxib7t3xIUQtHxnIwtx4mpg26/HfwVNVDb4oI9RHmx5WGelRVlrtiw43zboCLaxv46AZeB3IlTkwouebTr1y2NjSpHz68WNFjHvupy3q8TFn3Hos2IAk4Ju5dCo8B3wP7VPr/FGaKiG+T+v+TQqIrOqMTL1VdWV1DdmcbO8KXBz6esmYWYKPwDL5b5FA1a0hwapHiom0r/cKaoqr+27/XcrS5UwSMbQAAAABJRU5ErkJggg==)](https://deepwiki.com/junyeong-ai/atlassian-cli)

> **🌐 [한국어](README.md)** | **English**

**A single Rust binary that drives Jira and Confluence Cloud from the terminal and from AI agents.**

- **JSON output** — results go to stdout as JSON; a failure is one JSON object on stderr with a stable exit code.
- **Markdown both ways** — rich text is read and written as Markdown.
- **Agent-friendly** — long bodies come from standard input, and the `jira-confluence` Claude Code skill ships with it.
- **Four authentication methods** — OAuth 2.0 (3LO), service accounts, scoped API tokens and classic API tokens.

```mermaid
flowchart TD
    person["People · scripts"] --> cli(["atlassian-cli"])
    agent["AI agents"] -- "jira-confluence skill" --> cli
    cli <--> cloud["Jira Cloud<br/>Confluence Cloud"]
    cli -- "stdout" --> result["Result JSON"]
    cli -- "stderr" --> error["Error JSON"]
```

[Quick start](#quick-start) · [Usage](#usage) · [Installation](#installation) · [Authentication](#authentication) · [Configuration](#configuration) · [Errors and exit codes](#errors-and-exit-codes) · [Troubleshooting](#troubleshooting) · [CLI reference](docs/cli.md)

---

## Quick start

```bash
# 1. Install
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | bash
export PATH="${INSTALL_DIR:-$HOME/.local/bin}:$PATH"

# 2. Create a config and pick an authentication method (see Authentication)
atlassian-cli config init --global
atlassian-cli config edit --global

# 3. Sign in (oauth only)
atlassian-cli auth login

# 4. Check the credentials and run a first search
atlassian-cli config validate
atlassian-cli jira search "assignee = currentUser()" --limit 5
```

---

## Usage

| Command | Works on |
|---|---|
| `jira` | issues, comments, transitions, links, worklogs, watchers, boards, sprints, epics, users, attachments |
| `confluence` | pages, comments, labels, properties, spaces, attachments |
| `config` | creating, inspecting and validating configuration |
| `auth` | OAuth sign-in, sign-out, session status and refresh |
| `self` | installation status, updates, skill deployment, removal |
| `completions` | shell completion scripts |

Every argument and default is in the [CLI reference](docs/cli.md) and in `atlassian-cli <command> --help`.

### Jira

```bash
# Read
atlassian-cli jira get PROJ-123 --format markdown
atlassian-cli jira search "assignee = currentUser() AND statusCategory != Done" --format markdown --limit 20
atlassian-cli jira search "project = PROJ" --all --stream > issues.jsonl
atlassian-cli jira comment list PROJ-123 --format markdown
atlassian-cli jira get PROJ-123 --fields attachment    # attachment ids
atlassian-cli jira attachment download 10001 ./screenshot.png

# Write (`-` reads the body from standard input)
atlassian-cli jira create PROJ "Login fails on Safari" Bug --format markdown --description - < report.md
atlassian-cli jira comment add PROJ-123 "Reproduced on **staging**" --format markdown
atlassian-cli jira user search "Kim"                   # accountId for assignee fields, JQL and CQL
atlassian-cli jira update PROJ-123 '{"assignee": {"accountId": "5b10a2844c20165700ede21g"}}'
atlassian-cli jira transition list PROJ-123
atlassian-cli jira transition apply PROJ-123 31
atlassian-cli jira delete PROJ-123 --yes               # permanent

# Links, worklogs, watchers and agile
atlassian-cli jira link add PROJ-1 PROJ-2 --type Blocks
atlassian-cli jira worklog add PROJ-123 "2h 30m" --comment "Investigation"
atlassian-cli jira watcher add PROJ-123
atlassian-cli jira sprint list --project PROJ
atlassian-cli jira sprint move 55 PROJ-1 PROJ-2
atlassian-cli jira epic assign EPIC-1 PROJ-1 PROJ-2    # sets each issue's parent
```

### Confluence

```bash
# Read
atlassian-cli confluence search "space = TEAM AND type = page" --format markdown --limit 10
atlassian-cli confluence get 123456 --format markdown
atlassian-cli confluence children 123456               # pages, folders, whiteboards, databases, embeds
atlassian-cli confluence comment list 123456 --format markdown
atlassian-cli confluence attachment list 123456
atlassian-cli confluence attachment download att67890 ./report.xlsx

# Write
atlassian-cli confluence create TEAM "Design notes" - --format markdown --parent 123456 < notes.md
atlassian-cli confluence edit 123456 '[{"old":"Draft","new":"Final"}]'
atlassian-cli confluence update 123456 "Design notes" - --format markdown --base-version 7 < notes.md
atlassian-cli confluence comment add 123456 "Looks **good**" --format markdown
atlassian-cli confluence attachment upload 123456 ./diagram.png
atlassian-cli confluence label add 123456 needs-review
atlassian-cli confluence property set 123456 review '{"status":"done"}'
atlassian-cli confluence delete 123456 --yes           # moves the page to the trash
```

- **`edit`** replaces text in the page's storage format and keeps the rest, macros included. Each `old` must occur exactly once. Several edits are saved as one version, or not at all.
- **`update`** replaces the whole body. `--base-version` is the `version.number` you read.
- If someone saved in between, both are refused with 409 instead of overwriting their change.

### Input and output

| Item | Rule |
|---|---|
| Results | JSON on stdout, except `config show` (TOML) and `completions` (a shell script) |
| Lists | `{"items": [...]}` |
| Page and comment bodies | `body`, a string in the format asked for |
| New issue or page | its identifiers and the `url` it opens at in a browser. `confluence get` returns the `url` too |
| Long bodies | `-` as the body argument reads standard input. A `<<'EOF'` heredoc needs no escaping and has no size limit. Empty input is refused |
| Root options | `--pretty`, `--profile` and `--config` go before the subcommand |

**Fetching search results**

| Range | Option | Result |
|---|---|---|
| One page | `--limit <n>` | `nextPageToken` points to the next page; `null` on the last |
| The next page | `--page-token <token>` | as above |
| Everything | `--all` | every page in one JSON |
| Everything, as it arrives | `--all --stream` | JSONL on stdout, progress on stderr |

- **`warnings` from `jira search`** — Jira ignores a project, status or field that does not exist, and an unsupported operator, instead of refusing the query. With `warnings` present the result may be empty or wrongly filtered, so fix the query first. With `--stream` they go to stderr.
- **Bodies from `confluence search`** — a result carries an excerpt and URL by default. Bodies come with `--format markdown` or `--expand body.storage`.

### Body formats

| `--format` | Jira | Confluence |
|---|---|---|
| omitted | `adf` | `storage` |
| `markdown` | converts Markdown ↔ ADF | converts Markdown ↔ storage format |

- Writes follow CommonMark with GitHub tables and strikethrough. Raw HTML stays literal text.
- Jira cannot store a heading, quote, table or rule inside a list item or quote, so such Markdown is refused with its location.
- Write Confluence macros with `--format storage`.

> [!CAUTION]
> A Markdown read is a view. Macros, mentions and layouts become placeholder text, and writing it back replaces the originals with that text. Change part of a page with `confluence edit`, and edit such a Jira body as `adf`.

---

## Installation

```bash
# Latest release; deploys the bundled skill to ~/.claude/skills
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | bash

# A specific release, or another directory
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | ATLASSIAN_CLI_VERSION=v0.18.0 bash
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/atlassian-cli/main/scripts/install.sh | INSTALL_DIR="$HOME/bin" bash

# Shell completion (also bash, fish, elvish, powershell)
atlassian-cli completions zsh > "${fpath[1]}/_atlassian-cli"
```

| Platform | Architecture | `install.sh` | `self update` |
|---|---|:---:|:---:|
| Linux (static; any glibc or musl distribution) | x86_64, aarch64 | ✅ | ✅ |
| macOS | Intel, Apple Silicon | ✅ | ✅ |
| Windows | x86_64 | manual install | ✅ |

<details>
<summary><b>Manual install</b></summary>

1. Download your platform's archive and its `.sha256` from [Releases](https://github.com/junyeong-ai/atlassian-cli/releases).
2. Verify it with `sha256sum -c` (Linux) or `shasum -a 256 -c` (macOS).
3. Extract it with `tar -xzf` and move `atlassian-cli` into a directory on your `PATH`. On Windows, take `atlassian-cli.exe` from the `.zip`.
4. Deploy the skill with `atlassian-cli self skill install`.

</details>

<details>
<summary><b>Build from source</b></summary>

Building needs Rust 1.101.0 or later, which `rust-toolchain.toml` pins.

```bash
git clone https://github.com/junyeong-ai/atlassian-cli
cd atlassian-cli
cargo install --path . --locked --root "$HOME/.local" --target "$(rustc --print host-tuple)"
```

Add `--force` to replace a binary installed another way.

</details>

### Managing the installation

```bash
atlassian-cli self status                          # version, paths, skill state, profiles holding tokens (no network)
atlassian-cli self update                          # replace with the latest release
atlassian-cli self update --version 0.13.9         # a specific release, an older one included
atlassian-cli self update --verify-attestations    # also check GitHub build provenance (needs the gh CLI)
atlassian-cli self update --force                  # replace even when the version is the same
atlassian-cli self skill install                   # redeploy the skill this binary carries
atlassian-cli self skill remove --yes
atlassian-cli self uninstall --yes [--keep-skill] [--keep-credentials] [--purge-config]
```

- **Update** — the downloaded binary is run to check its version before it replaces anything. If it cannot run, the installation stays as it was.
- **Skill** — it is part of the binary. `self status` reports `stale` when the deployed copy differs from it. While Claude Code uses the skill, reads run without asking; writes and downloads follow your permission settings.
- **Removal** — deletes the binary, the skill and stored OAuth tokens. `--purge-config` also deletes the global config file; a project's `.atlassian.toml` is never touched.
- **Refused removal** — when the keychain does not answer, or `ATLASSIAN_NO_KEYCHAIN` is set, tokens could stay behind in the keychain, so it deletes only `credentials.json` and stops. Fix the cause and run it again, or pass `--keep-credentials` to finish and leave the keychain's tokens.

---

## Authentication

```mermaid
flowchart TD
    who{{"Whose permissions should it run with?"}}
    who -- "A service account" --> service["service_account"]
    who -- "My account" --> browser{{"Can you sign in with a browser?"}}
    browser -- "Yes" --> oauth["oauth (recommended)"]
    browser -- "No, with an API token" --> scope{{"Does the token have scopes?"}}
    scope -- "Yes" --> scoped["scoped_token"]
    scope -- "No" --> basic["basic"]
```

| `method` | Acts as | Request host | Needs |
|---|---|---|---|
| `oauth` ⭐ | the signed-in user | `api.atlassian.com` | `client_id`, `client_secret`, a browser sign-in |
| `service_account` | a service account | `api.atlassian.com` | `client_id`, `client_secret` |
| `scoped_token` | the token's owner, limited to its scopes | `api.atlassian.com` | `email`, `token`, `domain` or `cloud_id` |
| `basic` | the token's owner | `{domain}` | `email`, `token`, `domain` |

- The method is never inferred, so always set `method`.
- `scoped_token` and `basic` do not accept each other's tokens. A 401 under either carries a `hint` naming the causes to check.
- Create API tokens in your [Atlassian account](https://id.atlassian.com/manage-profile/security/api-tokens); they [expire within a year](https://support.atlassian.com/atlassian-account/docs/manage-api-tokens-for-your-atlassian-account/). Atlassian recommends tokens with scopes.

### OAuth 2.0 (3LO) — recommended

1. Create an OAuth 2.0 (3LO) app in the [developer console](https://developer.atlassian.com/console/myapps/).
2. Add `http://127.0.0.1:8976/callback` as its callback URL, and grant the scopes the profile requests.
3. Put the client ID and secret in the profile.

   ```toml
   # ~/.config/atlassian-cli/config.toml
   [default.auth]
   method = "oauth"
   client_id = "..."
   client_secret = "..."      # prefer the ATLASSIAN_CLIENT_SECRET environment variable
   redirect_port = 8976       # must match the app's callback URL
   # scopes defaults to ["read:jira-user", "read:jira-work", "write:jira-work", "offline_access"]
   # cloud_id = "..."         # pin one site when the account reaches several
   ```

4. Sign in.

   ```bash
   atlassian-cli auth login       # waits up to five minutes for the browser; --no-browser prints the URL
   atlassian-cli auth status      # the configured method, and the stored session's expiry, scopes and storage
   atlassian-cli auth refresh     # force a refresh (normally automatic, five minutes before expiry)
   atlassian-cli auth logout      # clear the stored session
   ```

- **Remote machines** — the browser that signs in must reach `127.0.0.1:8976` on the machine running the CLI. Forward the port with `ssh -L 8976:127.0.0.1:8976 <host>`, then run `auth login --no-browser`.
- **Adding scopes** — the default scopes cover neither Confluence nor boards and sprints. Enable a scope on the app, add it to the profile's `scopes` and run `auth login` again; an existing token does not gain it.

<details>
<summary><b>Additional scopes by command</b></summary>

| Jira command | Additional scopes |
|---|---|
| `board list`, `sprint list --project` | `read:board-scope:jira-software`, `read:project:jira` |
| `sprint list` | `read:sprint:jira-software` |
| `sprint move` | `write:sprint:jira-software` |
| `sprint backlog` | `write:board-scope:jira-software` |

| Confluence command | Additional scopes |
|---|---|
| `search` | `search:confluence` (add `read:confluence-content.all` if expanding bodies is refused) |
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

Atlassian lists each API's scopes in its [Jira Software](https://developer.atlassian.com/cloud/jira/software/rest/), [Confluence v2](https://developer.atlassian.com/cloud/confluence/rest/v2/intro/) and [Confluence v1](https://developer.atlassian.com/cloud/confluence/rest/v1/intro/) references. `search`, `label add`, `label remove`, `attachment upload` and part of `attachment download` use v1.

</details>

> [!IMPORTANT]
> **Headless and AI agents** — on a desktop OS the keychain can block on a GUI prompt. Keep `ATLASSIAN_NO_KEYCHAIN=1` set to store the session in a 0600 file instead. If you have signed in with the keychain, run `auth logout` before setting it: a session left in the keychain is used again whenever the variable is unset.

### Service accounts and API tokens

```bash
# Service account
export ATLASSIAN_AUTH_METHOD=service_account
export ATLASSIAN_CLIENT_ID="..."
export ATLASSIAN_CLIENT_SECRET="..."

# API token
export ATLASSIAN_AUTH_METHOD=scoped_token          # basic for a classic token without scopes
export ATLASSIAN_DOMAIN="company.atlassian.net"
export ATLASSIAN_EMAIL="user@example.com"
export ATLASSIAN_API_TOKEN="..."
```

- **Cloud ID** — found automatically. Set `ATLASSIAN_CLOUD_ID` when it cannot be found or the credential reaches several sites. With it set, `scoped_token` needs no `domain`.
- **Confluence-only tokens** — `config validate` checks the identity through Jira, so a token with only Confluence scopes fails it while still working. Check one with `confluence space list`.
- **Config file** — the same values can be `domain`, and `method`, `email`, `token`, `client_id`, `client_secret` and `cloud_id` under `[auth]`.

---

## Configuration

### Files and profiles

Use separate profiles when the account, site or permissions differ, and select one with `atlassian-cli --profile work ...`.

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
atlassian-cli config init --global       # write a starter file; never overwrites an existing one
atlassian-cli config edit --global       # open it in EDITOR
atlassian-cli config path                # path of the file in use
atlassian-cli config list                # files read, their profiles, auth environment variables
atlassian-cli config show                # the resolved profile (secrets masked)
atlassian-cli config validate            # check the credentials against Atlassian
```

- `init`, `edit` and `path` act on the global file with `--global`, or on the file `--config <file>` names. With neither, `init` creates `./.atlassian.toml`, and `edit` and `path` look for the project file, then the global one.
- `EDITOR` can carry arguments, as in `code --wait`. Quote a path containing spaces or backslashes inside the value: `'C:\Program Files\Microsoft VS Code\Code.exe' --wait`.

### Precedence

| Rank | Source | Location |
|:---:|---|---|
| 1 | CLI flags | `--domain`, `--email` and others |
| 2 | Environment variables | a blank value counts as unset |
| 3 | Named file | `--config <file>` |
| 4 | Project file | `.atlassian.toml` or `.atlassian/config.toml`, found by walking up from the working directory |
| 5 | Global file | `~/.config/atlassian-cli/config.toml` |

- **Ordinary settings inherit one by one.** An omitted setting comes from the next file, and an explicit `[]` clears an inherited list.
- **`[auth]` inherits as a whole section.** Only the section of the highest-ranked file that has one is used, and a credential missing from it is not filled in from another file.
- **Switching methods with `ATLASSIAN_AUTH_METHOD`** discards the file's credentials. Give the new method's values through flags or environment variables.

### Search scope and response size

```toml
[default.jira]
projects_filter = ["PROJ1", "PROJ2"]
search_custom_fields = ["customfield_10015"]

[default.confluence]
spaces_filter = ["TEAM"]

[default.performance]
request_timeout_ms = 30000
```

| Setting and environment variable | Default | Effect |
|---|---|---|
| `jira.projects_filter`<br>`JIRA_PROJECTS_FILTER` | none | injected into JQL that names no project |
| `confluence.spaces_filter`<br>`CONFLUENCE_SPACES_FILTER` | none | injected into CQL that names no space |
| `jira.search_default_fields`<br>`JIRA_SEARCH_DEFAULT_FIELDS` | 17 default fields | replaces the fields requested without `--fields` |
| `jira.search_custom_fields`<br>`JIRA_SEARCH_CUSTOM_FIELDS` | none | added to the 17 defaults; ignored when `search_default_fields` is set |
| `optimization.response_exclude_fields`<br>`RESPONSE_EXCLUDE_FIELDS` | a built-in list (`self`, `avatarUrls`, ...) | fields dropped from responses, never from inside a body or a property value; setting it replaces the built-in list |
| `performance.request_timeout_ms`<br>`REQUEST_TIMEOUT_MS` | `30000` | request timeout in ms, 100 to 600000 |
| `performance.rate_limit_delay_ms` | `200` | pause in ms between requests when fetching several pages; no environment variable |

Separate list items with commas in an environment variable. With the example above, `status = Open` runs as `project IN ("PROJ1","PROJ2") AND (status = Open)`, and a query that already names a project runs unchanged.

---

## Errors and exit codes

A runtime failure prints one JSON object to stderr, on a single line; it is broken up here for reading.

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

| Exit code | Meaning |
|:---:|---|
| `0` | success |
| `1` | generic failure |
| `2` | usage error (printed as text, not JSON) |
| `3` | authentication or permission (401, 403), or no usable credential |
| `4` | not found (404) |
| `5` | rate limited (429) |
| `6` | server error (5xx) |

| Error field | Present when | Content |
|---|---|---|
| `message` | always | what failed |
| `status`, `operation` | the API failed | the HTTP status and the operation |
| `details` | Atlassian answered with JSON | the error body; on Jira, `details.errors` names each refused field and why |
| `hint` | a remedy is known | what to do next |
| `retryAfterSeconds`, `rateLimitReason` | Atlassian sent them with a 429 | how long to wait, and the limit reached |

Judge success by the exit code, not by the presence of output: `--stream` writes pages as they arrive, so it can fail after printing some.

### Retrying a 429

- **Automatic retries** — only reads and idempotent requests, up to three times. Each waits the longer of what the server asks and a backoff that starts at two seconds and doubles; a wait over 60 seconds exits with `5` at once.
- **Writes that were not retried** — they may already have been applied, so check before sending them again.
- **Attachment uploads** — never retried, because the body cannot be resent. Running one again adds a new version of the same file.
- **Limit policies** — see Atlassian's guides for [Jira](https://developer.atlassian.com/cloud/jira/platform/rate-limiting/) and [Confluence](https://developer.atlassian.com/cloud/confluence/rate-limiting/).

---

## Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| 401 with `basic` or `scoped_token` | an expired token, a token that does not match the method, or a missing scope | read the `hint`; a token with scopes needs `scoped_token`, one without needs `basic` |
| 401 `scope does not match` | the OAuth token lacks this command's scope | [add the scope](#oauth-20-3lo--recommended) and run `auth login` again |
| 403 naming an IP allowlist | the site accepts only certain networks | connect through one of them; `HTTPS_PROXY` is honored |
| 403 for API tokens | an administrator may have blocked API tokens | use a service account |
| `Failed to resolve cloud_id` | `_edge/tenant_info` could not be read | set `cloud_id` |
| `invalid_client` from a service account | the client ID or secret is wrong | correct it and check with `config validate` |
| `Multiple Atlassian sites found` | the credential reaches several sites | set `cloud_id` |
| `No accessible Atlassian sites found` | site discovery for the service account returned nothing | set the `cloud_id` that `https://<site>.atlassian.net/_edge/tenant_info` reports |
| `Invalid Atlassian domain` | the domain does not end with `.atlassian.net` | use the form `company.atlassian.net` |
| `Profile 'X' not found` | no file read defines that profile | check `config list` |

---

## Development

Development commands and compatibility contracts are in [AGENTS.md](AGENTS.md). Report problems in [GitHub Issues](https://github.com/junyeong-ai/atlassian-cli/issues).

---

<div align="center">

**🌐 [한국어](README.md)** | **English**

**Version 0.18.0** • Rust 2024 Edition

</div>
