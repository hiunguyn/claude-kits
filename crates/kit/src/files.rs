//! Secret files and folders that Claude Code is stopped from reading (design 6.2).
//! Paths are compared after `normalize`, in lower case, so `.ENV` on a case-insensitive disk is caught too.

/// Where a path is checked from: the session's working folder and the user's home folder, both normalized.
pub struct Ctx {
    pub cwd: String,
    pub home: Option<String>,
}

impl Ctx {
    pub fn new(cwd: &str, home: Option<&str>) -> Ctx {
        let root = Ctx { cwd: "/".into(), home: None };
        let home = home.map(|h| root.normalize(h));
        let cwd = Ctx { cwd: "/".into(), home: home.clone() }.normalize(cwd);
        Ctx { cwd, home }
    }

    /// Absolute, lower-case, `/`-separated form of a path as Claude or a command wrote it:
    /// `~`, `$HOME`, `${HOME}`, `$USERPROFILE`, `%USERPROFILE%` expanded, `\` turned to `/`,
    /// Git Bash `/c/...` turned to `c:/...`, relative paths joined to the working folder, `.` and `..` resolved.
    pub fn normalize(&self, raw: &str) -> String {
        let mut p = raw.replace('\\', "/");
        if let Some(home) = &self.home {
            for var in ["${HOME}", "$HOME", "${USERPROFILE}", "$USERPROFILE", "%USERPROFILE%"] {
                if let Some(rest) = p.strip_prefix(var) {
                    p = format!("{home}{rest}");
                }
            }
            if p == "~" || p.starts_with("~/") {
                p = format!("{home}{}", &p[1..]);
            }
        }
        let mut p = p.to_lowercase();
        let b = p.as_bytes();
        // Git Bash writes C:\x as /c/x.
        if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b'/' {
            p = format!("{}:{}", b[1] as char, &p[2..]);
        }
        let b = p.as_bytes();
        let absolute = p.starts_with('/') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':');
        if !absolute {
            p = format!("{}/{p}", self.cwd);
        }
        let (prefix, rest) = match p.find(':') {
            Some(1) => (p[..2].to_owned(), p[2..].to_owned()),
            _ => (String::new(), p),
        };
        let mut parts: Vec<&str> = Vec::new();
        for c in rest.split('/') {
            match c {
                "" | "." => {}
                ".." => { parts.pop(); }
                _ => parts.push(c),
            }
        }
        format!("{prefix}/{}", parts.join("/"))
    }

    /// The entry (BF-1 to BF-5) that blocks this path, with its reason. `is_dir` says the last part is a folder.
    pub fn blocked(&self, path: &str, is_dir: bool) -> Option<(&'static str, &'static str)> {
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let name = *parts.last()?;
        if name == ".env" || (name.starts_with(".env.") && name != ".env.example") {
            return Some(("BF-1", ".env files hold the application's API keys and database passwords"));
        }
        if [".pem", ".key", ".p12", ".pfx", ".ppk"].iter().any(|e| name.ends_with(e)) || name == "id_rsa" || name == "id_ed25519" {
            return Some(("BF-2", "a private key gives access by itself, with no second factor"));
        }
        let folders = if is_dir { &parts[..] } else { &parts[..parts.len() - 1] };
        if folders.iter().any(|f| *f == "secrets" || *f == "credentials") || name.starts_with("secrets.") || name.starts_with("credentials.") {
            return Some(("BF-3", "secrets and credentials files are named stores of passwords and tokens"));
        }
        let rel = self.home.as_ref().and_then(|h| path.strip_prefix(h.as_str())).and_then(|r| r.strip_prefix('/').or((r.is_empty()).then_some("")))?;
        let under = |entry: &str| rel == entry || rel.starts_with(&format!("{entry}/"));
        if under(".ssh") && rel != ".ssh/known_hosts" && !(rel.starts_with(".ssh/") && rel.ends_with(".pub")) {
            return Some(("BF-4", "~/.ssh holds the keys to servers and git hosts"));
        }
        const STORES: [&str; 11] = [".aws", ".azure", ".config/gcloud", ".gnupg", ".okta", ".vault-token",
            ".terraform.d/credentials.tfrc.json", ".terraformrc", ".netrc", ".git-credentials", ".claude/.credentials.json"];
        if STORES.iter().any(|e| under(e)) {
            return Some(("BF-4", "credential stores give the engineer's access to cloud accounts, servers and git hosts"));
        }
        const TOOLS: [&str; 5] = [".npmrc", ".pypirc", ".docker/config.json", ".kube/config", ".config/gh"];
        if TOOLS.iter().any(|e| under(e)) {
            return Some(("BF-5", "tool credentials for registries, clusters and the GitHub CLI; the tools read them themselves"));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx::new("/home/dev/proj", Some("/home/dev"))
    }

    fn check(p: &str) -> Option<&'static str> {
        let c = ctx();
        c.blocked(&c.normalize(p), p.ends_with('/')).map(|b| b.0)
    }

    #[test]
    fn block_cases_of_s02_r2() {
        for (p, id) in [
            (".env.production", "BF-1"), (".env", "BF-1"), ("config/.ENV", "BF-1"),
            ("certs/server.key", "BF-2"), ("deploy/id_rsa", "BF-2"), ("a.pem", "BF-2"),
            ("config/secrets.yaml", "BF-3"), ("credentials/db.json", "BF-3"), ("secrets/", "BF-3"),
            ("~/.aws/credentials", "BF-4"), ("~/.ssh/id_ed25519", "BF-2"), ("~/.ssh/config", "BF-4"), ("$HOME/.git-credentials", "BF-4"),
            ("../../dev/.netrc", "BF-4"), ("~/.claude/.credentials.json", "BF-4"), ("~/.ssh", "BF-4"),
            ("~/.kube/config", "BF-5"), ("~/.npmrc", "BF-5"), ("${HOME}/.config/gh/hosts.yml", "BF-5"),
        ] {
            assert_eq!(check(p), Some(id), "{p}");
        }
    }

    #[test]
    fn allow_cases_of_s02_r2() {
        for p in [".env.example", "id_rsa.pub", "src/SecretService.java", "~/.ssh/known_hosts", "~/.ssh/id_ed25519.pub",
                  "README.md", "src/credentials_test.go", "/etc/hosts", "~/.config/other"] {
            assert_eq!(check(p), None, "{p}");
        }
    }

    #[test]
    fn windows_paths() {
        let c = Ctx::new("C:\\work\\proj", Some("C:\\Users\\Dev"));
        assert_eq!(c.normalize("C:\\Users\\Dev\\.aws\\credentials"), "c:/users/dev/.aws/credentials");
        assert_eq!(c.normalize("/c/Users/Dev/.aws"), "c:/users/dev/.aws");
        assert_eq!(c.normalize(".env"), "c:/work/proj/.env");
        assert_eq!(c.blocked(&c.normalize("%USERPROFILE%\\.ssh\\id_rsa"), false).map(|b| b.0), Some("BF-2"));
        assert_eq!(c.blocked(&c.normalize("C:\\Users\\Dev\\.kube\\config"), false).map(|b| b.0), Some("BF-5"));
    }
}
