---
name: analysis
description: Stage 1 of the development workflow. Writes the requirements document of the feature on this branch from the request, and answers the agent part of its checklist.
disable-model-invocation: true
model: claude-opus-5-5
effort: high
---
Stage 1, analysis, for the feature of the current branch.

1. Run `kit.sh status` with the Bash tool. Stop if it reports an error, and show it.
2. Ask the developer for the request (ticket text or link) if `$ARGUMENTS` does not give it.
3. Copy `${CLAUDE_PLUGIN_ROOT}/templates/requirements-template.md` to `docs/features/<KEY>/<KEY>_requirements.md` and fill it only from the request and the developer's answers. Everything else becomes an assumption (section 6) or an open question (section 7).
4. Propose the path. Read `risk_zones` in `.claude/kit.toml`: a change that touches one takes the full path.
5. Copy `${CLAUDE_PLUGIN_ROOT}/templates/requirements-checklist.md` to `docs/features/<KEY>/<KEY>_requirements-checklist.md`. Answer A1 to A5 in at most two rounds, with findings that quote the document. Leave H1 to H4 empty.
6. On the short path, also do the steps of /wf:test-cases now.
7. Stop. Tell the developer to have the responsible person review the document, then to type `/wf:approve analysis`.
