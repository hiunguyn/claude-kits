//! `kit setup`: writes the security settings (design 6.4). It merges into the existing files,
//! never removes a key it did not write, and without `--yes` only shows what it would change.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Deny rules for the project's .claude/settings.json. A deny rule has no exceptions and wins over allow,
/// so the allowed files (.env.example) rule out `.env.*`: only the usual names are denied here, the hook catches the rest.
pub const PROJECT_DENY: &[(&str, &str)] = &[
    ("BF-1", "Read(**/.env)"), ("BF-1", "Read(**/.env.local)"), ("BF-1", "Read(**/.env.development)"),
    ("BF-1", "Read(**/.env.production)"), ("BF-1", "Read(**/.env.staging)"), ("BF-1", "Read(**/.env.test)"),
    ("BF-2", "Read(**/*.pem)"), ("BF-2", "Read(**/*.key)"), ("BF-2", "Read(**/*.p12)"), ("BF-2", "Read(**/*.pfx)"),
    ("BF-2", "Read(**/*.ppk)"), ("BF-2", "Read(**/id_rsa)"), ("BF-2", "Read(**/id_ed25519)"),
    ("BF-3", "Read(**/secrets/**)"), ("BF-3", "Read(**/credentials/**)"), ("BF-3", "Read(**/secrets.*)"),
    ("BF-3", "Read(**/credentials.*)"),
];

/// Deny rules for the user's ~/.claude/settings.json. ~/.ssh is denied by key name, so known_hosts and *.pub stay readable.
pub const USER_DENY: &[(&str, &str)] = &[
    ("BF-2", "Read(~/**/*.pem)"), ("BF-2", "Read(~/**/*.key)"), ("BF-2", "Read(~/**/*.p12)"), ("BF-2", "Read(~/**/*.pfx)"),
    ("BF-2", "Read(~/**/*.ppk)"), ("BF-2", "Read(~/**/id_rsa)"), ("BF-2", "Read(~/**/id_ed25519)"),
    ("BF-4", "Read(~/.ssh/config)"), ("BF-4", "Read(~/.ssh/id_ecdsa)"), ("BF-4", "Read(~/.ssh/id_dsa)"),
    ("BF-4", "Read(~/.aws/**)"), ("BF-4", "Read(~/.azure/**)"), ("BF-4", "Read(~/.config/gcloud/**)"),
    ("BF-4", "Read(~/.gnupg/**)"), ("BF-4", "Read(~/.okta/**)"), ("BF-4", "Read(~/.vault-token)"),
    ("BF-4", "Read(~/.terraform.d/credentials.tfrc.json)"), ("BF-4", "Read(~/.terraformrc)"), ("BF-4", "Read(~/.netrc)"),
    ("BF-4", "Read(~/.git-credentials)"), ("BF-4", "Read(~/.claude/.credentials.json)"),
    ("BF-5", "Read(~/.npmrc)"), ("BF-5", "Read(~/.pypirc)"), ("BF-5", "Read(~/.docker/config.json)"),
    ("BF-5", "Read(~/.kube/config)"), ("BF-5", "Read(~/.config/gh/**)"),
    ("BF-5", "Bash(gh auth token:*)"), ("BF-5", "Bash(gh auth status --show-token:*)"), ("BF-5", "Bash(gh auth status -t:*)"),
    ("BF-5", "Bash(kubectl config view --raw:*)"),
];

/// Chat history is kept at most 30 days.
const MAX_CLEANUP_DAYS: u64 = 30;
const MARKETPLACE: &str = "claude-kits";

/// The changes for one settings file. `new` is the whole file after the changes.
pub struct Plan {
    pub file: PathBuf,
    pub changes: Vec<String>,
    pub new: Value,
}

fn read(file: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(file) {
        Ok(t) if t.trim().is_empty() => Ok(json!({})),
        Ok(t) => match serde_json::from_str::<Value>(&t) {
            Ok(v @ Value::Object(_)) => Ok(v),
            _ => Err(format!("{} is not a JSON object; fix it by hand, kit does not overwrite it", file.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("cannot read {}: {e}", file.display())),
    }
}

fn object<'a>(m: &'a mut Map<String, Value>, key: &str) -> Result<&'a mut Map<String, Value>, String> {
    m.entry(key).or_insert_with(|| json!({})).as_object_mut().ok_or(format!("`{key}` is not an object"))
}

fn add_deny(m: &mut Map<String, Value>, rules: &[(&str, &str)], changes: &mut Vec<String>) -> Result<(), String> {
    let perms = object(m, "permissions")?;
    let deny = perms.entry("deny").or_insert_with(|| json!([])).as_array_mut().ok_or("`permissions.deny` is not a list")?;
    for (id, rule) in rules {
        if !deny.iter().any(|d| d.as_str() == Some(rule)) {
            deny.push(json!(rule));
            changes.push(format!("+ permissions.deny {rule}  ({id})"));
        }
    }
    let perms = object(m, "permissions")?;
    if perms.get("disableBypassPermissionsMode").and_then(Value::as_str) != Some("disable") {
        perms.insert("disableBypassPermissionsMode".into(), json!("disable"));
        changes.push("~ permissions.disableBypassPermissionsMode = \"disable\"  (Claude cannot skip permission checks)".into());
    }
    Ok(())
}

/// The project's .claude/settings.json. `marketplace` is the GitHub `owner/repo` of the kit, when given.
pub fn plan_project(root: &Path, marketplace: Option<&str>) -> Result<Plan, String> {
    let file = root.join(".claude").join("settings.json");
    let mut v = read(&file)?;
    let m = v.as_object_mut().unwrap();
    let mut changes = Vec::new();
    add_deny(m, PROJECT_DENY, &mut changes)?;
    if let Some(repo) = marketplace {
        let known = object(m, "extraKnownMarketplaces")?;
        let want = json!({"source": {"source": "github", "repo": repo}});
        if known.get(MARKETPLACE) != Some(&want) {
            known.insert(MARKETPLACE.into(), want);
            changes.push(format!("~ extraKnownMarketplaces.{MARKETPLACE} = github {repo}"));
        }
        let enabled = object(m, "enabledPlugins")?;
        for p in ["starter", "wf"] {
            let key = format!("{p}@{MARKETPLACE}");
            if enabled.get(&key) != Some(&json!(true)) {
                enabled.insert(key.clone(), json!(true));
                changes.push(format!("~ enabledPlugins.{key} = true"));
            }
        }
    }
    Ok(Plan { file, changes, new: v })
}

/// The user's settings.json, in CLAUDE_CONFIG_DIR or ~/.claude.
pub fn plan_user(config_dir: &Path) -> Result<Plan, String> {
    let file = config_dir.join("settings.json");
    let mut v = read(&file)?;
    let m = v.as_object_mut().unwrap();
    let mut changes = Vec::new();
    add_deny(m, USER_DENY, &mut changes)?;
    match m.get("cleanupPeriodDays").and_then(Value::as_u64) {
        Some(d) if d <= MAX_CLEANUP_DAYS => {}
        old => {
            m.insert("cleanupPeriodDays".into(), json!(MAX_CLEANUP_DAYS));
            let was = old.map(|d| format!(" (was {d})")).unwrap_or_default();
            changes.push(format!("~ cleanupPeriodDays = {MAX_CLEANUP_DAYS}{was}  (chat history kept at most 30 days)"));
        }
    }
    Ok(Plan { file, changes, new: v })
}

/// Writes the plan: a copy of the old file first (`settings.json.kit.bak`), then the new file through a temporary file.
pub fn apply(plan: &Plan) -> Result<(), String> {
    if plan.changes.is_empty() {
        return Ok(());
    }
    let err = |e: std::io::Error| format!("cannot write {}: {e}", plan.file.display());
    if let Some(dir) = plan.file.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    if plan.file.exists() {
        std::fs::copy(&plan.file, plan.file.with_extension("json.kit.bak")).map_err(err)?;
    }
    let tmp = plan.file.with_extension("json.kit.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&plan.new).unwrap() + "\n").map_err(err)?;
    std::fs::rename(&tmp, &plan.file).map_err(err)
}

/// The folder that holds `.git`, from `start` upward; `start` itself when there is none.
pub fn project_root(start: &Path) -> PathBuf {
    start.ancestors().find(|d| d.join(".git").exists()).unwrap_or(start).to_path_buf()
}

pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| PathBuf::from(h).join(".claude")))
}

pub fn valid_repo(s: &str) -> bool {
    let ok = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
    matches!(s.split_once('/'), Some((o, r)) if ok(o) && ok(r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Ctx;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kit-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn every_denied_path_is_blocked_by_the_hook_too() {
        // The settings must never deny a file the hook lets through: a path each rule denies must be blocked by the hook.
        // The entry may differ where two overlap (~/.terraform.d/credentials.tfrc.json is BF-4 and also BF-3 by name).
        let c = Ctx::new("/home/dev/proj", Some("/home/dev"));
        for (_, rule) in PROJECT_DENY.iter().chain(USER_DENY) {
            let Some(p) = rule.strip_prefix("Read(").and_then(|r| r.strip_suffix(')')) else { continue };
            let sample = p.replace("**/", "a/").replace("/**", "/x").replace('*', "x");
            assert!(c.blocked(&c.normalize(&sample), false).is_some(), "{rule} -> {sample} not blocked by the hook");
        }
        for allowed in ["a/.env.example", "~/.ssh/known_hosts", "~/.ssh/id_rsa.pub"] {
            let sample = allowed.trim_start_matches("a/");
            assert!(PROJECT_DENY.iter().chain(USER_DENY).all(|(_, r)| !r.ends_with(&format!("/{sample})"))), "{allowed} denied");
        }
    }

    #[test]
    fn merge_keeps_other_keys_and_order_and_is_idempotent() {
        let d = tmp("merge");
        let f = d.join(".claude/settings.json");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, r#"{"model": "x", "permissions": {"allow": ["Bash(ls:*)"], "deny": ["Read(**/.env)"]}, "z": 1}"#).unwrap();
        let p = plan_project(&d, Some("acme/claude-kits")).unwrap();
        assert!(!p.changes.iter().any(|c| c.contains("Read(**/.env)  ")), "duplicate deny");
        apply(&p).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(&keys[..3], ["model", "permissions", "z"]);
        assert_eq!(v["permissions"]["allow"], json!(["Bash(ls:*)"]));
        assert_eq!(v["permissions"]["disableBypassPermissionsMode"], "disable");
        assert_eq!(v["enabledPlugins"]["wf@claude-kits"], true);
        assert!(d.join(".claude/settings.json.kit.bak").exists());
        assert!(plan_project(&d, Some("acme/claude-kits")).unwrap().changes.is_empty(), "second run changes something");
    }

    #[test]
    fn cleanup_is_lowered_to_30_never_raised() {
        let d = tmp("cleanup");
        std::fs::write(d.join("settings.json"), r#"{"cleanupPeriodDays": 90}"#).unwrap();
        let p = plan_user(&d).unwrap();
        assert_eq!(p.new["cleanupPeriodDays"], 30);
        assert!(p.changes.iter().any(|c| c.contains("(was 90)")));
        std::fs::write(d.join("settings.json"), r#"{"cleanupPeriodDays": 7}"#).unwrap();
        assert_eq!(plan_user(&d).unwrap().new["cleanupPeriodDays"], 7);
    }

    #[test]
    fn broken_settings_are_never_overwritten() {
        let d = tmp("broken");
        std::fs::write(d.join("settings.json"), "{ not json").unwrap();
        assert!(plan_user(&d).is_err());
        std::fs::write(d.join("settings.json"), r#"{"permissions": []}"#).unwrap();
        assert!(plan_user(&d).is_err());
    }

    #[test]
    fn repo_names() {
        assert!(valid_repo("acme/claude-kits"));
        assert!(!valid_repo("acme"));
        assert!(!valid_repo("acme/kits; rm -rf ~"));
    }
}
