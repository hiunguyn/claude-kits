# Claude Kits

Two Claude Code plugins that make AI-assisted development safe and traceable:

| Plugin | What it does |
|---|---|
| **starter** | Stops secrets from reaching Claude: it blocks secret files, removes secrets from what tools return, refuses prompts that hold a secret, and writes safe settings. |
| **wf** | A four-stage development workflow — analysis, design, test cases, code — where each stage is approved by the developer before the next starts, and approved work is locked. |

Both plugins run one small Rust binary, `kit`, through `bin/kit.sh`. Use `starter` alone in any project. Add `wf` where you want the workflow.

**New here? Read the [user guide](docs/guide.md).**

## Requirements

- Claude Code.
- Native Windows: [Git for Windows](https://git-scm.com/download/win). The hooks run in Git Bash. Install it first: without it the hooks cannot start.
- Linux and WSL2: `bubblewrap` and `socat` for the Claude Code sandbox (`sudo apt install bubblewrap socat`). Recommended, not required.
- macOS: nothing more.

Binaries are built for Windows x64, Linux x64, and macOS arm64 and x64.

## Install

In Claude Code:

```
/plugin marketplace add hiunguyn/claude-kits
/plugin install starter@claude-kits
/plugin install wf@claude-kits
```

Restart Claude Code. Then, in the project repository:

```
/starter:setup            # shows the settings it would write; writes nothing
/starter:setup --yes      # writes them (a copy of each file is kept as settings.json.kit.bak)
/wf:init                  # writes .claude/kit.toml for this repository; check it, then commit it
/starter:doctor           # checks the installation
```

Restart Claude Code once more so that the new settings apply.

To have teammates offered both plugins when they open the project, use `/starter:setup --yes --marketplace hiunguyn/claude-kits` and commit `.claude/settings.json`.

## Commands

| Command | Plugin | What it does |
|---|---|---|
| `/starter:setup [--yes] [--marketplace owner/repo]` | starter | Writes the security settings of the project and the user |
| `/starter:doctor` | starter | Checks the binary, the settings and the sandbox |
| `/wf:init` | wf | Writes `.claude/kit.toml` from what the repository shows |
| `/wf:status` | wf | The feature of this branch, the state of each stage, the next step |
| `/wf:analysis` | wf | Stage 1: the requirements and their checklist |
| `/wf:design` | wf | Stage 2 (full path only): the design |
| `/wf:test-cases` | wf | Stage 3: the test cases and the acceptance test code |
| `/wf:implement` | wf | Stage 4: code and unit tests until the locked acceptance tests pass |
| `/wf:implement-opus` | wf | Stage 4 on Opus, only for a risk-zone change or after 3 failed attempts |
| `/wf:review` | wf | AI review of the branch before the human review |
| `/wf:approve <stage> [--yes]` | wf | Records the developer's approval of a stage. Developer only |
| `/wf:revise <stage> --reason <text>` | wf | Reopens an approved stage. Developer only |

Claude cannot run `/wf:approve`, `/wf:revise` or the stage commands by itself: only the developer types them.

## Update

```
claude plugin marketplace update claude-kits
claude plugin update starter@claude-kits
claude plugin update wf@claude-kits
```

Restart Claude Code. `/starter:doctor` shows `ok binary X.Y.Z matches the plugin` when the update is complete.

## Repository layout

```
.claude-plugin/marketplace.json     the marketplace: plugins wf and starter
plugins/wf/                         skills, hooks, templates of the workflow
plugins/starter/                    skills and hooks of the security controls
plugins/*/bin/                      kit.sh and the binaries (committed by the release workflow)
crates/kit/                         Rust source of the kit binary
crates/kit/rules/bt.json            secret text patterns, generated from gitleaks
launcher/kit.sh                     source of plugins/*/bin/kit.sh
scripts/                            sync-bin.sh, update-gitleaks-rules.py
docs/guide.md                       user guide
```

## Develop

```
cargo test
cargo build --release
scripts/sync-bin.sh                     # copies the launcher and this machine's binary into both plugins
claude --plugin-dir plugins/starter --plugin-dir plugins/wf
target/release/kit selftest             # every block and allow case of the security hooks
```

To refresh the secret patterns from a new gitleaks release:
`python3 -I scripts/update-gitleaks-rules.py <gitleaks.toml> <tag> [LICENSE]`.

## Release

1. Raise `version` in `crates/kit/Cargo.toml`, run `cargo build`, and commit `Cargo.toml` with `Cargo.lock`.
2. Push a tag `vX.Y.Z` that matches it.

The release workflow then:
- tests the code and builds the four binaries;
- runs `kit selftest` on each;
- attaches them, with `SHA256SUMS`, to the GitHub Release;
- sets the version of both `plugin.json` files and commits the binaries into `plugins/*/bin/` on `main`.

Users get an update only when the version changes.

## License

MIT, see [LICENSE](LICENSE). The secret text patterns in `crates/kit/rules/bt.json` come from [gitleaks](https://github.com/gitleaks/gitleaks), MIT, see [LICENSE.gitleaks](crates/kit/rules/LICENSE.gitleaks).
