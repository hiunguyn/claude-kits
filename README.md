# Claude Kits

A Claude Code plugin marketplace with two plugins:

- **wf**: the development workflow (analysis, design, test cases, code and review), its approvals and its document templates.
- **starter**: security controls that stop secrets from reaching Claude, and the setup of the security settings.

Both plugins run one Rust binary, `kit`, through `bin/kit.sh`. On native Windows, Git for Windows is required.

## Install

```
/plugin marketplace add <org>/claude-kits
/plugin install starter@claude-kits
/plugin install wf@claude-kits
/starter:setup
```

Type `/wf:init` to create `.claude/kit.toml` for the project, check it and commit it. `/starter:doctor` checks the installation.

## Develop

```
cargo test
cargo build --release
scripts/sync-bin.sh                     # copies the launcher and this machine's binary into both plugins
claude --plugin-dir plugins/starter --plugin-dir plugins/wf
```

A tag `vX.Y.Z` that matches `crates/kit/Cargo.toml` builds the binaries for Windows, Linux and macOS, attaches them to the GitHub Release and commits them into `plugins/*/bin/`.

## License

MIT, see [LICENSE](LICENSE). The secret text patterns in `crates/kit/rules/bt.json` come from [gitleaks](https://github.com/gitleaks/gitleaks), MIT, see [LICENSE.gitleaks](crates/kit/rules/LICENSE.gitleaks).
