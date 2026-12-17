---
name: doctor
description: Checks the kit binary, the security settings of the project and the user, and the sandbox.
disable-model-invocation: true
model: claude-haiku-5-5
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/bin/kit.sh doctor:*)
---
!`${CLAUDE_PLUGIN_ROOT}/bin/kit.sh doctor`

Repeat the result above to the developer. For each WARN line, say in one sentence how to fix it. Do not run any command and do not change any file.
