# <Feature ID> <Title>: requirements

<!--
Rules for the whole document:
1. Write what the system must do, seen from outside: by a user, another system, the client or the law. Do not write
   how it is built: no names of classes, functions, files, tables, libraries or internal APIs. Names that a user or
   another system sees are allowed: screens, messages, external systems.
2. Write only what comes from the request or from the requester's answers. Anything else is an assumption (section 6)
   or an open question (section 7).
3. One rule per BR, one check per AC.
4. No vague words such as fast, easy, secure or user-friendly without a measure.
5. Write "The system shall ...". Do not use "should" or "may" for a requirement.
6. Use the terms of the request, one term for one thing.
7. Keep every heading. A section that does not apply says "None".
-->

## 1. Feature

- Feature ID:
- Title:
- Request: <link to the ticket or request>
- Work type: feature | enhancement | defect fix
- Purpose:
- Path: full | short
- Reason for the path:

<!--
Purpose: 1 to 3 sentences. Who needs the feature, what problem it solves, why.
Path: short only when the change needs no design. It adds no component, changes no interface or stored data
structure, and leaves no design choice to make. A change that touches a risk zone takes the full path whatever its
size. Risk zones: authentication, access control, personal data, interfaces to other systems, the database schema,
and the zones the project lists. In doubt, choose full.
Reason: for the short path, say why no design is needed and that no risk zone is touched. Name the zone, not files.
Example:
- Work type: feature
- Purpose: Customers who forget their password cannot log in and call the help desk. They need to set a new
  password themselves, by email.
- Path: full
- Reason for the path: touches authentication, a risk zone.
-->

## 2. Scope

- In:
- Out:

<!--
In: what this change delivers. When the change must alter a related existing flow, write that change here.
Out: what someone could expect from this request but this change does not deliver.
Example:
- In: request a reset link by email. Set a new password from the link.
- Out: reset by SMS. Change of password while logged in.
-->

## 3. Business rules

<!--
One rule or behaviour per item, stated as what the system does. Number them BR-1, BR-2, ...
Example:
- BR-1: A reset link is valid for 30 minutes after it is sent.
- BR-2: A reset link can be used once.
-->

## 4. Acceptance criteria

<!--
Each criterion is decided pass or fail without judgment. Number them AC-1, AC-2, ... and name the BR each one checks
where there is one. Use "Given ... When ... Then ..." or "WHEN ... THE SYSTEM SHALL ...". Cover the normal case,
errors and boundary cases. A measurable quality target of section 5 is also written here.
Example:
- AC-1 (BR-1): WHEN a user opens a reset link older than 30 minutes, THE SYSTEM SHALL refuse it and show message
  M-04.
- AC-2 (BR-2): WHEN a user opens a reset link that was already used, THE SYSTEM SHALL refuse it and show message
  M-05.
- AC-3: WHEN a user requests a reset for an email address that has no account, THE SYSTEM SHALL show the same
  confirmation as for a known address.
Defect fix only: also write the existing behaviour that must not change, each line tied to a condition near the
defect, in the form "WHEN [condition] THEN the system SHALL CONTINUE TO [existing behaviour]".
Example for a defect fix where the login fails for email addresses with capital letters:
- AC-4: WHEN a user logs in with an email address in lower case and the correct password, THEN the system SHALL
  CONTINUE TO open the start page.
-->

## 5. Quality requirements and constraints

<!--
Requirements on security and personal data, performance, compatibility, and constraints set by the client, the law
or an existing system. Write only targets and constraints that others set. A choice of the developer belongs in the
design. If nothing applies beyond the project's standards, write "None beyond the project's standards".
Example:
- Personal data: the reset email shows no password and no account data other than the user's name.
- Constraint set by the client: emails are sent only through the client's mail service.
-->

## 6. Assumptions and dependencies

<!--
Assumptions: what is taken as true without confirmation. The approver accepts each one with the document. If an
assumption turns out wrong, the document is revised.
Dependencies: other systems or teams the feature relies on, and what is exchanged with them. How the connection is
built belongs in the design, unless the other system sets it (then it is a constraint in section 5).
Example:
- Assumption: every account has a verified email address.
- Dependency: the client's mail service sends the reset email.
-->

## 7. Open questions

| ID | Question | Who answers | Answer |
|---|---|---|---|

<!--
Number them OQ-1, OQ-2, ... Ask instead of guessing. The document is approved only when every question has an answer
or has become an assumption in section 6 that the approver accepts. Keep answered questions with their answer.
Example:
| OQ-1 | Does a reset link stop working when the user requests a newer one? | Requester | Yes, only the newest link works. Added as BR-3. |
-->
