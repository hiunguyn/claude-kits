//! `kit doctor`: checks what can go wrong after install (design 6.1). Run at SessionStart and by hand.
//! It cannot report a missing Git Bash: without it the launcher, and so doctor, never runs (design section 10).

use crate::setup;
use std::path::Path;

pub struct Check {
    pub ok: bool,
    pub text: String,
}

fn ok(text: impl Into<String>) -> Check {
    Check { ok: true, text: text.into() }
}

fn warn(text: impl Into<String>) -> Check {
    Check { ok: false, text: text.into() }
}

/// The plugin.json next to the running binary (`<plugin>/bin/kit-*` -> `<plugin>/.claude-plugin/plugin.json`).
fn plugin_version() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let manifest = exe.parent()?.parent()?.join(".claude-plugin").join("plugin.json");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(manifest).ok()?).ok()?;
    v["version"].as_str().map(str::to_owned)
}

fn on_path(program: &str) -> bool {
    let sep = if cfg!(windows) { ';' } else { ':' };
    std::env::var("PATH").unwrap_or_default().split(sep).any(|d| Path::new(d).join(program).is_file())
}

pub fn run(cwd: &Path) -> Vec<Check> {
    let mut out = Vec::new();
    let mine = env!("CARGO_PKG_VERSION");
    match plugin_version() {
        Some(v) if v == mine => out.push(ok(format!("binary {mine} matches the plugin"))),
        Some(v) => out.push(warn(format!("binary {mine} does not match plugin {v}: run /plugin update"))),
        None => out.push(ok(format!("binary {mine} (not run from a plugin folder)"))),
    }
    let root = setup::project_root(cwd);
    let plans = [Some(setup::plan_project(&root, None)), setup::config_dir().map(|d| setup::plan_user(&d))];
    for plan in plans.into_iter().flatten() {
        match plan {
            Ok(p) if p.changes.is_empty() => out.push(ok(format!("{} has the security settings", p.file.display()))),
            Ok(p) => out.push(warn(format!(
                "{} misses {} security setting(s): type /starter:setup to see them, /starter:setup --yes to write them",
                p.file.display(), p.changes.len()))),
            Err(e) => out.push(warn(e)),
        }
    }
    if cfg!(target_os = "linux") {
        let missing: Vec<&str> = ["bwrap", "socat"].into_iter().filter(|p| !on_path(p)).collect();
        if missing.is_empty() {
            out.push(ok("sandbox tools found (bwrap, socat)"));
        } else {
            out.push(warn(format!(
                "the sandbox cannot run, {} not found: install bubblewrap and socat (e.g. sudo apt install bubblewrap socat)",
                missing.join(", "))));
        }
    } else if cfg!(windows) {
        out.push(ok("native Windows has no sandbox: the deny rules and the hooks are the only protection"));
    }
    out
}

/// The SessionStart message: the warnings only, or None when all is well.
pub fn session_message(cwd: &Path) -> Option<String> {
    let warnings: Vec<String> = run(cwd).into_iter().filter(|c| !c.ok).map(|c| c.text).collect();
    (!warnings.is_empty()).then(|| {
        serde_json::json!({"systemMessage": format!("kit doctor:\n- {}", warnings.join("\n- "))}).to_string()
    })
}
