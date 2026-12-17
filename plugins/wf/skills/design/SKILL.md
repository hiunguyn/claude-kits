---
name: design
description: Stage 2 of the development workflow (full path only). Writes the design document from the approved requirements.
disable-model-invocation: true
model: claude-opus-5-5
effort: high
---
Stage 2, design, for the feature of the current branch.

1. Run `kit.sh status`. Stop if analysis is not approved, or if the path is short.
2. Copy `${CLAUDE_PLUGIN_ROOT}/templates/design-template.md` to `docs/features/<KEY>/<KEY>_design.md` and fill it from the approved requirements.
3. Name the file for every statement about existing code. Write one DD for each risk zone touched. Map every requirement in section 4.
4. Check the document with `${CLAUDE_PLUGIN_ROOT}/templates/design-checklist.md` and list the findings for the developer.
5. Stop. Tell the developer to have it reviewed, then to type `/wf:approve design`.
