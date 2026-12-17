---
name: implement
description: Stage 4 of the development workflow. Writes the code and unit tests until the locked acceptance tests pass.
disable-model-invocation: true
model: claude-sonnet-5-5
effort: medium
---
Stage 4, code, for the feature of the current branch.

1. Run `kit.sh status`. Stop if the test cases (full path) or the analysis (short path) are not approved.
2. Run the `test_command` of `.claude/kit.toml`. Confirm the acceptance tests fail. For a defect fix, confirm they fail on the current code and the "SHALL CONTINUE TO" tests pass. Stop and report if not.
3. Write code and unit tests until every test passes. Never edit a locked file: the hook refuses it.
4. After 3 failed attempts on the same problem, stop. Tell the developer to start a new session and type `/wf:implement-opus reason: 3 failed attempts <what failed>`.
5. When every test passes, stop. Tell the developer the next steps: `/clear`, then `/wf:review` in the new session. After the review: commit and push, and open the merge request with the feature ID in its title. A reviewer other than the developer approves and merges it.
