//! The wf plugin's workflow hooks: guard W1 to W7 (design 5.4) and the /wf:implement-opus rule (design 5.5).
//! Each returns the JSON to print, or None to let the event through.

use crate::approvals::{self, State};
use crate::files::Ctx;
use crate::project::{Feature, NoFeature};
use crate::shell;
use crate::workflow::{path_of, strip_comments};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn deny(reason: String) -> Option<String> {
    Some(json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}}).to_string())
}

fn block(reason: String) -> Option<String> {
    Some(json!({"decision": "block", "reason": reason}).to_string())
}

fn cwd_of(input: &Value) -> PathBuf {
    input["cwd"].as_str().map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

fn ctx(cwd: &Path) -> Ctx {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    Ctx::new(&cwd.to_string_lossy(), home.as_deref())
}

/// The repository root as normalized prefixes: git's real path, and the same folder as the session's working folder
/// names it (through a symlink, or a Windows short name such as RUNNER~1), which is how Claude writes paths.
fn root_prefixes(c: &Ctx, root: &Path, cwd: &Path) -> Vec<String> {
    let mut out = vec![format!("{}/", c.normalize(&root.to_string_lossy()))];
    if let (Ok(real_cwd), Ok(real_root)) = (std::fs::canonicalize(cwd), std::fs::canonicalize(root)) {
        if let Some(logical) = real_cwd.strip_prefix(&real_root).ok().and_then(|inside| cwd.ancestors().nth(inside.components().count())) {
            out.push(format!("{}/", c.normalize(&logical.to_string_lossy())));
        }
    }
    out
}

/// W9: the feature whose folder `docs/features/<KEY>/` holds the path, when that feature has an approval record.
fn recorded_feature(cwd: &Path, raw: &str) -> Option<String> {
    cwd.join(raw).ancestors()
        .find(|a| a.parent().is_some_and(|p| p.ends_with("docs/features")) && a.join("approvals.yml").is_file())
        .and_then(|a| a.file_name()).map(|n| n.to_string_lossy().into_owned())
}

/// W1: the records only kit writes.
fn is_record(normalized: &str) -> bool {
    let parts: Vec<&str> = normalized.rsplit('/').take(4).collect();
    matches!(parts.as_slice(), [file, _, "features", "docs"] if matches!(*file, "approvals.yml" | "model-log.yml"))
}

/// PreToolUse on Edit, Write, MultiEdit, NotebookEdit and Bash.
pub fn pre_tool(input: &Value) -> Option<String> {
    let ti = &input["tool_input"];
    let targets: Vec<String> = match input["tool_name"].as_str().unwrap_or("") {
        "Edit" | "Write" | "MultiEdit" => ti["file_path"].as_str().map(str::to_owned).into_iter().collect(),
        "NotebookEdit" => ti["notebook_path"].as_str().map(str::to_owned).into_iter().collect(),
        "Bash" => {
            let cmds = shell::with_redirects(ti["command"].as_str().unwrap_or(""));
            if cmds.iter().any(|c| shell::records_approval(c)) {
                return deny("kit: blocked by workflow rule W2: Claude never runs kit approve or kit revise. \
                    Only the developer approves, by typing /wf:approve or /wf:revise.".into());
            }
            cmds.iter().flat_map(|c| shell::write_targets(c)).map(str::to_owned).collect()
        }
        _ => return None,
    };
    if targets.is_empty() {
        return None;
    }
    let cwd = cwd_of(input);
    let c = ctx(&cwd);
    if let Some(raw) = targets.iter().find(|t| is_record(&c.normalize(t))) {
        return deny(format!("kit: blocked by workflow rule W1: {raw} is written only by kit, from the developer's /wf:approve, \
            /wf:revise or /wf:implement-opus. Never change it."));
    }
    let feature = Feature::open(&cwd);
    let own = feature.as_ref().ok().map(|f| f.key.to_lowercase());
    if let Some((raw, key)) = targets.iter()
        .find_map(|t| recorded_feature(&cwd, t).filter(|k| own.as_deref() != Some(k.to_lowercase().as_str())).map(|k| (t, k)))
    {
        return deny(format!("kit: blocked by workflow rule W9: {raw} belongs to feature {key}, which has its own approval record. \
            Its documents change only on its own branch; once merged they are the record of that change and never change. \
            Put what must last in the tests or CLAUDE.md, and start a new feature for a new change."));
    }
    let f = match feature {
        Ok(f) => f,
        Err(NoFeature::None(_)) => return None,
        Err(NoFeature::Broken(e)) => {
            if targets.iter().all(|t| c.normalize(t).ends_with("/.claude/kit.toml")) {
                return None;
            }
            return deny(format!("kit: the workflow guard cannot read the feature, so it refuses every change (fail closed): {e}. \
                Tell the developer."));
        }
    };
    let a = match approvals::read(&f.root.join(f.dir()).join("approvals.yml")) {
        Ok(a) => a,
        Err(e) => return deny(format!("kit: the workflow guard refuses every change (fail closed): {e}. Tell the developer.")),
    };
    let held = |s| matches!(a.state(s, &f.root), State::Held(_));
    let (analysis, design, test_cases) = (held("analysis"), held("design"), held("test-cases"));
    // The approved path, or while the analysis is open, the path the requirements propose.
    let path = if analysis {
        a.path().map(str::to_owned)
    } else {
        std::fs::read_to_string(f.root.join(f.doc("requirements"))).ok().and_then(|t| path_of(&strip_comments(&t)))
    };
    let short = path.as_deref() == Some("short");
    let code_open = analysis && (short || (design && test_cases));
    let roots = root_prefixes(&c, &f.root, &cwd);
    let lower = |rel: &str| rel.to_lowercase();
    let locked: Vec<(&str, String)> = a.locked_files(&f.root).into_iter().map(|(s, p)| (s, lower(&p))).collect();
    let (dir, design_doc, tc_doc) = (format!("{}/", lower(&f.dir())), lower(&f.doc("design")), lower(&f.doc("test-cases")));

    for raw in &targets {
        let target = c.normalize(raw);
        let Some(rel) = roots.iter().find_map(|r| target.strip_prefix(r.as_str())).map(str::to_owned) else { continue };
        let test = f.is_test_path(&rel);
        if let Some((stage, _)) = locked.iter().find(|(_, p)| *p == rel) {
            if test && code_open {
                return deny(format!("kit: blocked by workflow rule W4: {raw} is an approved acceptance test, locked in stage 4. \
                    Change the code until it passes; never change the test. If the test itself is wrong, stop and tell the developer: \
                    going back to stage 3 takes /wf:revise test-cases --reason <why>."));
            }
            return deny(format!("kit: blocked by workflow rule W3: {raw} was approved with the {stage} stage and is locked. \
                Claude never changes an approved output. If it must change, stop and tell the developer: \
                it takes /wf:revise {stage} --reason <why>."));
        }
        if rel == design_doc && (!analysis || short) {
            return deny(format!("kit: blocked by workflow rule W5: {raw} is written in stage 2, {}. Run /wf:status for the next step.",
                if short { "and the short path has no design" } else { "after the analysis is approved" }));
        }
        if (rel == tc_doc || test) && !short && !design {
            return deny(format!("kit: blocked by workflow rule W6: {raw} is written in stage 3, after the design is approved \
                (on the short path, with the analysis: set `- Path: short` in the requirements). Run /wf:status for the next step."));
        }
        if let Some(zone) = f.risk_zone_of(&rel).filter(|_| short && !test) {
            return deny(format!("kit: blocked by workflow rule W8: {raw} is in the risk zone {zone}, and a change in a risk zone \
                takes the full path. Stop and tell the developer: {}",
                if analysis { "switching to the full path takes /wf:revise analysis --reason <why>, then `- Path: full` in the requirements." }
                else { "set `- Path: full` in the requirements." }));
        }
        if !code_open && !rel.starts_with(&dir) && !test {
            return deny(format!("kit: blocked by workflow rule W7: {raw} is outside {} and test_paths. Code is written in stage 4, \
                after the {} approved. Run /wf:status for the next step.",
                f.dir(), if short { "analysis is" } else { "test cases are" }));
        }
    }
    None
}

#[derive(Serialize)]
struct OpusUse<'a> {
    at: String,
    by: &'a str,
    reason: &'a str,
    kit: &'a str,
}

/// The risk zones that the approved design names in its `- Risk zones touched:` line (design template, section 1).
fn zones_in_design(f: &Feature, a: &approvals::Approvals) -> Vec<String> {
    if !matches!(a.state("design", &f.root), State::Held(_)) {
        return vec![];
    }
    let Ok(text) = std::fs::read_to_string(f.root.join(f.doc("design"))) else { return vec![] };
    let text = strip_comments(&text).to_lowercase();
    let Some(line) = text.lines().find_map(|l| l.trim().strip_prefix("- risk zones touched:")) else { return vec![] };
    f.cfg.risk_zones.keys().filter(|z| line.contains(&z.to_lowercase().replace('_', " "))).cloned().collect()
}

/// UserPromptSubmit: Opus is allowed in stage 4 only for a risk-zone change or after 3 failed attempts.
pub fn prompt(input: &Value) -> Option<String> {
    let p = input["prompt"].as_str().unwrap_or("").trim_start();
    let rest = p.strip_prefix("/wf:implement-opus").or_else(|| p.strip_prefix("/implement-opus"))?;
    if rest.chars().next().is_some_and(|c| !c.is_whitespace()) {
        return None;
    }
    let refuse = |why: String| block(format!("kit: /wf:implement-opus refused by the model-choice rule: {why}"));
    let f = match Feature::load(&cwd_of(input)) {
        Ok(f) => f,
        Err(e) => return refuse(e),
    };
    let a = match approvals::read(&f.root.join(f.dir()).join("approvals.yml")) {
        Ok(a) => a,
        Err(e) => return refuse(e),
    };
    let zones = match f.touched_risk_zones() {
        Ok(z) => z,
        Err(e) => return refuse(e),
    };
    let stated = regex::Regex::new(r"(?i)\breason:\s*3 failed attempts\W*(\S.*)").unwrap()
        .captures(rest).map(|c| c[1].trim().to_owned());
    let reason = if let Some((zone, file)) = zones.first() {
        format!("risk zone {zone}: {file}")
    } else if let Some(z) = zones_in_design(&f, &a).first() {
        format!("risk zone {z}: named in the approved design")
    } else if let Some(d) = stated {
        format!("3 failed attempts: {d}")
    } else {
        return refuse("Opus is for a change in a risk zone of kit.toml or after 3 failed attempts with /wf:implement. \
            This branch touches no risk zone. Use /wf:implement; after 3 failed attempts, start a new session and type \
            /wf:implement-opus reason: 3 failed attempts <what failed>".into());
    };
    let by = match f.user() {
        Ok(u) => u,
        Err(e) => return refuse(e),
    };
    let log = f.root.join(f.dir()).join("model-log.yml");
    let header = format!("# Written only by kit when /wf:implement-opus is allowed. Never edit by hand.\nfeature: {}\n", f.key);
    let entry = OpusUse { at: approvals::now(), by: &by, reason: &reason, kit: env!("CARGO_PKG_VERSION") };
    if let Err(e) = approvals::append_item(&log, &header, &entry) {
        return refuse(format!("the use of Opus cannot be recorded: {e}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn sh(dir: &Path, args: &[&str]) {
        assert!(Command::new("git").args(args).current_dir(dir).output().unwrap().status.success(), "git {args:?}");
    }

    fn write(d: &Path, rel: &str, body: &str) {
        std::fs::create_dir_all(d.join(rel).parent().unwrap()).unwrap();
        std::fs::write(d.join(rel), body).unwrap();
    }

    fn repo(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kit-guard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        sh(&d, &["init", "-q", "-b", "main"]);
        sh(&d, &["config", "user.email", "dev@example.com"]);
        sh(&d, &["config", "user.name", "Dev"]);
        write(&d, ".claude/kit.toml", r#"
feature_id_pattern = "^[A-Z][A-Z0-9]+-[0-9]+$"
branch_pattern = "^feature/(?P<id>[A-Z][A-Z0-9]+-[0-9]+)-"
test_paths = ["src/test/acceptance/**"]
[risk_zones]
authentication = ["src/main/**/auth/**"]
database_schema = ["db/migration/**"]
"#);
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "init"]);
        sh(&d, &["checkout", "-q", "-b", "feature/ABC-7-reset"]);
        d
    }

    fn pre(d: &Path, tool: &str, ti: Value) -> String {
        pre_tool(&json!({"tool_name": tool, "tool_input": ti, "cwd": d})).unwrap_or_default()
    }

    fn edit(d: &Path, rel: &str) -> String {
        pre(d, "Write", json!({"file_path": d.join(rel), "content": "x"}))
    }

    /// Records an approval of `files` as they are now, the way kit approve does.
    fn approve(d: &Path, stage: &str, path: Option<&str>, files: &[&str]) {
        let files = files.iter().map(|r| approvals::FileHash { path: (*r).into(), sha256: approvals::sha256_file(&d.join(r)).unwrap() }).collect();
        let ev = approvals::Event { stage: stage.into(), action: "approve".into(), by: "dev@example.com".into(), at: approvals::now(),
            path: path.map(Into::into), reason: None, kit: None, files };
        approvals::append(&d.join("docs/features/ABC-7/approvals.yml"), "ABC-7", &ev).unwrap();
    }

    const REQ: &str = "docs/features/ABC-7/ABC-7_requirements.md";
    const DESIGN: &str = "docs/features/ABC-7/ABC-7_design.md";
    const TC: &str = "docs/features/ABC-7/ABC-7_test-cases.md";
    const TEST: &str = "src/test/acceptance/ResetTest.java";
    const CODE: &str = "src/main/java/Reset.java";

    #[test]
    fn full_path_stages_open_in_order() {
        let d = repo("full");
        write(&d, REQ, "- Path: full\n");
        assert_eq!(edit(&d, REQ), "", "stage 1 writes the requirements");
        assert!(edit(&d, DESIGN).contains("W5"));
        assert!(edit(&d, TC).contains("W6"));
        assert!(edit(&d, TEST).contains("W6"));
        assert!(edit(&d, CODE).contains("W7"));
        assert!(pre(&d, "Bash", json!({"command": "echo x > src/main/java/Reset.java"})).contains("W7"));
        assert_eq!(pre(&d, "Bash", json!({"command": "cat src/main/java/Reset.java > /tmp/x; ls 2>/dev/null"})), "", "reads and writes outside the repo pass");
        assert!(edit(&d, "docs/features/ABC-7/approvals.yml").contains("W1"));
        assert!(pre(&d, "Bash", json!({"command": "echo '- stage: x' >> docs/features/ABC-7/approvals.yml"})).contains("W1"));
        assert!(pre(&d, "Bash", json!({"command": "bash plugins/wf/bin/kit.sh approve analysis --yes"})).contains("W2"));

        approve(&d, "analysis", Some("full"), &[REQ]);
        assert!(edit(&d, REQ).contains("W3") && edit(&d, REQ).contains("/wf:revise analysis"));
        assert!(pre(&d, "Bash", json!({"command": format!("sed -i s/a/b/ {REQ}")})).contains("W3"));
        assert_eq!(edit(&d, DESIGN), "");
        assert!(edit(&d, TEST).contains("W6"));

        write(&d, DESIGN, "design");
        approve(&d, "design", None, &[DESIGN]);
        assert_eq!(edit(&d, TC), "");
        assert_eq!(edit(&d, TEST), "");
        assert!(edit(&d, CODE).contains("W7"));

        write(&d, TC, "tc");
        write(&d, TEST, "test");
        approve(&d, "test-cases", None, &[TC, TEST]);
        assert_eq!(edit(&d, CODE), "", "stage 4 writes code");
        assert_eq!(edit(&d, "src/test/acceptance/NewTest.java"), "");
        assert!(edit(&d, TEST).contains("W4"));
        assert!(pre(&d, "Bash", json!({"command": format!("rm {TEST}")})).contains("W4"));
        assert!(edit(&d, DESIGN).contains("W3"));
    }

    #[test]
    fn short_path_and_no_feature() {
        let d = repo("short");
        write(&d, REQ, "<!-- - Path: full -->\n- Path: short\n");
        assert_eq!(edit(&d, TC), "", "on the short path stage 1 writes the test cases");
        assert_eq!(edit(&d, TEST), "");
        assert!(edit(&d, DESIGN).contains("W5"));
        assert!(edit(&d, CODE).contains("W7"));
        write(&d, TC, "tc");
        write(&d, TEST, "test");
        assert!(edit(&d, "src/main/java/auth/Login.java").contains("W8"), "the short path stays out of risk zones");
        approve(&d, "analysis", Some("short"), &[REQ, TC, TEST]);
        assert_eq!(edit(&d, CODE), "");
        let w8 = edit(&d, "src/main/java/auth/Login.java");
        assert!(w8.contains("W8") && w8.contains("/wf:revise analysis"), "{w8}");
        assert!(edit(&d, TEST).contains("W4"));

        sh(&d, &["checkout", "-q", "main"]);
        assert_eq!(edit(&d, CODE), "", "off a feature branch only W1, W2 and W9 apply");
        assert!(edit(&d, REQ).contains("W9"), "a merged feature's documents never change");
        assert!(pre(&d, "Bash", json!({"command": "rm -rf docs/features/ABC-7"})).contains("W9"));
        assert_eq!(edit(&d, "docs/features/ABC-9/ABC-9_requirements.md"), "", "a feature with no approval yet is free");
        sh(&d, &["checkout", "-q", "-b", "feature/ABC-9-next"]);
        assert!(edit(&d, REQ).contains("W9"), "nor from another feature's branch");
        sh(&d, &["checkout", "-q", "main"]);
        assert!(edit(&d, "docs/features/ABC-7/model-log.yml").contains("W1"));
        write(&d, ".claude/kit.toml", "broken = [");
        sh(&d, &["checkout", "-q", "-b", "feature/ABC-8-x"]);
        assert!(edit(&d, CODE).contains("fail closed"));
        assert_eq!(edit(&d, ".claude/kit.toml"), "", "a broken kit.toml can still be fixed");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_working_folder_is_still_the_repository() {
        let d = repo("link");
        let link = std::env::temp_dir().join(format!("kit-guard-link-{}-alias", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&d, &link).unwrap();
        std::fs::create_dir_all(d.join("src/main")).unwrap();
        for cwd in [link.clone(), link.join("src/main")] {
            let rel = pre(&cwd, "Write", json!({"file_path": "Reset.java", "content": "x"}));
            assert!(rel.contains("W7"), "relative path from {cwd:?}: {rel}");
        }
        assert!(pre(&link, "Write", json!({"file_path": link.join(CODE), "content": "x"})).contains("W7"));
        assert!(edit(&link, CODE).contains("W7"));
    }

    #[test]
    fn implement_opus_needs_a_risk_zone_or_three_failures() {
        let d = repo("opus");
        let ask = |p: &str| prompt(&json!({"prompt": p, "cwd": d})).unwrap_or_default();
        assert_eq!(ask("/wf:implement add the code"), "");
        assert_eq!(ask("/wf:implement-opusx"), "");
        assert!(ask("/wf:implement-opus").contains("model-choice rule"));
        assert!(ask("/wf:implement-opus reason: 3 failed attempts").contains("model-choice rule"), "a description is required");
        assert_eq!(ask("/wf:implement-opus reason: 3 failed attempts: the token test times out"), "");
        let log = std::fs::read_to_string(d.join("docs/features/ABC-7/model-log.yml")).unwrap();
        assert!(log.starts_with("# Written only by kit") && log.contains("reason: '3 failed attempts: the token test times out'"), "{log}");

        write(&d, DESIGN, "## 1. Parts\n- Risk zones touched: the database schema.\n");
        approve(&d, "design", None, &[DESIGN]);
        assert_eq!(ask("/wf:implement-opus"), "");
        let log = std::fs::read_to_string(d.join("docs/features/ABC-7/model-log.yml")).unwrap();
        assert!(log.contains("risk zone database_schema: named in the approved design"), "{log}");
        write(&d, "src/main/java/auth/Login.java", "x");
        assert_eq!(ask("  /wf:implement-opus"), "");
        let log = std::fs::read_to_string(d.join("docs/features/ABC-7/model-log.yml")).unwrap();
        assert!(log.contains("risk zone authentication: src/main/java/auth/Login.java"), "{log}");
    }
}
