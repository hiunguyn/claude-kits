---
name: test-cases
description: Stage 3 of the development workflow. Writes the test-case document and the acceptance test code from the approved requirements and design.
disable-model-invocation: true
model: claude-sonnet-5-5
effort: high
---
Stage 3, test cases, for the feature of the current branch.

1. Run `kit.sh status`. Stop if the stage before is not approved.
2. Copy `${CLAUDE_PLUGIN_ROOT}/templates/test-cases-template.md` to `docs/features/<KEY>/<KEY>_test-cases.md`. Write at least one TC per AC, with concrete values and expected results taken from the requirements.
3. Write the acceptance test code only under the `test_paths` of `.claude/kit.toml`. The `Test code:` field of each TC names its test.
4. Check the document with `${CLAUDE_PLUGIN_ROOT}/templates/test-cases-checklist.md` and list the findings for the developer.
5. Stop. Tell the developer to have it reviewed, then to type `/wf:approve test-cases`.
