---
name: approve
description: Records the developer's approve of a stage. Only the developer can run it.
disable-model-invocation: true
model: claude-haiku-5-5
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/bin/kit.sh approve:*)
---
<!-- Exactly one ! line: a failing ! line stops the skill after the lines above it already ran (design 3.2). -->
!`${CLAUDE_PLUGIN_ROOT}/bin/kit.sh approve $ARGUMENTS`

Repeat the result above to the developer. Do not run any command and do not change any file.
