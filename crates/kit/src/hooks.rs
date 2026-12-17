//! The starter plugin's security hooks (design 6.1). Each returns the JSON to print, or None to let the event through.

use crate::files::Ctx;
use crate::secrets::Rules;
use crate::shell;
use serde_json::{Value, json};

const DONT_BYPASS: &str = "Do not try to reach it another way. If the task needs it, ask the developer.";

fn ctx(input: &Value) -> Ctx {
    let cwd = input["cwd"].as_str().map(str::to_owned)
        .or_else(|| std::env::current_dir().ok().map(|d| d.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "/".into());
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    Ctx::new(&cwd, home.as_deref())
}

fn deny(reason: String) -> Option<String> {
    Some(json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}}).to_string())
}

/// Paths a tool call names, each with whether it is known to be a folder.
fn named_paths(tool: &str, ti: &Value) -> Vec<(String, bool)> {
    let s = |k: &str| ti[k].as_str().map(str::to_owned);
    let mut out: Vec<(String, bool)> = Vec::new();
    match tool {
        "Read" | "Edit" | "Write" | "MultiEdit" => out.extend(s("file_path").map(|p| (p, false))),
        "NotebookEdit" => out.extend(s("notebook_path").map(|p| (p, false))),
        "Glob" => out.extend(s("path").map(|p| (p, true))),
        "Grep" => {
            out.extend(s("path").map(|p| (p, false)));
            // A Grep over `.env*` or `*.pem` reads those files: check the glob's last part as a file name.
            if let Some(g) = s("glob") {
                let name = g.rsplit('/').next().unwrap_or("").replace('*', "");
                if !name.is_empty() { out.push((name, false)); }
            }
        }
        "Bash" => {
            for cmd in shell::commands(ti["command"].as_str().unwrap_or("")) {
                out.extend(shell::path_words(&cmd).into_iter().map(|w| (w.to_owned(), w.ends_with('/'))));
            }
        }
        _ => {}
    }
    out
}

/// PreToolUse: BF-1..5 by path, the BF-5 token commands, and BT secrets in the tool input (write side).
pub fn pre_tool(input: &Value) -> Option<String> {
    let tool = input["tool_name"].as_str().unwrap_or("");
    let ti = &input["tool_input"];
    let c = ctx(input);
    for (raw, dir_hint) in named_paths(tool, ti) {
        let path = c.normalize(&raw);
        let is_dir = dir_hint || std::fs::metadata(&path).is_ok_and(|m| m.is_dir());
        if let Some((id, why)) = c.blocked(&path, is_dir) {
            return deny(format!("kit: blocked, {raw} may hold secrets ({id}: {why}). {DONT_BYPASS}"));
        }
    }
    if tool == "Bash" {
        for cmd in shell::commands(ti["command"].as_str().unwrap_or("")) {
            if let Some(name) = shell::token_command(&cmd) {
                return deny(format!("kit: blocked, `{name}` prints a stored token (BF-5). {DONT_BYPASS}"));
            }
        }
    }
    if let Some(f) = Rules::get().first_in_value(ti) {
        return deny(format!(
            "kit: blocked, the tool input holds a secret ({} {}). Never write, send or run a real secret; use a placeholder such as <token>.",
            f.bt, f.id));
    }
    None
}

/// PostToolUse: replace BT secrets in the output before Claude receives it (read side).
pub fn post_tool(input: &Value) -> Option<String> {
    let new = Rules::get().redact_value(&input["tool_response"])?;
    Some(json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "updatedToolOutput": new}}).to_string())
}

/// UserPromptSubmit: refuse a prompt that holds a BT secret, before it reaches the model.
pub fn prompt(input: &Value) -> Option<String> {
    let f = Rules::get().find(input["prompt"].as_str().unwrap_or("")).into_iter().next()?;
    Some(json!({"decision": "block", "reason": format!(
        "kit: the prompt holds a secret ({} {}). It was not sent to the model. Remove it and send the prompt again. \
         If the secret is real, change it: it stays in the local session record.", f.bt, f.id)}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::fake;

    fn pre(tool: &str, ti: Value) -> Option<String> {
        pre_tool(&json!({"tool_name": tool, "tool_input": ti, "cwd": "/tmp/kit-test-proj"}))
    }

    #[test]
    fn file_tools_and_bash_are_blocked_on_bf_entries() {
        assert!(pre("Read", json!({"file_path": "/tmp/kit-test-proj/.env.production"})).unwrap().contains("BF-1"));
        assert!(pre("Bash", json!({"command": "cat .env"})).unwrap().contains("BF-1"));
        assert!(pre("Bash", json!({"command": "cat ~/.aws/credentials"})).unwrap().contains("BF-4"));
        assert!(pre("Bash", json!({"command": "docker run -v $HOME/.aws:/root/.aws img"})).unwrap().contains("BF-4"));
        assert!(pre("Grep", json!({"pattern": "KEY", "glob": "**/.env*"})).unwrap().contains("BF-1"));
        assert!(pre("Bash", json!({"command": "gh auth token"})).unwrap().contains("BF-5"));
        assert!(pre("Edit", json!({"file_path": "certs/server.key", "old_string": "a", "new_string": "b"})).unwrap().contains("BF-2"));
    }

    #[test]
    fn allow_cases_pass() {
        for (tool, ti) in [
            ("Read", json!({"file_path": "/tmp/kit-test-proj/.env.example"})),
            ("Bash", json!({"command": "cat ~/.ssh/known_hosts && git push"})),
            ("Bash", json!({"command": "npm install && kubectl get pods && gh pr list"})),
            ("Bash", json!({"command": "git commit -m \"remove .env from the docs\""})),
            ("Read", json!({"file_path": "src/SecretService.java"})),
            ("Grep", json!({"pattern": "TODO", "glob": "*.ts"})),
            ("WebFetch", json!({"url": "https://example.com", "prompt": "summarize"})),
        ] {
            assert_eq!(pre(tool, ti.clone()), None, "{tool} {ti}");
        }
    }

    #[test]
    fn secrets_in_tool_input_are_blocked_and_in_output_redacted() {
        for (id, text) in fake::all() {
            let d = pre("Write", json!({"file_path": "notes.txt", "content": text})).unwrap_or_default();
            assert!(d.contains(id), "write side missed {id}");
            let out: Value = serde_json::from_str(&post_tool(&json!({"tool_response": {"stdout": text}})).unwrap()).unwrap();
            let s = out["hookSpecificOutput"]["updatedToolOutput"]["stdout"].as_str().unwrap();
            assert!(s.contains("[REDACTED:") && !s.contains(&text), "read side missed {id}: {s}");
            assert!(prompt(&json!({"prompt": format!("use {text}")})).unwrap().contains("\"block\""), "prompt missed {id}");
        }
        assert_eq!(post_tool(&json!({"tool_response": {"stdout": "all fine"}})), None);
        assert_eq!(prompt(&json!({"prompt": "add a login page"})), None);
    }
}
