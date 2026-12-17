//! `kit`: the one binary behind every hook and command of the `wf` and `starter` plugins.
//! See docs/kit-design.md, section 3.2.

mod approvals;
mod doctor;
mod files;
mod guard;
mod hooks;
mod project;
mod secrets;
mod selftest;
mod setup;
mod shell;
mod workflow;

use clap::{Parser, Subcommand, ValueEnum};
use std::io::Read;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(name = "kit", version, about = "Hooks and commands of the wf and starter plugins")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Entry points of the Claude Code hooks. Read the hook JSON on stdin.
    Hook {
        #[command(subcommand)]
        event: HookEvent,
    },
    /// Write the security settings (design 6.4). Without --yes, only show what would change.
    Setup {
        #[arg(long)]
        yes: bool,
        /// GitHub owner/repo of the kit marketplace, to enable both plugins for the project.
        #[arg(long)]
        marketplace: Option<String>,
    },
    /// Check the binary, the settings and the sandbox.
    Doctor,
    /// Record the developer's approval of a stage. Without --yes, only show what would be recorded.
    Approve {
        stage: Stage,
        #[arg(long)]
        yes: bool,
    },
    /// Record a revision of an approved stage. The reason is every word after --reason.
    Revise {
        stage: Stage,
        #[arg(long, required = true, num_args = 1.., allow_hyphen_values = true)]
        reason: Vec<String>,
    },
    /// Show the feature, the path, the state of each stage and the next step.
    Status,
    /// Run every block and allow case of the secret file and text lists through the guard.
    Selftest,
    /// Check approvals.yml against the branch (for the later CI).
    Check,
}

#[derive(Subcommand, Debug)]
enum HookEvent {
    PreTool { guard: Guard },
    PostTool,
    Prompt { guard: Guard },
    SessionStart,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq)]
enum Guard {
    Security,
    Workflow,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq)]
enum Stage {
    Analysis,
    Design,
    TestCases,
}

/// Exit code that makes Claude Code block a PreToolUse call or a prompt.
const BLOCK: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    // A panic must block, not let the call through: Claude Code treats any exit code but 2 as non-blocking.
    match std::panic::catch_unwind(|| run(cli)) {
        Ok(code) => code,
        Err(_) => ExitCode::from(BLOCK),
    }
}

fn run(cli: Cli) -> ExitCode {
    match cli.cmd {
        Cmd::Hook { event } => {
            let mut input = String::new();
            if std::io::stdin().read_to_string(&mut input).is_err() {
                eprintln!("kit: cannot read the hook input");
                return ExitCode::from(BLOCK);
            }
            let Ok(input) = serde_json::from_str::<serde_json::Value>(&input) else {
                eprintln!("kit: hook input is not JSON");
                return ExitCode::from(BLOCK);
            };
            let out = match event {
                HookEvent::PreTool { guard: Guard::Security } => hooks::pre_tool(&input),
                HookEvent::PostTool => hooks::post_tool(&input),
                HookEvent::Prompt { guard: Guard::Security } => hooks::prompt(&input),
                HookEvent::PreTool { guard: Guard::Workflow } => guard::pre_tool(&input),
                HookEvent::Prompt { guard: Guard::Workflow } => guard::prompt(&input),
                HookEvent::SessionStart => doctor::session_message(&cwd_of(&input)),
            };
            if let Some(out) = out {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        Cmd::Setup { yes, marketplace } => run_setup(yes, marketplace.as_deref()),
        Cmd::Doctor => {
            let checks = doctor::run(&std::env::current_dir().unwrap_or_default());
            for c in &checks {
                println!("{} {}", if c.ok { "ok  " } else { "WARN" }, c.text);
            }
            // WARN lines are advice, not a failure: exit 1 would stop /starter:doctor before it shows them.
            ExitCode::SUCCESS
        }
        Cmd::Approve { stage, yes } => report(workflow::approve(&here(), stage.name(), yes)),
        Cmd::Revise { stage, reason } => report(workflow::revise(&here(), stage.name(), &reason.join(" "))),
        Cmd::Status => {
            println!("{}", workflow::status(&here()));
            ExitCode::SUCCESS
        }
        Cmd::Selftest => {
            let results = selftest::run();
            for r in &results {
                println!("{}", r.line);
            }
            let failed = results.iter().filter(|r| !r.ok).count();
            println!("kit selftest {}: {} cases, {failed} failed", env!("CARGO_PKG_VERSION"), results.len());
            if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        other => not_yet(&format!("{other:?}")),
    }
}

fn here() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_default()
}

/// Prints the result; a refusal lists every reason on stderr and exits 1, so a `!` line shows it as it is.
fn report(r: Result<String, Vec<String>>) -> ExitCode {
    match r {
        Ok(out) => { println!("{out}"); ExitCode::SUCCESS }
        Err(problems) => {
            eprintln!("Refused, nothing recorded:");
            for p in problems { eprintln!("- {p}"); }
            ExitCode::FAILURE
        }
    }
}

impl Stage {
    fn name(self) -> &'static str {
        match self { Stage::Analysis => "analysis", Stage::Design => "design", Stage::TestCases => "test-cases" }
    }
}

fn cwd_of(input: &serde_json::Value) -> std::path::PathBuf {
    input["cwd"].as_str().map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

fn run_setup(yes: bool, marketplace: Option<&str>) -> ExitCode {
    if marketplace.is_some_and(|m| !setup::valid_repo(m)) {
        eprintln!("kit setup: --marketplace takes a GitHub owner/repo, such as acme/claude-kits");
        return ExitCode::FAILURE;
    }
    let root = setup::project_root(&std::env::current_dir().unwrap_or_default());
    let Some(config) = setup::config_dir() else {
        eprintln!("kit setup: neither HOME nor USERPROFILE is set");
        return ExitCode::FAILURE;
    };
    let plans = match (setup::plan_project(&root, marketplace), setup::plan_user(&config)) {
        (Ok(p), Ok(u)) => [p, u],
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("kit setup: {e}. Nothing was written.");
            return ExitCode::FAILURE;
        }
    };
    for p in &plans {
        println!("{}: {}", p.file.display(), if p.changes.is_empty() { "nothing to change" } else { "" });
        for c in &p.changes {
            println!("  {c}");
        }
    }
    if plans.iter().all(|p| p.changes.is_empty()) {
        return ExitCode::SUCCESS;
    }
    if !yes {
        println!("Nothing written. Type /starter:setup --yes to write these changes (a copy of each file is kept as settings.json.kit.bak).");
        return ExitCode::SUCCESS;
    }
    for p in &plans {
        if let Err(e) = setup::apply(p) {
            eprintln!("kit setup: {e}");
            return ExitCode::FAILURE;
        }
    }
    println!("Written. Restart Claude Code so the new settings apply.");
    ExitCode::SUCCESS
}

fn not_yet(what: &str) -> ExitCode {
    eprintln!("kit: not implemented yet: {what}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("kit").chain(args.iter().copied()))
    }

    #[test]
    fn revise_reason_takes_every_word_after_the_flag() {
        let cli = parse(&["revise", "analysis", "--reason", "client", "changed", "scope"]).unwrap();
        let Cmd::Revise { stage, reason } = cli.cmd else { panic!("not revise") };
        assert_eq!(stage, Stage::Analysis);
        assert_eq!(reason.join(" "), "client changed scope");
    }

    #[test]
    fn approve_refuses_unknown_stage_and_flags() {
        assert!(parse(&["approve", "code"]).is_err());
        assert!(parse(&["approve", "analysis", "--force"]).is_err());
        assert!(parse(&["approve", "test-cases", "--yes"]).is_ok());
    }

    #[test]
    fn revise_needs_a_reason() {
        assert!(parse(&["revise", "design"]).is_err());
        assert!(parse(&["revise", "design", "--reason"]).is_err());
    }
}
