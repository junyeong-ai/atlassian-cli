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
  within one commit only. Removing the `gnu` archives in 0.16.0 left Linux
  installations of 0.15.0 and earlier unable to update themselves.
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
- A command's result is JSON on stdout: lists as `{"items": [...]}`, a creating
  write as the new identifiers (plus `url` for an issue or page), any other
  write as `{}`. Progress and diagnostics go to stderr.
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

These look outdated and are not. Confluence search, label writes and attachment
uploads stay on v1, because v2 has no equivalent. `/priority` stays although
deprecated, because its replacement needs an admin scope. Epic membership edits
the issue's `parent`, because the agile epic endpoints do not work for
team-managed projects.

## Documents

- Why an implementation is the way it is belongs in the doc comment beside it,
  not in a guide.
- `.claude/skills/jira-confluence/SKILL.md` is compiled into the binary, so it
  describes exactly the version it ships with. It holds what `--help` does not
  say, with what cannot be undone first: after a context compaction Claude Code
  keeps only the first 5,000 tokens of a skill.
- `README.md` (Korean) and `README.en.md` keep the same sections, order and
  examples.
