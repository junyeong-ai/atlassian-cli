---
name: jira-confluence
description: Searches, reads and edits Atlassian Cloud Jira issues and Confluence pages through atlassian-cli, in Markdown both ways, including comments, links, worklogs, sprints, epics, attachments and user lookup. Use when the user mentions Jira, Confluence, an issue key, JQL or CQL, or a wiki page, or asks to diagnose atlassian-cli authentication or manage its installation.
allowed-tools:
  - Bash(atlassian-cli jira get *)
  - Bash(atlassian-cli jira search *)
  - Bash(atlassian-cli jira comment list *)
  - Bash(atlassian-cli jira transition list *)
  - Bash(atlassian-cli jira link types *)
  - Bash(atlassian-cli jira link list *)
  - Bash(atlassian-cli jira worklog list *)
  - Bash(atlassian-cli jira watcher list *)
  - Bash(atlassian-cli jira user search *)
  - Bash(atlassian-cli jira list *)
  - Bash(atlassian-cli jira board list *)
  - Bash(atlassian-cli jira sprint list *)
  - Bash(atlassian-cli confluence search *)
  - Bash(atlassian-cli confluence get *)
  - Bash(atlassian-cli confluence children *)
  - Bash(atlassian-cli confluence comment list *)
  - Bash(atlassian-cli confluence comment get *)
  - Bash(atlassian-cli confluence comment replies *)
  - Bash(atlassian-cli confluence label list *)
  - Bash(atlassian-cli confluence property list *)
  - Bash(atlassian-cli confluence space *)
  - Bash(atlassian-cli confluence attachment list *)
  - Bash(atlassian-cli config list *)
  - Bash(atlassian-cli config path *)
  - Bash(atlassian-cli config show *)
  - Bash(atlassian-cli config validate *)
  - Bash(atlassian-cli auth status *)
  - Bash(atlassian-cli self status *)
---

# atlassian-cli

`atlassian-cli <command> --help` lists the arguments of the installed version. This file holds what the help does not say. Root options such as `--profile`, `--config` and `--pretty` go before the subcommand; `config list` names the profiles.

## Before you write

- **A Markdown read is a view.** Macros, mentions, layouts and Jira attachments become placeholders, and writing that Markdown back replaces them with literal text. Change part of a page with `confluence edit`, which leaves the rest as stored. Change a Jira body that holds such content as ADF, the default format.
- **`confluence update` replaces the whole body.** Its `--base-version` is the `version.number` of the read your body came from. A `409`, from `edit` too, means someone saved in between: re-read, reapply and retry. If the version is still the one you sent, the space requires approval for edits; report that instead of retrying.
- **`jira delete` is permanent**, and `--delete-subtasks` takes the subtasks with it. `confluence delete` moves the page to the trash.
- **A write that returned 429 may already have been applied.** Check whether it took effect before sending it again.
- `auth logout`, `self uninstall` and `self skill remove` are for the user to ask for: only a person at a browser can restore an OAuth session.

## Bodies

```bash
atlassian-cli jira comment add PROJ-123 - --format markdown <<'EOF'
Fixed in `parser.rs`; see **Release notes**.
EOF
```

`-` reads standard input, which needs no escaping and has no size limit. Use `--format markdown` to read and to write new content. Without it, Jira posts the text literally and Confluence takes it as storage XHTML.

- Markdown is CommonMark with GitHub tables and strikethrough. Raw HTML and task-list checkboxes stay literal text.
- Jira refuses a heading, quote, table or rule nested in a list item or quote; move it out. An image becomes a link.
- In Confluence an image with a URL embeds that URL, and any other source names a page attachment, so upload it first. Write macros with `--format storage`.
- In JSON fields, `"description": null` clears a description and `""` leaves an empty paragraph.
- A depth-limit marker in a Markdown read means content was cut; read it with `--format adf`.

## Jira

```bash
atlassian-cli jira search "assignee = currentUser() AND statusCategory != Done" --fields summary,status,duedate --limit 20
atlassian-cli jira get PROJ-123 --fields '*all'                  # every field, custom ones included
atlassian-cli jira create PROJ "Summary" Bug --format markdown --description - < report.md
atlassian-cli jira create PROJ "Summary" Sub-task --parent PROJ-123
atlassian-cli jira create PROJ "Summary" Task --fields '{"components":[{"name":"api"}]}'
atlassian-cli jira update PROJ-123 '{"summary":"New title","assignee":{"accountId":"5b10a2844c20165700ede21g"}}'
atlassian-cli jira transition apply PROJ-123 31 --fields '{"resolution":{"name":"Fixed"}}' --comment "Fixed in **1.2**" --format markdown
atlassian-cli jira link add PROJ-1 PROJ-2 --type Blocks          # PROJ-1 blocks PROJ-2
atlassian-cli jira worklog add PROJ-123 "2h 30m" --started 2026-08-22T09:30:00.000+0900
atlassian-cli jira get PROJ-123 --fields attachment              # the ids of its files
atlassian-cli jira attachment download 10001 ./screenshot.png
```

- Name the fields a search needs: with the default ones an issue takes about 2 KB.
- Ask the project what it accepts before `create`: `jira list types --project PROJ`, then `jira list fields --project PROJ --type Bug` for that type's required fields and allowed values. Without `--project`, `list types` can name types the project refuses.
- Transition ids depend on the issue's status: take one from `jira transition list KEY`, with the fields its screen requires.
- `jira list fields` maps custom field names to `customfield_NNNNN`.
- `jira user search "Kim"` finds the `accountId` that user fields, JQL and CQL take, in both products. Without the *Browse users and groups* permission it returns an empty list, not an error.
- An issue's epic is its `parent`, in JQL and `create` too.
- From January 11, 2027, `WAS`, `CHANGED` and `updatedBy()` search one year of change history by default, and three at most where the site's admin allows it; older changes are not found.

## Confluence

```bash
atlassian-cli confluence search "text ~ deploy AND space = TEAM" --limit 20
atlassian-cli confluence get 12345 --format markdown
atlassian-cli confluence create SPACE "Title" - --parent 12345 --format markdown < page.md
atlassian-cli confluence edit 12345 - <<'EOF'
[{"old": "<td>Draft</td>", "new": "<td>Final</td>"}]
EOF
atlassian-cli confluence update 12345 "Title" - --base-version 7 --format markdown < page.md
atlassian-cli confluence comment add 12345 "Looks **good**" --reply-to 67890 --format markdown
atlassian-cli confluence property set 12345 review '{"status":"done"}'
atlassian-cli confluence attachment upload 12345 ./diagram.png --minor
atlassian-cli confluence attachment download att67890 ./report.xlsx
```

- `body` is a string in the format asked for. `confluence get 12345 | jq -r .body > page.html` keeps a long page out of the conversation while you find the text an `edit` names, which has to match the storage format, entities such as `&rsquo;` included.
- A search returns matches with an `excerpt`, not bodies; add `--format markdown` or `--expand body.storage`, or read the page.
- `comment get` and `comment replies` look among footer comments unless given `--location inline`, and the wrong family answers 404.
- `comment list` returns one flat list of both families and every reply. `parentCommentId` and `depth` carry the threads, and inline entries carry `resolutionStatus`. Writes reach footer comments only.
- `property set` replaces the whole value the key holds.
- Confluence often does not render inline SVG, so upload diagrams as PNG.

## Output and errors

- `warnings` on a `jira search` means Jira ignored part of the query, such as a status that does not exist, so the items are empty or wrong. Fix the query before using them.
- A search page carries `nextPageToken`; pass it as `--page-token`, and stop at `null`, not at a short page. `--all` follows every page whatever `--limit` says, and `--all --stream` writes JSONL.
- A `projects_filter` or `spaces_filter` on the profile is added to queries that name no project or space, so a search can miss results outside it. Name one to search elsewhere.
- `jira create`, `confluence create` and `confluence get` return the `url` people open; give the user that.
- A failure is one JSON object on stderr with `status`, `operation`, Atlassian's body as `details`, and a `hint` when the remedy is known. Exit codes: `1` generic, `2` usage, `3` authentication or no credential, `4` not found, `5` rate limited, `6` server error. `--stream` can fail after printing results, so check the code.
- Reads already retry a 429. Before repeating one, wait `retryAfterSeconds`, or from two seconds doubling when it is absent; when that runs to minutes, stop and report `rateLimitReason`.

## Authentication

- A 401 can mean an expired credential, a token sent to the wrong host or a missing scope. Read the `hint`, and do not replace credentials because one endpoint refused them.
- A 403 that names an IP allowlist is about the network, not the credential. The CLI goes through `HTTPS_PROXY` when it is set, so check that before asking the user.
- `config validate` checks credentials against Jira, so a Confluence-only profile can fail it and still work. Check that one with `confluence space list`.
- `auth login` waits for a person in a browser: ask the user to run it. On a machine without one they add `--no-browser`, and over SSH forward the callback port first with `ssh -L 8976:127.0.0.1:8976 <host>` (the profile's `redirect_port`, 8976 unless set).
- `401 "scope does not match"` under OAuth: the user enables the scope on the app, adds it to the profile's `scopes` and runs `auth login` again; the existing token does not gain it. Agile commands, Confluence v2 reads and property or comment writes each need granular scopes, listed under Authentication in the [README](https://github.com/junyeong-ai/atlassian-cli#readme).
- `config edit` opens an interactive editor. Edit the file `config path` names instead.
