# atlassian-cli

Rust library and single binary for Atlassian Cloud. It supports only the latest
stable Rust; add no compatibility for older releases.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo nextest run --workspace --all-features --locked
cargo test --workspace --all-features --doc --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked
cargo deny check advisories bans licenses sources
```

Tests run offline: HTTP goes to wiremock, through the public function or the
binary rather than internals. Write to a real Atlassian site only when asked,
because a configured profile reaches a live workspace.

## What cannot be taken back

- **A release.** Pushing a `v*` tag publishes the release `self update`
  installs, and the release workflow runs no tests. Tag only when asked, and
  only a commit on `main` whose CI passed.
- **A released binary.** `self update` runs the code of the installed version,
  so no later release can repair it. Installed versions rely on the archive name
  `atlassian-cli-v{version}-{target}.tar.gz`, its `.sha256` sidecar, the
  binary's path inside the archive, the `atlassian-cli {version}` line
  `--version` prints, and `self skill install`. The tests hold these together
  within one commit only.
- **A stored session.** Tokens are addressed by the keychain service name, the
  profile name and the layout of `credentials.json`. Change one and the old
  tokens stay where neither `auth logout` nor `self uninstall` finds them.
- **A leaked credential.** A type that holds a secret uses `SecretString` or a
  redacting `Debug`, and the secret stays out of serialization, errors and logs.
  A request that carries a credential gets its host only from
  `AuthStrategy::build_url`: an entry point taking an absolute URL from a caller
  or a response would send a reusable credential to whatever host it names.

## Contracts

- Scripts and the skill read option names, output fields, exit codes and config
  keys, and other crates can use what `src/lib.rs` exports, `jira::api` and
  `confluence::api` included. Renaming or removing one is a breaking change: ask
  first.
- A command's result is JSON on stdout: lists as `{"items": [...]}`, a write as
  the identifiers Atlassian returned for what it wrote (plus `url` for a new
  issue or page), or `{}` when it returned none. Progress and diagnostics go to
  stderr.
- The response filter trims what Atlassian says about a resource, never what a
  user stored in it (an ADF document, a property value): a read that drops part
  of that loses it on the next write.
- `delete` destroys a resource and `remove` detaches an association. Deleting a
  whole resource requires `--yes`, checked in the command handler; removing part
  of one requires an unambiguous identifier.
- List endpoints go through `paginate` (Jira) or `fetch_all_v2_results`
  (Confluence): a single GET returns the first page as if it were the whole list.
- Identifiers enter a path through `http_utils::encode_path_segment`, including
  ones a response returned. Required response fields are read through the
  `response` helpers, so a malformed success is an error.
- Decide on status codes and documented fields, never on the wording of a server
  message, which Atlassian changes without notice.

## Documents

- Why an implementation is the way it is, a deprecated or v1 endpoint included,
  belongs in the doc comment beside it, not in a guide.
- `.claude/skills/jira-confluence/SKILL.md` is compiled into the binary, so it
  describes exactly the version it ships with. It holds what `--help` does not
  say, with what cannot be undone first: after a context compaction Claude Code
  keeps only the first 5,000 tokens of a skill. Its `allowed-tools` names
  only commands that change nothing, at Atlassian or on this machine, because a
  command it names runs without asking the user.
- `README.md` (Korean) and `README.en.md` keep the same sections, order and
  examples.
