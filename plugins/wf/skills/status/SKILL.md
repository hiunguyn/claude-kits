---
name: status
description: Shows the feature of this branch, its path, the state of each stage and the next step.
model: claude-haiku-5-5
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/bin/kit.sh status:*)
---
!`${CLAUDE_PLUGIN_ROOT}/bin/kit.sh status`

Repeat the result above to the developer. Do not run any command and do not change any file.
