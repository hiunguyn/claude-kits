//! The feature of the current branch: .claude/kit.toml (design 4), git, and the stage documents (design 2.2).

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Deserialize, Debug)]
pub struct KitToml {
    pub feature_id_pattern: String,
    pub branch_pattern: String,
    #[serde(default = "main")]
    pub main_branch: String,
    #[serde(default)]
    pub test_paths: Vec<String>,
    // Read by the /wf:implement skills from the file itself, not by kit.
    #[serde(default)]
    #[allow(dead_code)]
    pub test_command: Option<String>,
    #[serde(default)]
    pub risk_zones: BTreeMap<String, Vec<String>>,
}

fn main() -> String {
    "main".into()
}

pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").args(args).current_dir(root).output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn globs(patterns: &[String]) -> Result<GlobSet, String> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        // Case-insensitive: paths are compared in lower case by the workflow guard, as on Windows and macOS disks.
        b.add(GlobBuilder::new(p).case_insensitive(true).build().map_err(|e| format!("bad pattern {p:?} in kit.toml: {e}"))?);
    }
    b.build().map_err(|e| e.to_string())
}

pub struct Feature {
    pub root: PathBuf,
    pub key: String,
    pub branch: String,
    pub cfg: KitToml,
    tests: GlobSet,
}

/// Why there is no feature: `None` means the folder is simply not feature work (no repository, no kit.toml,
/// another branch); `Broken` means it should be and cannot be read, so the workflow guard fails closed.
pub enum NoFeature {
    None(String),
    Broken(String),
}

impl Feature {
    /// The feature of the branch checked out under `cwd`. Every error says what to do.
    pub fn load(cwd: &Path) -> Result<Feature, String> {
        Self::open(cwd).map_err(|(NoFeature::None(e) | NoFeature::Broken(e))| e)
    }

    pub fn open(cwd: &Path) -> Result<Feature, NoFeature> {
        use NoFeature::{Broken, None};
        let root = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"]).map_err(|e| {
            if e.starts_with("cannot run git") { Broken(e) } else { None("this folder is not in a git repository".into()) }
        })?);
        let toml_file = root.join(".claude").join("kit.toml");
        let text = std::fs::read_to_string(&toml_file)
            .map_err(|_| None(format!("{} is missing: type /wf:init to create it", toml_file.display())))?;
        let cfg: KitToml = toml::from_str(&text).map_err(|e| Broken(format!("{}: {e}", toml_file.display())))?;
        let branch = git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]).map_err(Broken)?;
        let re = regex::Regex::new(&cfg.branch_pattern).map_err(|e| Broken(format!("branch_pattern in kit.toml: {e}")))?;
        let key = re.captures(&branch).and_then(|c| c.name("id")).map(|m| m.as_str().to_owned()).ok_or(None(format!(
            "branch {branch:?} does not match branch_pattern {:?}: work on a branch such as feature/<KEY>-<description>",
            cfg.branch_pattern)))?;
        let id_re = regex::Regex::new(&cfg.feature_id_pattern).map_err(|e| Broken(format!("feature_id_pattern in kit.toml: {e}")))?;
        if !id_re.is_match(&key) {
            return Err(Broken(format!("{key:?} from the branch does not match feature_id_pattern {:?}", cfg.feature_id_pattern)));
        }
        let tests = globs(&cfg.test_paths).map_err(Broken)?;
        for (zone, patterns) in &cfg.risk_zones {
            globs(patterns).map_err(|e| Broken(format!("risk_zones.{zone}: {e}")))?;
        }
        Ok(Feature { root, key, branch, cfg, tests })
    }

    /// docs/features/<KEY>, relative to the repository root.
    pub fn dir(&self) -> String {
        format!("docs/features/{}", self.key)
    }

    /// docs/features/<KEY>/<KEY>_<kind>.md, relative to the repository root.
    pub fn doc(&self, kind: &str) -> String {
        format!("{}/{}_{kind}.md", self.dir(), self.key)
    }

    pub fn is_test_path(&self, rel: &str) -> bool {
        self.tests.is_match(rel)
    }

    /// Files that this branch adds, changes or deletes, against the merge-base of main_branch,
    /// committed or not, untracked included. Sorted, relative to the root.
    fn changed_files(&self) -> Result<Vec<String>, String> {
        let base = git(&self.root, &["merge-base", "HEAD", &self.cfg.main_branch]).unwrap_or_else(|_| "HEAD".into());
        let mut files: Vec<String> = git(&self.root, &["diff", "--name-only", &base])?
            .lines()
            .chain(git(&self.root, &["ls-files", "--others", "--exclude-standard"])?.lines())
            .map(str::to_owned)
            .collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Files under test_paths that this branch adds or changes.
    pub fn changed_tests(&self) -> Result<Vec<String>, String> {
        Ok(self.changed_files()?.into_iter().filter(|f| self.is_test_path(f) && self.root.join(f).is_file()).collect())
    }

    /// The risk zone of kit.toml that a path, relative to the root, falls in.
    pub fn risk_zone_of(&self, rel: &str) -> Option<&str> {
        self.cfg.risk_zones.iter().find(|(_, p)| globs(p).is_ok_and(|s| s.is_match(rel))).map(|(z, _)| z.as_str())
    }

    /// Each risk zone of kit.toml that a file of the branch diff falls in, with the first such file.
    pub fn touched_risk_zones(&self) -> Result<Vec<(String, String)>, String> {
        let files = self.changed_files()?;
        let mut out = Vec::new();
        for (zone, patterns) in &self.cfg.risk_zones {
            let set = globs(patterns)?;
            if let Some(f) = files.iter().find(|f| set.is_match(f)) {
                out.push((zone.clone(), f.clone()));
            }
        }
        Ok(out)
    }

    pub fn user(&self) -> Result<String, String> {
        git(&self.root, &["config", "user.email"])
            .ok()
            .filter(|e| !e.is_empty())
            .ok_or("git config user.email is not set: set it, the approval records who approved".into())
    }
}
