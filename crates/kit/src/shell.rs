//! Reads a Bash command the way a shell splits it, well enough to see the files it names and the commands it runs.
//! It catches accidents, not a deliberate bypass: `sh -c`, a script, `$(...)` inside quotes are not read.

/// The simple commands of a command line, each as its words with the quotes removed.
/// `;` `&` `|` `(` `)` `` ` `` and newlines end a simple command; `<` and `>` only end a word.
pub fn commands(line: &str) -> Vec<Vec<String>> {
    split(line, false)
}

/// Stands for `>` or `>>` in the words of `with_redirects`; no word of a real command line holds a NUL.
pub const REDIRECT: &str = "\0>";

/// Like `commands`, with `REDIRECT` before each output redirection target.
pub fn with_redirects(line: &str) -> Vec<Vec<String>> {
    split(line, true)
}

fn split(line: &str, redirects: bool) -> Vec<Vec<String>> {
    let mut cmds = vec![Vec::new()];
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    let end_word = |cmds: &mut Vec<Vec<String>>, word: &mut String, in_word: &mut bool| {
        if *in_word {
            cmds.last_mut().unwrap().push(std::mem::take(word));
            *in_word = false;
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for q in chars.by_ref() {
                    if q == '\'' { break; }
                    word.push(q);
                }
            }
            '"' => {
                in_word = true;
                while let Some(q) = chars.next() {
                    match q {
                        '"' => break,
                        '\\' => { if let Some(n) = chars.next() { word.push(n); } }
                        _ => word.push(q),
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(n) = chars.next() { word.push(n); }
            }
            ';' | '&' | '|' | '(' | ')' | '`' | '\n' => {
                end_word(&mut cmds, &mut word, &mut in_word);
                if !cmds.last().unwrap().is_empty() { cmds.push(Vec::new()); }
            }
            '<' | '>' => {
                end_word(&mut cmds, &mut word, &mut in_word);
                let cur = cmds.last_mut().unwrap();
                if redirects && c == '>' && cur.last().map(String::as_str) != Some(REDIRECT) {
                    cur.push(REDIRECT.into());
                }
            }
            c if c.is_whitespace() => end_word(&mut cmds, &mut word, &mut in_word),
            '$' if chars.peek() == Some(&'(') => {
                end_word(&mut cmds, &mut word, &mut in_word);
                if !cmds.last().unwrap().is_empty() { cmds.push(Vec::new()); }
            }
            _ => { in_word = true; word.push(c); }
        }
    }
    end_word(&mut cmds, &mut word, &mut in_word);
    cmds.retain(|c| !c.is_empty());
    cmds
}

/// The words of a command that may be paths: every word, the value of `--flag=value` and `NAME=value`,
/// and each part of a `a:b` list such as a Docker volume (`$HOME/.aws:/root/.aws`). `C:/x` stays whole.
pub fn path_words(cmd: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    for w in cmd {
        let v = match w.split_once('=') {
            Some((_, v)) if !v.is_empty() => v,
            Some(_) => continue,
            None if w.starts_with('-') => continue,
            None => w.as_str(),
        };
        out.push(v);
        let drive = v.len() >= 2 && v.as_bytes()[0].is_ascii_alphabetic() && v.as_bytes()[1] == b':';
        if v.contains(':') && !drive {
            out.extend(v.split(':').filter(|s| !s.is_empty()));
        }
    }
    out
}

/// The program a command runs, without its folder and `.exe`, after `NAME=value` words and
/// `sudo`-like wrappers, with the words after it.
fn program<'a>(cmd: &[&'a str]) -> Option<(&'a str, Vec<&'a str>)> {
    let mut words = cmd.iter().copied().skip_while(|w| w.contains('=') && !w.starts_with('-'));
    let mut prog = words.next()?;
    while matches!(prog, "sudo" | "command" | "exec" | "env" | "time" | "nohup") {
        prog = words.next()?;
    }
    let prog = prog.rsplit(['/', '\\']).next().unwrap_or(prog);
    Some((prog.strip_suffix(".exe").unwrap_or(prog), words.collect()))
}

/// BF-5: a command that prints a stored token. Returns the command's usual name.
pub fn token_command(cmd: &[String]) -> Option<&'static str> {
    let words: Vec<&str> = cmd.iter().map(String::as_str).collect();
    let (prog, args) = program(&words)?;
    let has = |w: &str| args.contains(&w);
    let after = |a: &str, b: &str| args.iter().position(|w| *w == a).is_some_and(|i| args[i + 1..].contains(&b));
    match prog {
        "gh" if after("auth", "token") => Some("gh auth token"),
        "gh" if after("auth", "status") && (has("--show-token") || has("-t")) => Some("gh auth status --show-token"),
        "kubectl" if after("config", "view") && (has("--raw") || args.iter().any(|w| w.contains("jsonpath"))) => {
            Some("kubectl config view --raw / -o jsonpath")
        }
        p if p.starts_with("docker-credential-") && has("get") => Some("docker-credential-<helper> get"),
        _ => None,
    }
}

/// The files a command of `with_redirects` writes, moves or deletes: redirection targets, and the file
/// arguments of `tee`, `cp`, `mv`, `rm`, `touch`, `sed -i` and the like. Catches accidents only (design 5.4).
pub fn write_targets(cmd: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut words = Vec::new();
    let mut it = cmd.iter().map(String::as_str).peekable();
    while let Some(w) = it.next() {
        if w == REDIRECT {
            out.extend(it.next_if(|t| *t != REDIRECT));
        } else {
            words.push(w);
        }
    }
    let Some((prog, args)) = program(&words) else { return out };
    let files: Vec<&str> = args.iter().copied().filter(|a| !a.starts_with('-')).collect();
    let in_place = args.iter().any(|a| *a == "--in-place" || (a.starts_with('-') && !a.starts_with("--") && a.contains('i')));
    match prog {
        "tee" | "mv" | "rm" | "rmdir" | "touch" | "truncate" | "mkdir" | "unlink" | "shred" | "chmod" => out.extend(files),
        "cp" | "install" | "ln" | "rsync" => out.extend(files.last()),
        // The first word is the script, unless -e or -f gives it.
        "sed" | "perl" if in_place => {
            let script_flag = |a: &str| matches!(a, "-e" | "-f" | "--expression" | "--file");
            let mut rest = Vec::new();
            let mut it = args.iter().copied();
            while let Some(a) = it.next() {
                if script_flag(a) { it.next(); } else if !a.starts_with('-') { rest.push(a); }
            }
            out.extend(rest.into_iter().skip(usize::from(!args.iter().any(|a| script_flag(a)))));
        }
        "dd" => out.extend(args.iter().filter_map(|a| a.strip_prefix("of="))),
        _ => {}
    }
    out
}

/// W2: the command runs the kit binary or its launcher with `approve` or `revise`.
pub fn records_approval(cmd: &[String]) -> bool {
    cmd.iter()
        .position(|w| {
            let b = w.rsplit(['/', '\\']).next().unwrap_or(w);
            matches!(b, "kit" | "kit.sh" | "kit.exe") || b.starts_with("kit-")
        })
        .is_some_and(|i| cmd[i + 1..].iter().any(|w| w == "approve" || w == "revise"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<Vec<String>> {
        commands(line)
    }

    #[test]
    fn splits_like_a_shell() {
        assert_eq!(words("cat .env && echo 'a b' | grep \"x y\""), vec![
            vec!["cat", ".env"], vec!["echo", "a b"], vec!["grep", "x y"],
        ]);
        assert_eq!(words("cat<.env>out 2>&1"), vec![vec!["cat", ".env", "out", "2"], vec!["1"]]);
        assert_eq!(words("echo $(cat ~/.npmrc)"), vec![vec!["echo"], vec!["cat", "~/.npmrc"]]);
        assert_eq!(words("git commit -m \"remove .env\""), vec![vec!["git", "commit", "-m", "remove .env"]]);
    }

    #[test]
    fn path_words_take_flag_values() {
        let c = &words("docker run --env-file=.env -v $HOME/.aws:/root/.aws img")[0];
        assert_eq!(path_words(c), vec!["docker", "run", ".env", "$HOME/.aws:/root/.aws", "$HOME/.aws", "/root/.aws", "img"]);
    }

    #[test]
    fn write_targets_and_kit_records() {
        let t = |line: &str| -> Vec<String> {
            with_redirects(line).iter().flat_map(|c| write_targets(c).into_iter().map(str::to_owned).collect::<Vec<_>>()).collect()
        };
        assert_eq!(t("echo a > out.txt && cat in >> log 2>&1"), vec!["out.txt", "log"]);
        assert_eq!(t("echo '>' notes.md"), Vec::<String>::new());
        assert_eq!(t("cp -r a b dest/ ; mv x y ; rm -f z"), vec!["dest/", "x", "y", "z"]);
        assert_eq!(t("sed -i 's/a/b/' f1 f2 ; sed -n p f3 ; sed -i.bak -e s/a/b/ f4"), vec!["f1", "f2", "f4"]);
        assert_eq!(t("cat a | tee -a b c ; dd if=x of=y ; ls > /dev/null"), vec!["b", "c", "y", "/dev/null"]);
        assert_eq!(t("cat docs/x.md ; git commit -m 'rm x'"), Vec::<String>::new());
        let rec = |line: &str| with_redirects(line).iter().any(|c| records_approval(c));
        assert!(rec("bash ~/.claude/plugins/wf/bin/kit.sh approve analysis --yes"));
        assert!(rec("./kit-linux-x64 revise design --reason x"));
        assert!(rec("cd x && kit approve design"));
        assert!(!rec("kit.sh status") && !rec("grep approve kit-design.md") && !rec("echo approve"));
    }

    #[test]
    fn token_commands_of_bf5() {
        for (line, blocked) in [
            ("gh auth token", true), ("gh auth status --show-token", true), ("gh auth status -t", true),
            ("GH_HOST=x gh auth token", true), ("sudo kubectl config view --raw", true),
            ("kubectl config view -o jsonpath='{.users[0].user.token}'", true),
            ("kubectl config view --output=jsonpath={.users}", true), ("docker-credential-desktop get", true),
            ("docker-credential-wincred.exe get", true),
            ("gh pr list", false), ("gh auth status", false), ("kubectl get pods", false), ("kubectl config view", false),
            ("npm install", false), ("docker pull nginx", false), ("git push", false),
        ] {
            let found = commands(line).iter().any(|c| token_command(c).is_some());
            assert_eq!(found, blocked, "{line}");
        }
    }
}
