# <Feature ID> <Title>: design

<!--
Rules for the whole document:
1. Every statement about existing code names the file it was checked in, and the class or function where it helps.
   Read the file before writing the statement. Do not describe the code from memory.
2. Point to the requirement IDs (BR, AC, quality items). Do not restate the requirements.
3. State how each change works and the constraints it must keep, not only where to edit.
4. Leave no choice to stage 4 that changes an interface, stored data or a risk zone. Make it here, as a design
   decision.
5. One decision per DD, with the alternatives rejected.
6. No code bodies. Signatures, data shapes and message formats are allowed. Pseudocode only for a new algorithm.
7. Use the names of the code: components, classes, tables, endpoints, screens.
8. Keep every heading. A section that does not apply says "None" and why.
After approval, stage 3 and stage 4 build on this document. If it turns out wrong or incomplete during coding, stop
and report it. The design is revised and approved again.
-->

- Feature ID:
- Requirements: <link>, version:

## 1. Parts of the system affected

<!--
The components, interfaces and stored data that the change touches, as they are now, each with the file it was
checked in. The risk zones touched, by name. The constraints the existing code sets, for example a shared component,
a table other features use, an interface other systems call.
Example:
- Login: `AuthController` in `src/main/java/com/acme/auth/AuthController.java` handles `POST /api/login`.
- Accounts: table `account` with columns `id`, `email`, `password_hash`, created in
  `db/migration/V3__account.sql`.
- Email: `MailClient.send(to, template, values)` in `src/main/java/com/acme/mail/MailClient.java` sends through the
  client's mail service.
- Risk zones touched: authentication, the database schema.
- Constraint: `MailClient` is also used by the order emails. Its signature does not change.
-->

## 2. Changes to interfaces and data

<!--
Components added or changed, and what each does. When more than one component takes part, the flow between them as
numbered steps, or as a diagram when it crosses more than two components.
Each interface added or changed: name, inputs, outputs, errors. Precise enough that stage 3 can write the test code
against it before the code exists.
A screen: its route, its elements with their identifiers, the messages it shows.
Stored data added or changed: the change, what happens to existing data, how the change is rolled back.
A check that no AC covers (migration, rollback, compatibility, a quality target) is written here, with the
requirement it serves.
Example:
- New component `PasswordResetService` in `src/main/java/com/acme/auth/`: creates and checks reset tokens.
- Flow: (1) the user sends an email address from screen `/reset`. (2) `PasswordResetService.requestReset(email)`
  stores a token and calls `MailClient.send`. (3) The user opens the link `/reset/{token}`. (4)
  `PasswordResetService.reset(token, password)` checks the token and updates `account.password_hash`.
- `POST /api/password-reset`. Input `{ "email": string }`. Output `202`, empty body, for every well-formed address,
  known or not (AC-3). Error `400` when the address is not well formed.
- `POST /api/password-reset/{token}`. Input `{ "password": string }`. Output `204`. Errors: `410` with code `M-04`
  when the token is older than 30 minutes (AC-1), `410` with code `M-05` when the token was used (AC-2).
- Screen `/reset/{token}`: field `new-password`, button `reset-submit`, message area `reset-message` that shows M-04
  or M-05.
- Stored data: new table `password_reset_token` with `token_hash`, `account_id`, `created_at`, `used_at`. Migration
  `V12__password_reset_token.sql` adds the table, existing data does not change. Rollback: drop the table. Check:
  migration and rollback run on a copy of the test database (no AC covers it).
-->

## 3. Design decisions and why

<!--
One decision per DD: context, decision, alternatives rejected and why, consequences including risks. Number them
DD-1, DD-2, ... A choice that a quality requirement, a new library or service, or a risk zone forces is always a DD.
Each risk zone named in section 1 has a DD, or a line in section 2, that says how the zone stays protected.
Example:
- DD-1: Store a hash of the reset token, not the token.
  - Context: a reset token gives access to an account (authentication). Requirements section 5, personal data.
  - Decision: the link carries a random 32-byte token. The table stores only its SHA-256 hash.
  - Rejected: the token in clear, because anyone who reads the table could reset any password. A signed token with
    no table, because it cannot be marked as used, which BR-2 needs.
  - Consequences: a lost link cannot be sent again, the user asks for a new one. Old rows stay in the table, this
    change adds no cleanup.
-->

## 4. Requirements covered

| Requirement | Met by | Note |
|---|---|---|

<!--
One row for every BR, every AC and every item of requirements section 5. Met by: the part of section 2 or the DD
that meets it. A requirement that needs no design says "no design needed" and why. A requirement without a row is a
gap, and the design is not ready for approval.
Example:
| BR-1 | Section 2, `POST /api/password-reset/{token}`, error M-04 | |
| AC-3 | Section 2, `POST /api/password-reset`, output 202 for every address | |
| Section 5, personal data | DD-1 | |
| Section 5, client's mail service | Section 1, `MailClient` unchanged | |
-->
