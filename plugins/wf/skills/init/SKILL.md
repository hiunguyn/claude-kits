---
name: init
description: Creates .claude/kit.toml, the workflow configuration of this repository, from what the repository shows - branch names, test folders and command, risk zones.
disable-model-invocation: true
model: claude-sonnet-5-5
effort: medium
---
Create `.claude/kit.toml` for this repository.

1. If `.claude/kit.toml` exists, show it and stop, unless the developer asked to write it again. Then propose the changes and wait for a yes before writing. If the hook refuses the write on a feature branch, tell the developer to run `/wf:init` on the main branch.
2. Read `${CLAUDE_PLUGIN_ROOT}/templates/kit.toml`. Keep its keys and comments.
3. Fill each key from the repository. Read only what is needed: the build files, the folder tree, `git branch -a`, `git log --oneline -20`. Never read a secret file.
   - `feature_id_pattern` and `branch_pattern`: the issue key the team uses in branch names and commit messages, such as `ABC-123`. `branch_pattern` captures the key in the group `(?P<id>...)`.
   - `main_branch`: the default branch (`git symbolic-ref refs/remotes/origin/HEAD`, else `main` or `master`).
   - `test_paths`: the folder of the acceptance tests. Use an existing acceptance, e2e or integration test folder. If there is none, propose one beside the unit tests.
   - `test_command`: the command that runs only those tests, taken from the build files.
   - `risk_zones`: globs of the folders that hold authentication, access control, personal data, interfaces to other systems and the database schema. Leave out a zone the repository does not have.
4. Write `.claude/kit.toml`.
5. Show the file. List every value that is a guess. Tell the developer to check it, then commit `.claude/kit.toml`.
