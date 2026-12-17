//! `kit approve`, `kit revise`, `kit status` (design 5.1 to 5.3). Run by the developer through /wf:approve,
//! /wf:revise and /wf:status; Claude cannot start the first two (disable-model-invocation, guard W2).

use crate::approvals::{self, Event, FileHash, STAGES, State};
use crate::project::Feature;
use std::path::Path;

const REQUIREMENTS_HEADINGS: [&str; 7] = ["## 1. Feature", "## 2. Scope", "## 3. Business rules", "## 4. Acceptance criteria",
    "## 5. Quality requirements and constraints", "## 6. Assumptions and dependencies", "## 7. Open questions"];
const CHECKLIST_HEADINGS: [&str; 2] = ["## 1. Agent", "## 2. Approver"];
const DESIGN_HEADINGS: [&str; 4] = ["## 1. Parts of the system affected", "## 2. Changes to interfaces and data",
    "## 3. Design decisions and why", "## 4. Requirements covered"];
const TEST_CASES_HEADINGS: [&str; 4] = ["## 1. Test basis", "## 2. Shared setup", "## 3. Coverage", "## 4. Test cases"];

/// The document without its `<!-- -->` comments: the templates keep instructions and examples there.
pub fn strip_comments(text: &str) -> String {
    let re = regex::Regex::new(r"(?s)<!--.*?-->").unwrap();
    re.replace_all(text, "").into_owned()
}

fn missing_headings(text: &str, wanted: &[&str], doc: &str) -> Vec<String> {
    wanted.iter().filter(|h| !text.lines().any(|l| l.trim_end() == **h)).map(|h| format!("{doc}: heading `{h}` is missing")).collect()
}

/// `full` or `short` from the `- Path:` line of the requirements.
pub fn path_of(requirements: &str) -> Option<String> {
    let v = requirements.lines().find_map(|l| l.trim().strip_prefix("- Path:"))?.trim().to_lowercase();
    matches!(v.as_str(), "full" | "short").then_some(v)
}

/// Rows of the tables whose first cell starts with `prefix`, as trimmed cells.
fn rows<'a>(text: &'a str, prefix: &str) -> Vec<Vec<&'a str>> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix('|'))
        .map(|l| l.trim_end_matches('|').split('|').map(str::trim).collect::<Vec<_>>())
        .filter(|c| c.first().is_some_and(|id| id.starts_with(prefix)))
        .collect()
}

pub fn check_requirements(text: &str, doc: &str) -> Vec<String> {
    let mut out = missing_headings(text, &REQUIREMENTS_HEADINGS, doc);
    if path_of(text).is_none() {
        out.push(format!("{doc}: `- Path:` must be `full` or `short`"));
    }
    for r in rows(text, "OQ-") {
        if r.get(3).is_none_or(|a| a.is_empty()) {
            out.push(format!("{doc}: open question {} has no answer", r[0]));
        }
    }
    out
}

pub fn check_checklist(text: &str, doc: &str) -> Vec<String> {
    let mut out = missing_headings(text, &CHECKLIST_HEADINGS, doc);
    for id in ["A1", "A2", "A3", "A4", "A5"] {
        match rows(text, id).iter().find(|r| r[0] == id) {
            Some(r) if r.get(2).is_some_and(|a| !a.is_empty()) => {}
            _ => out.push(format!("{doc}: {id} has no answer from the agent")),
        }
    }
    for id in ["H1", "H2", "H3", "H4"] {
        match rows(text, id).iter().find(|r| r[0] == id) {
            Some(r) if r.get(2).is_some_and(|a| a.eq_ignore_ascii_case("yes")) => {}
            _ => out.push(format!("{doc}: {id} must be answered `yes` by the approver")),
        }
    }
    for r in rows(text, "F-") {
        if r.get(4).is_none_or(|d| d.is_empty()) {
            out.push(format!("{doc}: finding {} has no decision", r[0]));
        }
    }
    out
}

pub fn check_test_cases(text: &str, doc: &str) -> Vec<String> {
    let mut out = missing_headings(text, &TEST_CASES_HEADINGS, doc);
    if !text.lines().any(|l| l.starts_with("### TC-")) {
        out.push(format!("{doc}: no test case (`### TC-n (AC-n)`)"));
    }
    for (n, l) in text.lines().enumerate() {
        if let Some(v) = l.trim().strip_prefix("- Test code:") {
            if v.trim().is_empty() {
                out.push(format!("{doc}:{}: `Test code:` is empty: name the test, or write Manual", n + 1));
            }
        }
    }
    out
}

fn read_doc(f: &Feature, rel: &str, problems: &mut Vec<String>) -> Option<String> {
    match std::fs::read_to_string(f.root.join(rel)) {
        Ok(t) => Some(strip_comments(&t)),
        Err(_) => { problems.push(format!("{rel} is missing")); None }
    }
}

fn next_stage(stage: &str, path: &str) -> &'static str {
    match (stage, path) {
        ("analysis", "full") => "/wf:design",
        ("design", _) => "/wf:test-cases",
        _ => "/wf:implement",
    }
}

fn hash(f: &Feature, rel: &str) -> Result<FileHash, String> {
    approvals::sha256_file(&f.root.join(rel)).map(|sha256| FileHash { path: rel.into(), sha256 }).ok_or(format!("cannot read {rel}"))
}

/// `kit approve <stage> [--yes]`. Ok: what was (or would be) recorded. Err: every reason it is refused.
pub fn approve(cwd: &Path, stage: &str, yes: bool) -> Result<String, Vec<String>> {
    let f = Feature::load(cwd).map_err(|e| vec![e])?;
    let file = f.root.join(f.dir()).join("approvals.yml");
    let a = approvals::read(&file).map_err(|e| vec![e])?;
    let mut problems = Vec::new();
    let mut files: Vec<String> = Vec::new();
    let path;
    match stage {
        "analysis" => {
            let (req, list) = (f.doc("requirements"), f.doc("requirements-checklist"));
            let req_text = read_doc(&f, &req, &mut problems);
            if let Some(t) = &req_text { problems.extend(check_requirements(t, &req)); }
            if let Some(t) = read_doc(&f, &list, &mut problems) { problems.extend(check_checklist(&t, &list)); }
            path = req_text.as_deref().and_then(path_of).unwrap_or_default();
            files.extend([req, list]);
            if path == "short" {
                // On the short path the test cases and their code are approved with the analysis.
                match f.touched_risk_zones() {
                    Ok(z) if !z.is_empty() => problems.push(format!(
                        "the branch already changes {}: a change in a risk zone takes the full path. Set `- Path: full` in the requirements",
                        z.iter().map(|(zone, file)| format!("{file} (risk zone {zone})")).collect::<Vec<_>>().join(", "))),
                    Err(e) => problems.push(e),
                    _ => {}
                }
                let tc = f.doc("test-cases");
                if let Some(t) = read_doc(&f, &tc, &mut problems) { problems.extend(check_test_cases(&t, &tc)); }
                files.push(tc);
            }
        }
        "design" | "test-cases" => {
            path = a.path().unwrap_or_default().to_owned();
            if !matches!(a.state("analysis", &f.root), State::Held(_)) {
                problems.push("the analysis is not approved, or no longer holds: approve it first (/wf:status shows why)".into());
            } else if path == "short" {
                problems.push(format!("on the short path there is no {stage} checkpoint: the test cases were approved with the analysis"));
            }
            if stage == "test-cases" && !matches!(a.state("design", &f.root), State::Held(_)) {
                problems.push("the design is not approved, or no longer holds: approve it first".into());
            }
            let (doc, check): (String, fn(&str, &str) -> Vec<String>) = if stage == "design" {
                (f.doc("design"), |t, d| missing_headings(t, &DESIGN_HEADINGS, d))
            } else {
                (f.doc("test-cases"), check_test_cases)
            };
            if let Some(t) = read_doc(&f, &doc, &mut problems) { problems.extend(check(&t, &doc)); }
            files.push(doc);
        }
        _ => return Err(vec![format!("unknown stage {stage:?}")]),
    }
    let with_tests = stage == "test-cases" || (stage == "analysis" && path == "short");
    let mut tests = Vec::new();
    if with_tests {
        match f.changed_tests() {
            Ok(t) if t.is_empty() => problems.push(format!(
                "no acceptance test file was added or changed under test_paths {:?}: write the acceptance tests first", f.cfg.test_paths)),
            Ok(t) => tests = t,
            Err(e) => problems.push(e),
        }
    }
    let by = f.user().map_err(|e| { problems.push(e.clone()); e });
    if !problems.is_empty() {
        return Err(problems);
    }
    files.extend(tests.iter().cloned());
    let hashes: Vec<FileHash> = files.iter().map(|r| hash(&f, r)).collect::<Result<_, _>>().map_err(|e| vec![e])?;
    if let State::Held(i) = a.state(stage, &f.root) {
        if a.events[i].files == hashes {
            return Ok(format!("{stage} of {} is already approved for these exact files ({}). Nothing recorded.", f.key, a.events[i].at));
        }
    }
    let mut out = format!("Feature {} (branch {}), stage {stage}, path {path}.\n", f.key, f.branch);
    out += &format!("{} the approval of {} for:\n", if yes { "Recorded" } else { "Would record" }, by.as_ref().unwrap());
    for h in &hashes {
        let lock = if tests.contains(&h.path) { "  (locked in stage 4)" } else { "" };
        out += &format!("  {}  sha256 {}{lock}\n", h.path, &h.sha256[..12]);
    }
    if !yes {
        out += &format!("Nothing written. Type /wf:approve {stage} --yes to record it.");
        return Ok(out);
    }
    let ev = Event { stage: stage.into(), action: "approve".into(), by: by.unwrap(), at: approvals::now(),
        path: (stage == "analysis").then(|| path.clone()), reason: None, kit: Some(env!("CARGO_PKG_VERSION").into()), files: hashes };
    approvals::append(&file, &f.key, &ev).map_err(|e| vec![e])?;
    out += &format!("Written to {}/approvals.yml. Commit it with the documents. Next: /clear, then {}.", f.dir(), next_stage(stage, &path));
    Ok(out)
}

/// `kit revise <stage> --reason <text>`: opens an approved stage again, and with it every later stage.
pub fn revise(cwd: &Path, stage: &str, reason: &str) -> Result<String, Vec<String>> {
    let f = Feature::load(cwd).map_err(|e| vec![e])?;
    let file = f.root.join(f.dir()).join("approvals.yml");
    let a = approvals::read(&file).map_err(|e| vec![e])?;
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(vec!["give the reason: /wf:revise <stage> --reason <why the approved output changes>".into()]);
    }
    match a.state(stage, &f.root) {
        State::Open => return Err(vec![format!("{stage} was never approved: there is nothing to revise")]),
        State::Revised(i) => return Err(vec![format!("{stage} is already open for revision since {} ({})",
            a.events[i].at, a.events[i].reason.as_deref().unwrap_or(""))]),
        _ => {}
    }
    let by = f.user().map_err(|e| vec![e])?;
    let pos = STAGES.iter().position(|s| *s == stage).unwrap();
    let reopened: Vec<&str> = STAGES[pos + 1..].iter().copied()
        .filter(|s| matches!(a.state(s, &f.root), State::Held(_) | State::Changed { .. }))
        .collect();
    let ev = Event { stage: stage.into(), action: "revise".into(), by: by.clone(), at: approvals::now(), path: None,
        reason: Some(reason.into()), kit: Some(env!("CARGO_PKG_VERSION").into()), files: vec![] };
    approvals::append(&file, &f.key, &ev).map_err(|e| vec![e])?;
    let mut out = format!("Recorded: revision of {stage} of {} by {by}: {reason}\nClaude may now change the {stage} output. Approve it again with /wf:approve {stage}.", f.key);
    if !reopened.is_empty() {
        out += &format!("\nReopened, to check against the change and approve again: {}.", reopened.join(", "));
    }
    Ok(out)
}

/// `kit status`: always succeeds, and says what to do when the feature cannot be read.
pub fn status(cwd: &Path) -> String {
    let f = match Feature::load(cwd) {
        Ok(f) => f,
        Err(e) => return format!("No feature: {e}"),
    };
    let a = match approvals::read(&f.root.join(f.dir()).join("approvals.yml")) {
        Ok(a) => a,
        Err(e) => return format!("Feature {}: {e}", f.key),
    };
    let req = std::fs::read_to_string(f.root.join(f.doc("requirements"))).map(|t| strip_comments(&t)).ok();
    let path = a.path().map(str::to_owned).or_else(|| req.as_deref().and_then(path_of));
    let mut out = format!("Feature {}, branch {}, path {}\n", f.key, f.branch, path.as_deref().unwrap_or("not chosen yet"));
    let needed: Vec<&str> = if path.as_deref() == Some("short") { vec!["analysis"] } else { STAGES.to_vec() };
    let mut next: Option<String> = None;
    for s in STAGES {
        let st = a.state(s, &f.root);
        let line = match (&st, needed.contains(&s)) {
            (_, false) => "not needed on the short path".to_owned(),
            (State::Open, _) => "not approved".to_owned(),
            (State::Held(i), _) => format!("approved by {} at {}", a.events[*i].by, a.events[*i].at),
            (State::Revised(i), _) => format!("open for revision since {}: {}", a.events[*i].at, a.events[*i].reason.as_deref().unwrap_or("")),
            (State::Reopened { by_revision, .. }, _) => format!("reopened by the revision of {} at {}", a.events[*by_revision].stage, a.events[*by_revision].at),
            (State::Changed { files, .. }, _) => format!("approved, but changed since: {}", files.join(", ")),
        };
        out += &format!("  {s:<11} {line}\n");
        if next.is_none() && needed.contains(&s) {
            next = match st {
                State::Held(_) => None,
                State::Changed { .. } => Some(format!("undo the change to the approved files, or /wf:revise {s} --reason <why>, then approve again")),
                _ => Some(format!("/wf:{s}, have it reviewed, then /wf:approve {s}")),
            };
        }
    }
    let locked = a.locked_files(&f.root);
    if !locked.is_empty() {
        out += &format!("Locked files (approved; Claude cannot change them): {}\n", locked.len());
    }
    out += &format!("Next: {}", next.unwrap_or_else(|| "/clear, then /wf:implement".into()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").args(args).current_dir(dir).output().unwrap().status.success();
        assert!(ok, "git {args:?}");
    }

    fn repo(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kit-wf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(".claude")).unwrap();
        sh(&d, &["init", "-q", "-b", "main"]);
        sh(&d, &["config", "user.email", "dev@example.com"]);
        sh(&d, &["config", "user.name", "Dev"]);
        std::fs::write(d.join(".claude/kit.toml"), r#"
feature_id_pattern = "^[A-Z][A-Z0-9]+-[0-9]+$"
branch_pattern = "^feature/(?P<id>[A-Z][A-Z0-9]+-[0-9]+)-"
test_paths = ["src/test/acceptance/**"]
[risk_zones]
authentication = ["src/main/**/auth/**"]
"#).unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "init"]);
        sh(&d, &["checkout", "-q", "-b", "feature/ABC-12-reset"]);
        std::fs::create_dir_all(d.join("docs/features/ABC-12")).unwrap();
        d
    }

    fn write(d: &Path, rel: &str, body: &str) {
        std::fs::create_dir_all(d.join(rel).parent().unwrap()).unwrap();
        std::fs::write(d.join(rel), body).unwrap();
    }

    const REQ: &str = "# ABC-12: requirements\n<!-- - Path: short -->\n## 1. Feature\n- Path: full\n## 2. Scope\n## 3. Business rules\n## 4. Acceptance criteria\n## 5. Quality requirements and constraints\n## 6. Assumptions and dependencies\n## 7. Open questions\n| ID | Question | Who answers | Answer |\n|---|---|---|---|\n| OQ-1 | Link lifetime? | client | 1 h |\n";
    const LIST: &str = "## 1. Agent\n| A1 | q | yes | |\n| A2 | q | no | vague word |\n| A3 | q | yes | |\n| A4 | q | yes | |\n| A5 | q | n.a. | feature |\n| F-1 | A2 | \"fast\" | vague | fixed |\n## 2. Approver\n| H1 | q | yes | |\n| H2 | q | yes | |\n| H3 | q | yes | |\n| H4 | q | yes | |\n";
    const DESIGN: &str = "## 1. Parts of the system affected\n## 2. Changes to interfaces and data\n## 3. Design decisions and why\n## 4. Requirements covered\n";
    const TC: &str = "## 1. Test basis\n## 2. Shared setup\n## 3. Coverage\n## 4. Test cases\n### TC-1 (AC-1)\n- Test code: automated, test \"TC-1 old link refused\"\n";

    #[test]
    fn the_short_path_is_refused_once_the_branch_touches_a_risk_zone() {
        let d = repo("short");
        let doc = |k: &str| format!("docs/features/ABC-12/ABC-12_{k}.md");
        write(&d, &doc("requirements"), &REQ.replace("- Path: full\n", "- Path: short\n"));
        write(&d, &doc("requirements-checklist"), LIST);
        write(&d, &doc("test-cases"), TC);
        write(&d, "src/test/acceptance/ResetTest.java", "class ResetTest {}");
        write(&d, "src/main/java/auth/Login.java", "class Login {}");
        let err = approve(&d, "analysis", false).unwrap_err();
        assert!(err.iter().any(|e| e.contains("src/main/java/auth/Login.java (risk zone authentication)")), "{err:?}");
        std::fs::remove_file(d.join("src/main/java/auth/Login.java")).unwrap();
        assert!(approve(&d, "analysis", true).unwrap().contains("path short"));
    }

    #[test]
    fn approve_revise_status_on_a_real_repository() {
        let d = repo("main");
        let doc = |k: &str| format!("docs/features/ABC-12/ABC-12_{k}.md");
        assert!(status(&d).contains("Next: /wf:analysis"));

        // Refused while the approver has not answered.
        write(&d, &doc("requirements"), REQ);
        write(&d, &doc("requirements-checklist"), &LIST.replace("| H3 | q | yes |", "| H3 | q | |"));
        let err = approve(&d, "analysis", true).unwrap_err();
        assert!(err.iter().any(|e| e.contains("H3")), "{err:?}");

        write(&d, &doc("requirements-checklist"), LIST);
        let dry = approve(&d, "analysis", false).unwrap();
        assert!(dry.contains("Would record") && !d.join("docs/features/ABC-12/approvals.yml").exists());
        assert!(approve(&d, "analysis", true).unwrap().contains("Next: /clear, then /wf:design"));
        assert!(approve(&d, "analysis", true).unwrap().contains("already approved"));

        // Order: no test-cases before the design.
        assert!(approve(&d, "test-cases", false).unwrap_err().iter().any(|e| e.contains("design is not approved")));
        write(&d, &doc("design"), DESIGN);
        approve(&d, "design", true).unwrap();

        // Test cases need acceptance test code under test_paths, which gets locked.
        write(&d, &doc("test-cases"), TC);
        assert!(approve(&d, "test-cases", true).unwrap_err().iter().any(|e| e.contains("no acceptance test")));
        write(&d, "src/test/acceptance/ResetTest.java", "class ResetTest {}");
        let out = approve(&d, "test-cases", true).unwrap();
        assert!(out.contains("ResetTest.java") && out.contains("locked in stage 4"), "{out}");
        assert!(status(&d).contains("Next: /clear, then /wf:implement"));

        // A change to an approved file is seen; a revision reopens the later stages.
        write(&d, "src/test/acceptance/ResetTest.java", "class ResetTest { /* weaker */ }");
        assert!(status(&d).contains("changed since: src/test/acceptance/ResetTest.java"));
        let out = revise(&d, "design", "client asked for SMS too").unwrap();
        assert!(out.contains("Reopened") && out.contains("test-cases"), "{out}");
        assert!(revise(&d, "design", "again").unwrap_err()[0].contains("already open"));
        let s = status(&d);
        assert!(s.contains("open for revision") && s.contains("reopened by the revision of design"), "{s}");
        assert!(revise(&d, "analysis", "  ").unwrap_err()[0].contains("give the reason"));
    }

    #[test]
    fn comments_of_the_template_are_not_read() {
        assert_eq!(path_of(&strip_comments("<!--\n- Path: full\n-->\n- Path: full | short\n")), None);
        assert_eq!(path_of("- Path: Short\n").as_deref(), Some("short"));
    }

    #[test]
    fn status_outside_a_feature_says_what_to_do() {
        let s = status(Path::new("/"));
        assert!(s.starts_with("No feature:"), "{s}");
    }
}
