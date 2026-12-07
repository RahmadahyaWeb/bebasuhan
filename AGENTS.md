# Bebasuhan — Laravel for Rust Application

This is a full-stack Laravel for Rust application using **MiniJinja** server-rendered views, **Tailwind CSS v4** (via Vite Plus), and **MySQL** (with database-backed sessions, cache, and queues).

## Product & Workflow References

- Product specification: `PRD.md` (never cut PRD features; simplify implementation, not feature scope).
- Visual & UI tokens: `DESIGN.md` (light black-and-white sneaker-app aesthetic with one `--brand` accent per shop on public pages).
- Task roadmap: `docs/tasks.md`. "Kerjakan tugas berikutnya" = the first unchecked `[ ]` task.
- One task per branch (`feat/<task-id>-<slug>`). A task is done only when its **Check** line is proven (`cargo test`, `cargo clippy --all-targets`, `npm run build`, `npm run check`, and browser verification for UI tasks); tick `[x]` in the same commit.
- Build and verify everything locally first. Do not touch production deployment until all local phases are complete.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, views, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`, subdomain groups).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (tenant scoping, view sharing, security headers).
- `src/models/` — Database models, model-specific enums, policies, and factories (kept together per model).
- `src/actions/` — Reusable multi-step domain operations.
- `src/jobs/` & `src/workflows/` — Background jobs (WA queue, reminders, notifications) and durable workflows.
- `src/services/` — External integrations (Fonnte, QRIS, image/PDF/Excel/QR generation).
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands and task scheduler (`#[schedule::tasks]`).
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — Forward-only Rust migrations (one DDL table change per file for MySQL).
- `resources/views/` — MiniJinja `.html` layouts, components (macros), and page templates.
- `resources/css/` & `resources/js/` — Tailwind CSS v4 styles and lightweight progressive-enhancement TypeScript.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test orders`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build`
- Local dev (server + queue + Vite): `npm run dev`

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version (especially `views.md`, `templates.md`, `routing.md`, `database.md`, `models.md`, `authentication.md`, `social-login.md`, `queues.md`, `scheduling.md`, and `testing.md`).
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Enforce multi-tenant isolation strictly: every shop-scoped query must filter by `shop_id` verified from the authenticated member's session, and every shop-scoped feature must include cross-tenant isolation tests (returning `404` when another tenant probes a foreign record).
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, `client::fake`, `storage::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
