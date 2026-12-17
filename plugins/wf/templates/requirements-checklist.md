# <Feature ID> <Title>: requirements checklist

- Feature ID:
- Requirements document: <link>, version:
- Checklist version: 1

<!--
How to fill:
1. Order: the agent answers A1 to A5 when the draft is complete. The approver reads the requirements document first, then the agent's findings, then answers H1 to H4.
2. Answers: yes, no, n.a. "n.a." is allowed only on an item that states its condition ("Defect fix only") when the
   condition does not hold. A "no" or "n.a." needs a note.
3. The agent may correct wording in the draft, in at most two rounds. A correction that needs information from the
   requester is not guessed: the agent adds an open question instead. Findings still open after two rounds are
   listed for the approver.
4. The document is approved only when every H item is yes, and every agent finding has a decision.
5. The version in the header is the version of the requirements document the answers hold for. A fix made during
   the review, for a finding or for a "no", is followed in the same pass by updating the answers it affects and the
   version.
6. After a revision of the approved document, the agent answers A1 to A5 again in full. The approver answers again
   H1 when the scope, a BR or an AC changed, H2 when section 6 changed, H3 when the path or a risk zone changed, and
   H4 when section 5 changed. Answers not repeated carry over, and the header names the new version.
-->

## 1. Agent

| ID | Question | Answer | Note |
|---|---|---|---|
| A1 | Is the document free of how the system is built: no names of classes, functions, files, tables, libraries or internal APIs? | | |
| A2 | Can every AC be decided pass or fail without judgment, with no vague word (fast, easy, secure, user-friendly) left without a measure? | | |
| A3 | For every BR, is each error and boundary case covered by an AC, or asked as an open question where the request does not say what the system does? | | |
| A4 | Does every statement come from the request or the requester's answers, with everything else written as an assumption or an open question? | | |
| A5 | Defect fix only: is the behaviour that must not change written as "SHALL CONTINUE TO" lines? | | |

### Findings

| ID | Item | Quote from the document | Finding | Decision |
|---|---|---|---|---|

<!--
One row per finding, numbered F-1, F-2, ... The quote is the exact text the finding is about. Decision, filled by the
approver: "fixed" (the document was changed) or "rejected" with the reason. A finding can be wrong: reject it rather
than change the document to satisfy it.
Example:
| F-1 | A2 | "THE SYSTEM SHALL send the email quickly" | "quickly" has no measure | fixed: "within 1 minute" (AC-5) |
| F-2 | A3 | BR-2 | No AC for a link opened twice at the same time | rejected: the client accepts either result, recorded as an assumption in section 6 |
-->

## 2. Approver

| ID | Question | Answer | Note |
|---|---|---|---|
| H1 | Do the purpose and the scope (In and Out) match what the requester needs? | | |
| H2 | Do I accept each assumption in section 6? | | |
| H3 | Is the path right: short only when no design is needed and no risk zone is touched? | | |
| H4 | Are the security, personal-data and client constraints that apply to this change written in section 5? | | |

<!--
H1: where the project asks the requester to approve, the requester answers H1.
H4: the risk zones and the project's standards name what applies. "None beyond the project's standards" is a yes
when nothing else applies.
-->
