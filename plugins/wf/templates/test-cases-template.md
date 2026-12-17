# <Feature ID> <Title>: test cases

<!--
Rules for the whole document:
1. Every acceptance criterion (AC) of the requirements has at least one test case. Each test case checks one AC.
   One AC may need several test cases: the normal case, each error, each side of each boundary.
2. More test cases for an AC are normal. A test case that checks something no AC states is not added here alone:
   the requirements are changed first (a new AC or an open question).
3. No two test cases check the same thing.
4. Take every expected result from the AC and the requirements. Never from reading or running the code.
5. Defect fix: the test case for the fixed behaviour fails on the current code. The test cases for the behaviour
   that must not change pass on the current code.
6. Concrete values only. Not "a valid user" or "a large file", but the user and the size.
7. One action per step. No "if" in a test case: two conditions are two test cases.
8. Every action that changes something has an expected result.
9. Expected results are what can be seen from outside the system (screen, message, response, file sent), or
   through an interface that the approved design names.
10. Use the terms and IDs of the requirements. No abbreviation that the requirements do not explain.
11. Keep every heading. A section that does not apply says "None".
After approval, this document and its test code do not change in stage 4. If a test case looks wrong during coding,
stop and report it. The change goes back to stage 3 and is approved again.
-->

## 1. Test basis

- Feature ID:
- Requirements: <link>, version:
- Design: <link>, version: | None, short path

<!--
Name the approved versions the test cases were written from. If one of them changes, the test cases that name a
changed AC are reviewed again.
Example:
- Feature ID: ACC-112
- Requirements: docs/features/ACC-112/ACC-112_requirements.md, version approved 2026-12-15
- Design: docs/features/ACC-112/ACC-112_design.md, version approved 2026-12-16
-->

## 2. Shared setup

<!--
State and environment that every test case needs and that the project's standard test setup does not give.
Write it once here instead of in every precondition. If there is none, write "None".
Example:
- The mail service of the test environment is replaced by a mailbox the tests can read.
- Account a.email@example.com exists, password "Old-Pass-1", email address verified.
-->

## 3. Coverage

| AC | Test cases |
|---|---|

<!--
List every AC of the requirements, in order, with the test cases that check it. An AC without a test case stays
visible as an empty cell, and the document is not ready for approval.
Example:
| AC-1 | TC-1, TC-2 |
| AC-2 | TC-3 |
| AC-3 | TC-4 |
-->

## 4. Test cases

### TC-1 (AC-1)

- Precondition:
- Test data:
- Steps:
  1.
- Expected result:
- Test code:

<!--
One block per test case, numbered TC-1, TC-2, ... The heading names the one AC the case checks.
Precondition: the state before the test (Given). Not an action.
Test data: the concrete values the steps use. For a range, a value on each side of the boundary.
Steps: one action per step (When).
Expected result: what is seen after the steps (Then), including the state after the test when it can be observed.
Test code: the automated test that runs this case. If the case cannot be automated (for example how a screen or an
email looks), write "Manual" and the reason. A manual case is a record of what to check by hand. Nothing checks
that it was run.
Example:
### TC-1 (AC-1)
- Precondition: a reset link was sent to a.email@example.com 31 minutes ago and has not been used.
- Test data: link age 31 minutes.
- Steps:
  1. Open the reset link.
- Expected result: the link is refused with message M-04. The password is still "Old-Pass-1".
- Test code: automated, test "TC-1 refuses a reset link older than 30 minutes".

### TC-2 (AC-1)
- Precondition: a reset link was sent to a.email@example.com 29 minutes ago and has not been used.
- Test data: link age 29 minutes.
- Steps:
  1. Open the reset link.
- Expected result: the form to set a new password is shown. No message M-04.
- Test code: automated, test "TC-2 accepts a reset link younger than 30 minutes".
The requirements do not say what happens at exactly 30 minutes. That is an open question on the requirements
document, not a guess in a test case.

Example for a defect fix (login fails for email addresses with capital letters), the unchanged behaviour AC-4:
### TC-5 (AC-4)
- Precondition: account a.email@example.com exists with password "Old-Pass-1".
- Test data: email "a.email@example.com", password "Old-Pass-1".
- Steps:
  1. Log in with the test data.
- Expected result: the start page is shown.
- Test code: automated, test "TC-5 lower-case login still opens the start page". Passes on the current code.
-->
