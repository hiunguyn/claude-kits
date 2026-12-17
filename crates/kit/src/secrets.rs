//! Secrets of a fixed format, found by their text (design 6.3).
//! The rules come from gitleaks (rules/bt.json, built by scripts/update-gitleaks-rules.py) and are
//! applied the way gitleaks applies them: keywords first, then the regex, the entropy, the allowlists.

use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

const RULES_JSON: &str = include_str!("../rules/bt.json");

/// A regex compiled on first use: most texts hold no keyword of most rules, and a hook process lives for one call.
struct Lazy {
    pattern: String,
    re: OnceLock<Regex>,
}

impl Lazy {
    fn new(pattern: &str) -> Lazy {
        Lazy { pattern: pattern.to_owned(), re: OnceLock::new() }
    }
    fn get(&self) -> &Regex {
        self.re.get_or_init(|| compile(&self.pattern))
    }
}

pub struct Rule {
    pub bt: String,
    pub id: String,
    re: Lazy,
    keywords: Vec<String>,
    entropy: Option<f64>,
    secret_group: Option<usize>,
    allow: Vec<Lazy>,
}

pub struct Rules {
    rules: Vec<Rule>,
    global_allow: Vec<Lazy>,
    stopwords: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub bt: String,
    pub id: String,
    pub start: usize,
    pub end: usize,
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

fn compile(pattern: &str) -> Regex {
    // RE2, which gitleaks uses, reads \w \d \s as ASCII. ASCII mode also keeps `[\w-]{50,1000}` small: in Unicode
    // mode it passes the 10 MB size limit. A pattern that could then match invalid UTF-8 (`[\s\S]`) stays in Unicode mode.
    // A rule that compiles in neither mode is a build defect, caught by the tests.
    Regex::new(&format!("(?-u){pattern}"))
        .or_else(|_| Regex::new(pattern))
        .unwrap_or_else(|e| panic!("rule regex does not compile: {pattern}: {e}"))
}

impl Rules {
    pub fn get() -> &'static Rules {
        static RULES: OnceLock<Rules> = OnceLock::new();
        RULES.get_or_init(|| Rules::load(RULES_JSON))
    }

    fn load(json: &str) -> Rules {
        let v: Value = serde_json::from_str(json).expect("rules/bt.json is not JSON");
        let rules = v["rules"]
            .as_array()
            .expect("rules/bt.json has no rules")
            .iter()
            .map(|r| Rule {
                bt: r["bt"].as_str().unwrap().to_owned(),
                id: r["id"].as_str().unwrap().to_owned(),
                re: Lazy::new(r["regex"].as_str().unwrap()),
                keywords: strings(&r["keywords"]).into_iter().map(|k| k.to_lowercase()).collect(),
                entropy: r["entropy"].as_f64(),
                secret_group: r["secret_group"].as_u64().map(|g| g as usize),
                allow: strings(&r["allow_regexes"]).iter().map(|p| Lazy::new(p)).collect(),
            })
            .collect();
        Rules {
            rules,
            global_allow: strings(&v["global_allow_regexes"]).iter().map(|p| Lazy::new(p)).collect(),
            stopwords: strings(&v["global_stopwords"]).into_iter().map(|w| w.to_lowercase()).collect(),
        }
    }

    /// Every secret in `text`, as byte ranges of the secret itself (not of the text around it).
    pub fn find(&self, text: &str) -> Vec<Finding> {
        let lower = text.to_lowercase();
        let mut out = Vec::new();
        for rule in &self.rules {
            if !rule.keywords.is_empty() && !rule.keywords.iter().any(|k| lower.contains(k.as_str())) {
                continue;
            }
            for caps in rule.re.get().captures_iter(text) {
                // As gitleaks: the secret group if set, else the first group that matched, else the whole match.
                let m = rule
                    .secret_group
                    .and_then(|g| caps.get(g))
                    .or_else(|| (1..caps.len()).find_map(|i| caps.get(i)))
                    .or_else(|| caps.get(0))
                    .unwrap();
                let secret = m.as_str();
                if rule.entropy.is_some_and(|min| shannon(secret) < min) || self.allowed(rule, secret) {
                    continue;
                }
                out.push(Finding { bt: rule.bt.clone(), id: rule.id.clone(), start: m.start(), end: m.end() });
            }
        }
        out.sort_by_key(|f| (f.start, std::cmp::Reverse(f.end)));
        out
    }

    fn allowed(&self, rule: &Rule, secret: &str) -> bool {
        let lower = secret.to_lowercase();
        rule.allow.iter().any(|a| a.get().is_match(secret))
            || self.global_allow.iter().any(|a| a.get().is_match(secret))
            || self.stopwords.iter().any(|w| lower.contains(w.as_str()))
    }

    /// `text` with each secret replaced by `[REDACTED:<BT-id> <rule>]`, or None when it holds none.
    pub fn redact(&self, text: &str) -> Option<String> {
        let found = self.find(text);
        if found.is_empty() {
            return None;
        }
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for f in found {
            if f.start < at {
                continue; // overlaps a secret already replaced
            }
            out.push_str(&text[at..f.start]);
            out.push_str(&format!("[REDACTED:{} {}]", f.bt, f.id));
            at = f.end;
        }
        out.push_str(&text[at..]);
        Some(out)
    }

    /// The first secret in any string of a JSON value (a tool input).
    pub fn first_in_value(&self, v: &Value) -> Option<Finding> {
        match v {
            Value::String(s) => self.find(s).into_iter().next(),
            Value::Array(a) => a.iter().find_map(|x| self.first_in_value(x)),
            Value::Object(o) => o.values().find_map(|x| self.first_in_value(x)),
            _ => None,
        }
    }

    /// A copy of a JSON value with the secrets of every string replaced, or None when it holds none.
    /// The shape is kept: Claude Code accepts updatedToolOutput only in the shape of the tool's output.
    pub fn redact_value(&self, v: &Value) -> Option<Value> {
        match v {
            Value::String(s) => self.redact(s).map(Value::String),
            Value::Array(a) => {
                let new: Vec<Option<Value>> = a.iter().map(|x| self.redact_value(x)).collect();
                new.iter().any(Option::is_some).then(|| {
                    Value::Array(new.into_iter().zip(a).map(|(n, old)| n.unwrap_or_else(|| old.clone())).collect())
                })
            }
            Value::Object(o) => {
                let mut changed = false;
                let mut out = o.clone();
                for (k, x) in o {
                    if let Some(n) = self.redact_value(x) {
                        out.insert(k.clone(), n);
                        changed = true;
                    }
                }
                changed.then_some(Value::Object(out))
            }
            _ => None,
        }
    }
}

/// Shannon entropy in bits per character, as gitleaks computes it.
fn shannon(s: &str) -> f64 {
    let mut counts = std::collections::HashMap::new();
    for c in s.chars() {
        *counts.entry(c).or_insert(0usize) += 1;
    }
    let n = s.chars().count() as f64;
    counts.values().map(|&c| { let p = c as f64 / n; -p * p.log2() }).sum()
}

/// Random secrets that match each rule's format in full. Test values are random, never real, never committed.
/// Random fakes of each rule's format, for the tests and `kit selftest`. Never real secrets.
pub mod fake {
    use std::cell::Cell;

    thread_local!(static STATE: Cell<u64> = Cell::new(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 | 1));

    fn next() -> u64 {
        STATE.with(|s| { let mut x = s.get(); x ^= x << 13; x ^= x >> 7; x ^= x << 17; s.set(x); x })
    }

    pub fn from(set: &str, n: usize) -> String {
        let b = set.as_bytes();
        (0..n).map(|_| b[(next() % b.len() as u64) as usize] as char).collect()
    }

    /// `n` different characters of `set`, in random order.
    fn distinct(set: &str, n: usize) -> String {
        let mut left: Vec<char> = set.chars().collect();
        (0..n).map(|_| left.remove((next() % left.len() as u64) as usize)).collect()
    }

    const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const ALNUM: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    const WORD: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_";
    const URLSAFE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
    const LOWER_ALNUM: &str = "abcdefghijklmnopqrstuvwxyz0123456789";

    /// (rule id, text holding one fake secret of that rule)
    pub fn all() -> Vec<(&'static str, String)> {
        let b64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        vec![
            ("private-key", format!("-----BEGIN RSA PRIVATE KEY-----\n{}\n{}\n-----END RSA PRIVATE KEY-----", from(b64, 64), from(b64, 64))),
            // Distinct characters: a random draw can repeat enough to fall under the rule's entropy of 3.
            ("aws-access-token", format!("id: AKIA{}", distinct(&format!("{UPPER}234567"), 16))),
            ("gcp-api-key", format!("key = \"AIza{}\"", from(URLSAFE, 35))),
            ("azure-ad-client-secret", format!("secret=\"{}8Q~{}\"", from(ALNUM, 3), from(ALNUM, 34))),
            ("github-pat", format!("token ghp_{}", from(ALNUM, 36))),
            ("github-fine-grained-pat", format!("token github_pat_{}", from(WORD, 82))),
            ("github-oauth", format!("token gho_{}", from(ALNUM, 36))),
            ("github-app-token", format!("token ghs_{}", from(ALNUM, 36))),
            ("github-refresh-token", format!("token ghr_{}", from(ALNUM, 36))),
            ("gitlab-pat", format!("token glpat-{}", from(URLSAFE, 20))),
            ("gitlab-pat-routable", format!("token glpat-{}.01{} end", from(ALNUM, 30), from(LOWER_ALNUM, 7))),
            ("anthropic-api-key", format!("key sk-ant-api03-{}AA end", from(URLSAFE, 93))),
            ("anthropic-admin-api-key", format!("key sk-ant-admin01-{}AA end", from(URLSAFE, 93))),
            // The rule ends with \b, so the key's last character must be a letter or digit.
            ("openai-api-key", format!("key sk-proj-{}T3BlbkFJ{}{} end", from(URLSAFE, 74), from(URLSAFE, 73), from(ALNUM, 1))),
            ("npm-access-token", format!("//registry.npmjs.org/:_authToken=npm_{} end", from(LOWER_ALNUM, 36))),
            ("pypi-upload-token", format!("password = pypi-AgEIcHlwaS5vcmc{}", from(WORD, 60))),
            ("kit-db-connection-string", format!("DATABASE_URL=postgres://app:{}@db:5432/app", from(ALNUM, 16))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_compiles_and_has_a_fake() {
        let r = Rules::get();
        let fakes: Vec<&str> = fake::all().into_iter().map(|(id, _)| id).collect();
        for rule in &r.rules {
            assert!(fakes.contains(&rule.id.as_str()), "no fake for {}", rule.id);
            rule.re.get();
            rule.allow.iter().for_each(|a| { a.get(); });
        }
        r.global_allow.iter().for_each(|a| { a.get(); });
    }

    #[test]
    fn each_fake_is_found_by_its_rule() {
        let r = Rules::get();
        for (id, text) in fake::all() {
            let found = r.find(&text);
            assert!(found.iter().any(|f| f.id == id), "{id} not found in {text:?}: {found:?}");
        }
    }

    #[test]
    fn allow_cases_of_s02_r2_pass() {
        let r = Rules::get();
        for text in [
            "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAu1SU1LfVLPHCozMxH2Mo4lgOEePzNm0tRgeLezV6ffAt0\n-----END PUBLIC KEY-----",
            "-----BEGIN RSA PRIVATE KEY-----",
            "AKIAIOSFODNN7EXAMPLE",
            "<your-access-key>",
            "ghp_EXAMPLE <token>",
            "sk-ant-... <api-key>",
            "npm_EXAMPLE https://registry.npmjs.org/",
            "postgres://user@localhost/db",
            "postgres://user:${DB_PASSWORD}@localhost/db",
            "src/SecretService.java",
        ] {
            assert_eq!(r.find(text), vec![], "allow case found: {text:?}");
        }
    }

    #[test]
    fn redact_replaces_only_the_secret_and_keeps_the_shape() {
        let r = Rules::get();
        let (_, text) = fake::all().into_iter().find(|(id, _)| *id == "github-pat").unwrap();
        let v = serde_json::json!({"stdout": text, "stderr": "", "interrupted": false, "n": [1, "ok"]});
        let out = r.redact_value(&v).unwrap();
        assert_eq!(out["stdout"], "token [REDACTED:BT-3 github-pat]");
        assert_eq!(out["interrupted"], false);
        assert_eq!(out["n"], serde_json::json!([1, "ok"]));
        assert_eq!(r.redact_value(&serde_json::json!({"stdout": "nothing here"})), None);
    }

    #[test]
    fn db_url_redacts_the_password_only() {
        let r = Rules::get();
        assert_eq!(
            r.redact("postgres://app:Xy7pQ2mN9vB4@db:5432/app").unwrap(),
            "postgres://app:[REDACTED:BT-6 kit-db-connection-string]@db:5432/app"
        );
    }
}
