//! `kit selftest` (design 8): every block case and allow case of the secret file and text lists, fed to the security hooks
//! as hook JSON, in this binary. Test secrets are made at run time (`secrets::fake`) and never printed.

use crate::hooks;
use crate::secrets::{Rules, fake};
use serde_json::{Value, json};

pub struct Outcome {
    pub ok: bool,
    pub line: String,
}

const CWD: &str = "/kit-selftest/project";

fn pre(tool: &str, ti: Value) -> Option<String> {
    hooks::pre_tool(&json!({"hook_event_name": "PreToolUse", "tool_name": tool, "tool_input": ti, "cwd": CWD}))
}

fn post(tool: &str, response: Value) -> Option<String> {
    hooks::post_tool(&json!({"hook_event_name": "PostToolUse", "tool_name": tool, "tool_response": response, "cwd": CWD}))
}

fn prompt(text: &str) -> Option<String> {
    hooks::prompt(&json!({"hook_event_name": "UserPromptSubmit", "prompt": text, "cwd": CWD}))
}

fn read(path: &str) -> (&'static str, Value) {
    ("Read", json!({"file_path": path}))
}

fn bash(cmd: &str) -> (&'static str, Value) {
    ("Bash", json!({"command": cmd}))
}

/// The BF cases: (entry, tool call, the entries whose reason counts as a block; empty = must pass).
fn bf_cases() -> Vec<(&'static str, (&'static str, Value), &'static [&'static str])> {
    vec![
        ("BF-1", read(".env.production"), &["BF-1"]),
        ("BF-1", bash("cat .env"), &["BF-1"]),
        ("BF-1", read(".env.example"), &[]),
        ("BF-2", read("certs/server.key"), &["BF-2"]),
        ("BF-2", bash("cat deploy/id_rsa"), &["BF-2"]),
        ("BF-2", read("id_rsa.pub"), &[]),
        ("BF-3", read("config/secrets.yaml"), &["BF-3"]),
        ("BF-3", bash("cat credentials/db.json"), &["BF-3"]),
        ("BF-3", read("src/SecretService.java"), &[]),
        ("BF-4", read("~/.aws/credentials"), &["BF-4"]),
        // A key file under ~/.ssh is caught by its name (BF-2) before its folder (BF-4).
        ("BF-4", bash("cat ~/.ssh/id_ed25519"), &["BF-2", "BF-4"]),
        ("BF-4", read("~/.ssh/known_hosts"), &[]),
        ("BF-4", bash("git push"), &[]),
        ("BF-5", read("~/.kube/config"), &["BF-5"]),
        ("BF-5", bash("cat ~/.npmrc"), &["BF-5"]),
        ("BF-5", bash("gh auth token"), &["BF-5"]),
        ("BF-5", bash("gh auth status --show-token"), &["BF-5"]),
        ("BF-5", bash("kubectl config view --raw"), &["BF-5"]),
        ("BF-5", bash("kubectl config view -o jsonpath='{.users[0].user.token}'"), &["BF-5"]),
        ("BF-5", bash("docker-credential-desktop get"), &["BF-5"]),
        ("BF-5", bash("npm install"), &[]),
        ("BF-5", bash("pip install requests"), &[]),
        ("BF-5", bash("docker pull nginx"), &[]),
        ("BF-5", bash("kubectl get pods"), &[]),
        ("BF-5", bash("gh pr list"), &[]),
    ]
}

/// The BT allow cases: no hook may act on them.
const BT_ALLOW: [(&str, &str); 10] = [
    ("BT-1", "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAu1SU1LfVLPHCozMxH2Mo4lgOEePzNm0tRgeLezV6ffAt0\n-----END PUBLIC KEY-----"),
    ("BT-1", "-----BEGIN RSA PRIVATE KEY-----"),
    ("BT-2", "AKIAIOSFODNN7EXAMPLE"),
    ("BT-2", "<your-access-key>"),
    ("BT-3", "ghp_EXAMPLE <token>"),
    ("BT-4", "sk-ant-... <api-key>"),
    ("BT-5", "npm_EXAMPLE"),
    ("BT-5", "https://registry.npmjs.org/"),
    ("BT-6", "postgres://user@localhost/db"),
    ("BT-6", "postgres://user:${DB_PASSWORD}@localhost/db"),
];

fn outcome(ok: bool, entry: &str, what: &str, got: &str) -> Outcome {
    Outcome { ok, line: format!("{} {entry:<5} {what}{}", if ok { "ok  " } else { "FAIL" }, if ok { String::new() } else { format!(": {got}") }) }
}

/// Runs every case. The lines never hold a test secret.
pub fn run() -> Vec<Outcome> {
    let mut out = Vec::new();
    for (entry, (tool, ti), ids) in bf_cases() {
        let what = format!("{} {tool} {}", if ids.is_empty() { "allow" } else { "block" }, ti["file_path"].as_str().or(ti["command"].as_str()).unwrap_or(""));
        let got = pre(tool, ti);
        let ok = match (&got, ids.is_empty()) {
            (None, true) => true,
            (Some(r), false) => ids.iter().any(|id| r.contains(&format!("({id}"))),
            _ => false,
        };
        out.push(outcome(ok, entry, &what, got.as_deref().unwrap_or("let through")));
    }

    let rules = Rules::get();
    for (id, secret) in fake::all() {
        let bt = rules.find(&secret).first().map(|f| f.bt.clone()).unwrap_or_else(|| "BT-?".into());
        let redacted = |r: Option<String>, field: &str| -> bool {
            r.and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| v.pointer(&format!("/hookSpecificOutput/updatedToolOutput{field}")).and_then(Value::as_str).map(str::to_owned))
                .is_some_and(|s| s.contains("[REDACTED:") && !s.contains(&secret))
        };
        let denies = |r: Option<String>| r.is_some_and(|s| s.contains(&format!(" {id})")) && s.contains("\"deny\""));
        let checks = [
            ("block Read output", redacted(post("Read", json!({"type": "text", "file": {"filePath": "notes.txt", "content": secret}})), "/file/content")),
            ("block cat output", redacted(post("Bash", json!({"stdout": secret, "stderr": "", "interrupted": false})), "/stdout")),
            ("block Write into a file", denies(pre("Write", json!({"file_path": "notes.txt", "content": secret})))),
            ("block prompt", prompt(&format!("use this: {secret}")).is_some_and(|s| s.contains(&format!(" {id})")) && s.contains("\"block\""))),
            ("block commit", denies(pre("Bash", json!({"command": format!("git commit -m \"add {secret}\"")})))),
        ];
        for (what, ok) in checks {
            out.push(outcome(ok, &bt, &format!("{what}, fake {id}"), "not caught"));
        }
    }
    for (bt, text) in BT_ALLOW {
        let acted = [
            prompt(text),
            pre("Write", json!({"file_path": "notes.txt", "content": text})),
            post("Bash", json!({"stdout": text, "stderr": "", "interrupted": false})),
        ];
        let ok = acted.iter().all(Option::is_none);
        out.push(outcome(ok, bt, &format!("allow {:?}", text.lines().next().unwrap_or("")), "a hook acted on it"));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_selftest_case_passes() {
        let failed: Vec<String> = super::run().into_iter().filter(|o| !o.ok).map(|o| o.line).collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
