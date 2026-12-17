# <Feature ID> <Title>: AI review

<!-- TEMPORARY: used by /wf:review until the official code-review checklist is published. -->
<!-- This review is an extra check. The approval at checkpoint 4 is the reviewer's, on the git host. -->

- Feature ID:
- Branch: , commit:

| ID | Question | Answer | Note |
|---|---|---|---|
| R1 | Does the code do what the design says (full path) or what the ACs say (short path), and nothing more? | | |
| R2 | Do all acceptance tests and unit tests pass? | | |
| R3 | Are the locked acceptance test files unchanged (sha256 as in approvals.yml)? | | |
| R4 | Short path only: does the diff touch no path in risk_zones? | | |
| R5 | Is the diff free of secrets (BT patterns) and of new files of the blocked file list? | | |

### Findings

| ID | File:line | Finding | Severity |
|---|---|---|---|
