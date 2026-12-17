---
name: review
description: AI review of the feature branch before the human review at checkpoint 4. An extra check, not the approval.
disable-model-invocation: true
model: claude-opus-5-5
effort: high
---
AI review of the feature of the current branch. This must run in a new session.

1. Run `kit.sh status`.
2. Review the branch diff against `${CLAUDE_PLUGIN_ROOT}/templates/code-review-checklist.md`.
3. Write the findings, each with `file:line`, to `docs/features/<KEY>/<KEY>_ai-review.md`.
4. Tell the developer that the reviewer reads the change first and this review after, so the AI review does not steer the human one.
