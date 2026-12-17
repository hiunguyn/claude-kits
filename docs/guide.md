# Claude Kits user guide

This guide is for developers who use the kit in their daily work. It explains how to set up a project, how the workflow runs from a ticket to a merged change, and what to do when the kit stops something.

- [1. Set up](#1-set-up)
- [2. What starter protects](#2-what-starter-protects)
- [3. The workflow](#3-the-workflow)
- [4. Rules the workflow guard enforces](#4-rules-the-workflow-guard-enforces)
- [5. Good habits](#5-good-habits)
- [6. When something is refused](#6-when-something-is-refused)
- [7. Known limits](#7-known-limits)

## 1. Set up

### 1.1 Once per machine

1. **On native Windows, install [Git for Windows](https://git-scm.com/download/win) first.** The kit's hooks run in Git Bash. Without it, the hooks cannot start, and Claude Code treats that as a non-blocking error. The security hooks then do not run, and `/starter:doctor` cannot tell you.
2. On Linux and WSL2, install the sandbox tools: `sudo apt install bubblewrap socat`.
3. In Claude Code, install both plugins, then restart Claude Code:
   ```
   /plugin marketplace add hiunguyn/claude-kits
   /plugin install starter@claude-kits
   /plugin install wf@claude-kits
   ```

### 1.2 Once per repository

1. **`/starter:setup`.** This shows the settings it would write and writes nothing.
2. **`/starter:setup --yes`.** This writes them:
   - **The project's `.claude/settings.json`** (commit it):
     - deny rules for the secret files of the repository;
     - the bypass-permissions mode turned off;
     - with `--marketplace hiunguyn/claude-kits`, the marketplace and both plugins, so that teammates are offered them.
   - **Your `~/.claude/settings.json`:**
     - deny rules for the credential stores in your home folder;
     - deny rules for the commands that print a stored token;
     - the bypass-permissions mode turned off;
     - chat history kept at most 30 days (`cleanupPeriodDays`). A lower value you set is kept.

   Each file is backed up to `settings.json.kit.bak` before it is changed. Running the command again changes nothing. A settings file that is not valid JSON is never overwritten: fix it by hand.
3. **`/wf:init`** (only if you use the workflow). This writes `.claude/kit.toml`. Claude Code asks you to approve the write, because the file is in `.claude/`. Check every value it marks as a guess, then commit the file.
4. **Restart Claude Code**, then run **`/starter:doctor`**. Every line should start with `ok`. Each `WARN` line says what to fix.

`/starter:doctor` also runs at the start of every session and shows only the warnings.

### 1.3 `.claude/kit.toml`

```toml
feature_id_pattern = "^[A-Z][A-Z0-9]+-[0-9]+$"                 # the issue key, such as ABC-123
branch_pattern     = "^feature/(?P<id>[A-Z][A-Z0-9]+-[0-9]+)-"  # where the key sits in the branch name
main_branch        = "main"

test_paths   = ["src/test/acceptance/**"]   # where acceptance tests live
test_command = "./gradlew acceptanceTest"   # runs only those tests

[risk_zones]                                # globs from the repository root; ** crosses folders
authentication      = ["src/main/java/**/auth/**"]
access_control      = ["src/main/java/**/security/**"]
personal_data       = ["src/main/java/**/member/**"]
external_interfaces = ["src/main/java/**/client/**"]
database_schema     = ["src/main/resources/db/migration/**"]
```

The kit finds the current feature from the branch name: on `feature/ABC-12-password-reset` the feature is `ABC-12`. On any other branch, the workflow stays out of the way.

## 2. What starter protects

### 2.1 Files Claude cannot read

| Entry | Blocked | Still allowed |
|---|---|---|
| BF-1 | `.env`, `.env.*` anywhere in the repository | `.env.example` |
| BF-2 | Private keys and certificates: `*.pem`, `*.key`, `*.p12`, `*.pfx`, `*.ppk`, `id_rsa`, `id_ed25519` | `*.pub` |
| BF-3 | Folders `secrets/`, `credentials/`. Files `secrets.*`, `credentials.*` | `SecretService.java` and other names that only contain the word |
| BF-4 | `~/.ssh` and the cloud and git credential stores: `~/.aws`, `~/.azure`, `~/.config/gcloud`, `~/.gnupg`, `~/.okta`, `~/.vault-token`, `~/.terraformrc`, `~/.terraform.d/credentials.tfrc.json`, `~/.netrc`, `~/.git-credentials`, Claude Code's own sign-in file | `~/.ssh/known_hosts`, `~/.ssh/*.pub`. `git push` over SSH still works |
| BF-5 | Tool credentials: `~/.npmrc`, `~/.pypirc`, `~/.docker/config.json`, `~/.kube/config`, `~/.config/gh`. Commands that print a token: `gh auth token`, `gh auth status --show-token`, `kubectl config view --raw`, `kubectl config view -o jsonpath=...`, `docker-credential-<helper> get` | `npm install`, `pip install`, `docker pull`, `kubectl get pods`, `gh pr list` |

The block applies to the Read, Grep, Glob, Edit and Write tools, and to the paths a Bash command names, such as `cat .env`.

### 2.2 Secrets found by their text

| Entry | Secrets |
|---|---|
| BT-1 | Private key blocks (`-----BEGIN ... PRIVATE KEY-----`) |
| BT-2 | AWS access key IDs, Google API keys, Azure client secrets |
| BT-3 | GitHub and GitLab tokens |
| BT-4 | Anthropic and OpenAI API keys |
| BT-5 | npm and PyPI tokens |
| BT-6 | Database URLs with a password: `postgres://user:password@host` (also `mysql`, `mongodb`) |

The patterns come from [gitleaks](https://github.com/gitleaks/gitleaks). Example values pass, such as a key ID ending in `EXAMPLE`, `<token>`, or `${DB_PASSWORD}`.

The kit acts in four places:
- **What a tool returns.** A secret in a file Claude reads, in a command's output, or in an MCP answer is replaced by `[REDACTED:BT-3 github-pat]` before Claude sees it.
- **What Claude writes or runs.** A tool call that holds a secret is refused, for example writing a key into a file or putting it in a commit message.
- **What you type.** A prompt that holds a secret is refused before it reaches the model.
- **The settings.** The deny rules of `/starter:setup` block the same files even if a hook cannot run.

## 3. The workflow

### 3.1 Stages and checkpoints

| Stage | You type | Model | Claude writes | Ends with |
|---|---|---|---|---|
| 1 Analysis | `/wf:analysis <ticket text or link>` | Opus, high | `<KEY>_requirements.md`, `<KEY>_requirements-checklist.md` | `/wf:approve analysis` |
| 2 Design (full path) | `/wf:design` | Opus, high | `<KEY>_design.md` | `/wf:approve design` |
| 3 Test cases | `/wf:test-cases` | Sonnet, high | `<KEY>_test-cases.md` and acceptance tests under `test_paths` | `/wf:approve test-cases` |
| 4 Code | `/wf:implement` | Sonnet, medium | code and unit tests | all tests pass |
| 4 Review | `/wf:review` | Opus, high | `<KEY>_ai-review.md` | merge request |
| Checkpoint 4 | — | — | — | a reviewer approves and merges |

All documents are in `docs/features/<KEY>/`. Each stage starts only when the stage before is approved.

**Type `/clear` after each approval**, so that each stage runs in a fresh session with only what it needs.

### 3.2 Full path and short path

`/wf:analysis` proposes a path in the requirements (`- Path: full` or `- Path: short`):
- **Full path:** analysis, then design, then test cases, then code.
- **Short path:** for a small change that needs no design. Stage 1 writes the requirements, the test cases and the acceptance tests together, and `/wf:approve analysis` approves all three. There is no design, and no separate test-case checkpoint.

**A change that touches a risk zone always takes the full path.** The kit enforces this. `/wf:approve analysis` refuses the short path when the branch already changes a file in a risk zone. On the short path, Claude cannot write into a risk zone (W8).

### 3.3 Approving a stage

1. Have the responsible person review the stage's document and handle their feedback.
2. For the analysis, fill H1 to H4 of the requirements checklist with `yes`. Claude answers A1 to A5, and every finding needs a decision.
3. Type `/wf:approve <stage>`. It shows what it would record and writes nothing. It also lists every reason it refuses, such as a missing section, an open question without an answer, or a checklist item not answered.
4. Type `/wf:approve <stage> --yes`. It appends the approval to `docs/features/<KEY>/approvals.yml`, with your `git config user.email`, the time, and the sha256 of each approved file.
5. Commit `approvals.yml` with the documents. Then `/clear`, and start the next stage.

From then on the approved files are locked: Claude cannot change them. On the test-cases checkpoint the acceptance tests are locked too, so stage 4 must make the code pass them.

### 3.4 Changing an approved stage

```
/wf:revise <stage> --reason <why the approved output changes>
```

Example: `/wf:revise analysis --reason client changed the link lifetime`.

- The stage opens again, and Claude may change its files.
- Every later stage that was approved is reopened and needs a new approval.
- Fix the documents, then approve the stage again, and each later stage after it.

To move a short-path feature to the full path:
1. `/wf:revise analysis --reason needs a design: <why>`.
2. Change `- Path: short` to `- Path: full` in the requirements and update H3.
3. `/wf:approve analysis --yes`.
4. Go on with `/wf:design`.

### 3.5 Stage 4: code, review, merge

1. **`/wf:implement`.** Claude first runs `test_command` and confirms the acceptance tests fail on the current code. It then writes code and unit tests until every test passes. It never edits a locked test.
2. **When it gets stuck**, after 3 failed attempts on the same problem, Claude stops. Start a new session and type:
   ```
   /wf:implement-opus reason: 3 failed attempts <what failed>
   ```
   `/wf:implement-opus` is also allowed without a reason when the change is in a risk zone: when the branch touches one, or when the approved design names one in `- Risk zones touched:`. Otherwise it is refused before it reaches the model. Each use is logged in `docs/features/<KEY>/model-log.yml`.
3. **`/clear`, then `/wf:review`.** Opus reviews the branch against the code-review checklist and writes `<KEY>_ai-review.md`. It is an extra check, not the approval. Fix what it finds with `/wf:implement`.
4. **Commit and push** the code, the tests and `docs/features/<KEY>/`. Open the merge request with `<KEY>` in its title.
5. **Checkpoint 4.** A reviewer other than you reads the change first and the AI review after, then approves and merges. Never merge your own merge request. Claude never approves or merges.

### 3.6 After the merge

- Delete the feature branch, and close the issue.
- `docs/features/<KEY>/` is now the record of that change. It is never edited again, and the kit stops Claude from changing it from any other branch (W9).
- Put what must last, such as a business rule or a design decision, in the tests and in `CLAUDE.md`.
- A later change or a defect fix is a new feature with a new key and a new branch.

### 3.7 Where am I?

`/wf:status` shows the feature, the path, the state of each stage, the number of locked files, and the next step. Run it whenever you are unsure.

## 4. Rules the workflow guard enforces

The guard checks every Edit, Write and NotebookEdit call, and the files a Bash command writes, moves or deletes. It never stops a command that only reads.

| Rule | Claude cannot |
|---|---|
| W1 | Write `approvals.yml` or `model-log.yml`, on any branch |
| W2 | Run `kit approve` or `kit revise` |
| W3 | Change a file that an approval holds |
| W4 | Change a locked acceptance test in stage 4 |
| W5 | Write the design before the analysis is approved, or on the short path |
| W6 | Write the test cases or the acceptance tests before the design is approved (full path) |
| W7 | Write code before the test cases (full path) or the analysis (short path) are approved |
| W8 | Write into a risk zone on the short path |
| W9 | Change the documents of another feature that has an approval record, such as a merged one |

On a branch that is not a feature branch, or without `kit.toml`, only W1, W2 and W9 apply. If the kit cannot read `kit.toml` or `approvals.yml`, the guard refuses every change until it is fixed (fail closed). A change to `.claude/kit.toml` itself is still allowed.

## 5. Good habits

- **`/clear` after each approval.** Each stage then starts with only its own inputs.
- **Keep `; $ \` ' | ( )` out of the arguments of `/wf:approve` and `/wf:revise`.** The arguments are pasted into your shell, and a `;` would run a second command.
- **Edit lines that hold a secret yourself.** Claude sees `[REDACTED:...]` in place of the secret, so an edit that copies that text does not match the file.
- **Never paste a real secret into a prompt.** The kit refuses it, but the prompt stays in the local session record. If it was real, change the secret.
- **Be honest about "3 failed attempts".** The kit cannot see the attempts: it takes your word, and it logs it.
- **Commit `approvals.yml` with the documents it approves**, so that the merge request carries the approval record.

## 6. When something is refused

| You see | Why | What to do |
|---|---|---|
| `kit: blocked, <path> may hold secrets (BF-n: ...)` | A secret file | Do not work around it. If the task needs a value, give Claude a placeholder |
| `kit: blocked, the tool input holds a secret (BT-n ...)` | Claude tried to write or run a secret | Use a placeholder such as `<token>` |
| `kit: the prompt holds a secret ...` | Your prompt holds a secret | Remove it and send the prompt again |
| `kit: blocked by workflow rule W3/W4 ...` | The file is approved and locked | If it really must change: `/wf:revise <stage> --reason ...` |
| `kit: blocked by workflow rule W5/W6/W7 ...` | A stage before is not approved | `/wf:status`, then approve the stage before |
| `kit: blocked by workflow rule W8 ...` | A risk zone on the short path | Move to the full path (section 3.4) |
| `kit: blocked by workflow rule W9 ...` | Another feature's record | Work on that feature on its own branch, or start a new feature |
| `Refused, nothing recorded:` followed by a list | `/wf:approve` found problems | Fix each item, then approve again |
| `/wf:implement-opus refused by the model-choice rule` | No risk zone and no stated reason | Use `/wf:implement`. After 3 failed attempts, give the reason |
| `kit: no binary for <os>-<arch>` | The plugin is incomplete | `/plugin update`. Every tool call is blocked until it is fixed |
| `the workflow guard ... fail closed` | `kit.toml` or `approvals.yml` cannot be read | Fix `kit.toml`, or restore `approvals.yml` from git |
| `WARN` in `/starter:doctor` | A setting or a tool is missing | Do what the line says |

## 7. Known limits

- The kit prevents accidents, not a deliberate bypass. A script that Claude writes and runs, `sh -c`, or a secret split into parts is not stopped.
- The workflow guard sees only the Bash commands that plainly write a file: `>`, `>>`, `tee`, `cp`, `mv`, `rm`, `touch`, `sed -i` and the like. A build tool or `git checkout -- <file>` can still change a locked file. The approval then stops holding: `/wf:status` shows it, and stage 4 closes until it is fixed.
- `by` in `approvals.yml` is `git config user.email`, which you set yourself. The git host's merge record is the real record at checkpoint 4.
- The code-review checklist is temporary.
- There is no merge check in CI yet. The git host's own rules (no self-merge, a required reviewer) do that job for now.
