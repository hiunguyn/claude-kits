---
name: setup
description: Writes the security settings into this project's .claude/settings.json and the user's ~/.claude/settings.json.
disable-model-invocation: true
model: claude-haiku-5-5
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/bin/kit.sh setup:*)
---
!`${CLAUDE_PLUGIN_ROOT}/bin/kit.sh setup $ARGUMENTS`

Repeat the result above to the developer. Do not run any command and do not change any file.
