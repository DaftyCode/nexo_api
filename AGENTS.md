# Nexo API project instructions

## Git workflow agreed with the owner

- The user reviews changes and personally creates commits and pushes them to GitHub.
- Leave changes unstaged. Do not run `git add`, `git commit` or `git push` automatically.
- Do not create commits or upload code through the GitHub API, browser or automation to bypass this workflow.
- At the end of each change, provide a proposed Conventional Commits title and a concise description of the changes and validation.
- Read-only Git commands remain allowed. Only perform commit or push operations if the user explicitly requests that specific operation later.


- This repository contains the original Nexo API application source.
- Preserve Rust hexagonal dependencies: domain → no adapters; application → domain and ports; infrastructure and engine → application; HTTP → application; server and desktop are composition roots.
- Nexo is single-user and local: one person, loopback only, per-run token or one-time link session. Do not reintroduce accounts, members or server hosting unless the owner asks.
- The runtime contains no Node: `nexo-engine` (Rust) runs requests, QuickJS scripts, protocols, mocks, datasets and the vault. Node is a build tool only, pinned by `.node-version`.
- Preserve Angular Clean Architecture: domain and application contain no Angular imports. Presentation calls application-owned contracts. Infrastructure implements those contracts. The composition root binds providers.
- Use the official Angular skills retained at `tools/agent-skills/angular-developer/SKILL.md` and `tools/agent-skills/angular-new-app/SKILL.md`, and read relevant referenced guidance before changing forms, rendering or tests.
- Angular 22 uses Signal Forms, standalone components, signals, OnPush, modern template control flow, and lazy routes. Do not introduce React or NgModules.
- Use the Rust Book, Cargo Book and Rust API Guidelines as official Rust references. No third-party skill is represented as an official Rust skill.
- Preserve document revisions, workspace scoping, secret redaction, the egress policy, the script sandbox limits, engine operation allowlists and loopback-only access.
- Styles read design tokens only (`--nexo-*`, see `src/styles/README.md`): no literal colours or font, spacing, corner, shadow, motion or stacking values outside `src/styles/tokens/` and each template's `_theme.scss` (`tools/check-style-tokens.mjs`, part of `test:architecture`).
- The interface is client-rendered only (no SSR). Private API responses must not be cached or persisted by the browser.
- Add adapters through narrow ports; keep vendor packages outside inward layers. Add meaningful contract tests for behavior changes.
- Database drivers are separate executables in `backend/drivers`, one per engine, depending only on `nexo-driver-sdk`. They are never dependencies of `nexo-server` or the desktop app (`check-architecture`); the installers carry none.
- A database module is installed only when its files match the SHA-256 of the manifest embedded in the app, and its driver is checked again before every start. Downloads go only to the release hosts, through the egress policy.
- A driver receives secrets only in the `connect` message on its standard input, never as arguments, environment or files, and asks the host (`net.resolve`) for every network destination instead of resolving names itself.
- Every file has at most 300 lines (`tools/check-file-size.mjs`, part of `test:architecture`). Split by responsibility before a file reaches it: a Rust module becomes a folder (`name/mod.rs` with its parts) and its tests go to `tests.rs` or `tests/`; a TypeScript module keeps its path and moves parts to `name/`; a long template becomes child components. Only the owner adds entries to `EXCEPTIONS`, with the reason the file cannot be split.
- Every change ships with its unit tests: domain, application and presentation code (components too, not only E2E). Angular coverage stays at 90% or more in statements, branches, functions and lines (`coverageThresholds` in `angular.json`); never lower the thresholds or exclude code to pass them.
- Required checks: `npm run test:architecture`, `npm run i18n:check`, `npm run test:coverage` (what CI runs; `npm test` alone does not measure coverage), `npm run engine:test`, `npm run backend:test`, `npm run backend:clippy`, `npm run build`, `npm run build:desktop`.
- Every change keeps `README.md` and `README.es.md` current, with the same content in both: finished work leaves «Next steps» / «Siguientes pasos» and moves to «What you can do» / «Qué puedes hacer» or the current status; every new task enters next steps in its place in the planned order (the phases of `docs/tareas/README.md`); dropped tasks are removed.
- Every text the interface shows is translated: it goes through transloco with its entry in every catalog (`en.json`, `es.json`), also labels built from ids and words that drivers send. `npm run i18n:check` (run by CI) fails on template text that does not; only what reads the same in every language (a protocol, a format, code, an example) is listed in `tools/i18n-same-text.json`.
- Every message the backend or a driver writes for people is a `text!` template (`nexo_domain::text!`, `nexo_driver_sdk::text!`) whose values are named: `text!("The {module} module is not installed", module)`. Its template, with `{name}` written `{{name}}`, is its key in both catalogs; `npm run i18n:check` fails on a template without translation or whose values do not match. A value that is a message itself (a `Text` or an `Error`) is translated too; never pass English words as values, write one template per case. What a server or a library said goes through `Text::verbatim`. Errors answer `{error, code, template, params}`; a message inside an answer goes next to its English field as `<field>Text`, which the interface shows with the `message` pipe.
- Every new or changed feature also updates the in-app documentation (`src/app/presentation/docs/`, both catalogs): a short "how to use it" in its section, with its index entry.
- Refresh both dependency lockfiles deliberately. `engine:test` builds `nexo-server` and runs the contract tests in `tests/contract`; behavior changes in the engine need a contract test there.
- The desktop build includes its runtime. A UI preview does not verify the packaged executable; use the native app for release verification.
