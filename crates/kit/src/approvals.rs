//! docs/features/<KEY>/approvals.yml (design 5.2): an append-only list of approve and revise events.
//! An approval holds while it is its stage's last event, no earlier stage was revised after it,
//! and every file it lists still has the recorded sha256.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const STAGES: [&str; 3] = ["analysis", "design", "test-cases"];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FileHash {
    pub path: String,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Event {
    pub stage: String,
    pub action: String,
    pub by: String,
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileHash>,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Approvals {
    pub feature: String,
    #[serde(default)]
    pub events: Vec<Event>,
}

#[derive(Debug, PartialEq)]
pub enum State {
    /// No approval yet.
    Open,
    /// Approved and still holding.
    Held(usize),
    /// The last event is a revision of this stage.
    Revised(usize),
    /// Approved, but an earlier stage was revised after it.
    Reopened { approval: usize, by_revision: usize },
    /// Approved, but these files changed or disappeared since.
    Changed { approval: usize, files: Vec<String> },
}

pub fn sha256_file(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

pub fn read(file: &Path) -> Result<Approvals, String> {
    match std::fs::read_to_string(file) {
        Ok(t) => yaml_serde::from_str(&t).map_err(|e| format!("{} cannot be read: {e}. It is written only by kit; restore it from git", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Approvals::default()),
        Err(e) => Err(format!("cannot read {}: {e}", file.display())),
    }
}

/// Appends one event at the end of the file, leaving every byte before it as it was; creates the file when missing.
/// Reads the file back to check that the event landed.
pub fn append(file: &Path, feature: &str, ev: &Event) -> Result<(), String> {
    let before = read(file)?.events.len();
    append_item(file, &format!("# Written only by kit approve and kit revise. Never edit by hand.\nfeature: {feature}\n"), ev)?;
    let after = read(file)?;
    if after.events.len() != before + 1 || after.events.last() != Some(ev) {
        return Err(format!("{} did not read back as expected after writing: check it in git", file.display()));
    }
    Ok(())
}

/// Appends `item` to the `events:` list of an append-only YAML file; creates it with `header` when missing.
pub fn append_item(file: &Path, header: &str, item: &impl Serialize) -> Result<(), String> {
    use std::io::Write;
    let item = yaml_serde::to_string(item).map_err(|e| e.to_string())?;
    let mut text = String::new();
    if !file.exists() {
        text.push_str(header);
        text.push_str("events:\n");
    }
    for (i, line) in item.lines().enumerate() {
        text.push_str(if i == 0 { "  - " } else { "    " });
        text.push_str(line);
        text.push('\n');
    }
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    f.write_all(text.as_bytes()).map_err(|e| format!("cannot write {}: {e}", file.display()))
}

impl Approvals {
    fn last_of(&self, stage: &str) -> Option<usize> {
        self.events.iter().rposition(|e| e.stage == stage)
    }

    /// The path recorded by the analysis approval that holds the latest, if any.
    pub fn path(&self) -> Option<&str> {
        self.events.iter().rev().find(|e| e.stage == "analysis" && e.action == "approve").and_then(|e| e.path.as_deref())
    }

    pub fn state(&self, stage: &str, root: &Path) -> State {
        let Some(i) = self.last_of(stage) else { return State::Open };
        if self.events[i].action != "approve" {
            return State::Revised(i);
        }
        let pos = STAGES.iter().position(|s| *s == stage).unwrap_or(0);
        if let Some(r) = self.events[i + 1..].iter().position(|e| e.action == "revise" && STAGES[..pos].contains(&e.stage.as_str())) {
            return State::Reopened { approval: i, by_revision: i + 1 + r };
        }
        let changed: Vec<String> = self.events[i].files.iter()
            .filter(|f| sha256_file(&root.join(&f.path)).as_deref() != Some(f.sha256.as_str()))
            .map(|f| f.path.clone())
            .collect();
        if changed.is_empty() { State::Held(i) } else { State::Changed { approval: i, files: changed } }
    }

    /// Files of approvals that hold, each with its stage: Claude must not change them (design 5.4, W3).
    pub fn locked_files(&self, root: &Path) -> Vec<(&'static str, String)> {
        STAGES.iter()
            .filter_map(|s| match self.state(s, root) { State::Held(i) => Some((*s, i)), _ => None })
            .flat_map(|(s, i)| self.events[i].files.iter().map(move |f| (s, f.path.clone())))
            .collect()
    }
}

/// Now, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
pub fn now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = ((secs / 86400) as i64, secs % 86400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kit-appr-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn ev(stage: &str, action: &str, files: Vec<FileHash>) -> Event {
        Event { stage: stage.into(), action: action.into(), by: "dev@example.com".into(), at: now(),
                path: (stage == "analysis" && action == "approve").then(|| "full".into()),
                reason: (action == "revise").then(|| "client changed scope".into()), kit: Some("0.1.0".into()), files }
    }

    fn hashed(root: &Path, rel: &str, body: &str) -> FileHash {
        std::fs::write(root.join(rel), body).unwrap();
        FileHash { path: rel.into(), sha256: sha256_file(&root.join(rel)).unwrap() }
    }

    #[test]
    fn append_keeps_earlier_bytes_and_reads_back() {
        let d = dir("append");
        let f = d.join("approvals.yml");
        let e1 = ev("analysis", "approve", vec![hashed(&d, "req.md", "a")]);
        append(&f, "ABC-1", &e1).unwrap();
        let first = std::fs::read_to_string(&f).unwrap();
        append(&f, "ABC-1", &ev("analysis", "revise", vec![])).unwrap();
        let both = std::fs::read_to_string(&f).unwrap();
        assert!(both.starts_with(&first));
        let a = read(&f).unwrap();
        assert_eq!(a.feature, "ABC-1");
        assert_eq!(a.events.len(), 2);
        assert_eq!(a.events[0], e1);
    }

    #[test]
    fn states_follow_the_rules_of_s01_r2() {
        let d = dir("state");
        let mut a = Approvals { feature: "ABC-1".into(), events: vec![] };
        assert_eq!(a.state("analysis", &d), State::Open);
        a.events.push(ev("analysis", "approve", vec![hashed(&d, "req.md", "v1")]));
        a.events.push(ev("design", "approve", vec![hashed(&d, "design.md", "v1")]));
        assert_eq!(a.state("analysis", &d), State::Held(0));
        assert_eq!(a.state("design", &d), State::Held(1));
        assert_eq!(a.locked_files(&d), vec![("analysis", "req.md".into()), ("design", "design.md".into())]);

        std::fs::write(d.join("design.md"), "v2").unwrap();
        assert_eq!(a.state("design", &d), State::Changed { approval: 1, files: vec!["design.md".into()] });
        std::fs::write(d.join("design.md"), "v1").unwrap();

        a.events.push(ev("analysis", "revise", vec![]));
        assert_eq!(a.state("analysis", &d), State::Revised(2));
        assert_eq!(a.state("design", &d), State::Reopened { approval: 1, by_revision: 2 });
        assert!(a.locked_files(&d).is_empty());

        a.events.push(ev("analysis", "approve", vec![hashed(&d, "req.md", "v2")]));
        assert_eq!(a.state("analysis", &d), State::Held(3));
        assert_eq!(a.state("design", &d), State::Reopened { approval: 1, by_revision: 2 }, "design must be approved again");
    }

    #[test]
    fn now_is_utc_iso() {
        let t = now();
        assert!(regex::Regex::new(r"^20\d\d-\d\d-\d\dT\d\d:\d\d:\d\dZ$").unwrap().is_match(&t), "{t}");
    }
}
