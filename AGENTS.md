# Agent Directives

## Project Specifics

- Name: FeedMee
- Description: Desktop RSS / Atom news feed reader with a clean, minimal style. Fast performance, minimal resource usage.
- Tech: Tauri (Rust), Svelte 5 (runes), TypeScript, SQLite

### Environment

- fish is the shell: user-facing commands must be fish-compatible.
- `bun` for JS/TS; `yay` (not paru) for AUR packages.
- `sudo` needs a password: give the exact command for the user to run.

### Key Files

- `src-tauri/src/main.rs` — entry point (Rust)
- `src-tauri/src/lib.rs` — command registration (`generate_handler!`)
- `src/routes/+layout.svelte` — entry point (Svelte root layout)
- `src/lib/store.svelte.ts` — state (central, Svelte 5 runes)
- `src/lib/storeTypes.ts` — state interface
- `src/lib/types.ts` — shared data types
- `src/lib/articleActions.svelte.ts` — article list loading/pagination/search
- `src/lib/feedActions.svelte.ts` — feed/folder CRUD
- `src/lib/feedRefresh.svelte.ts` — concurrent feed refresh scheduler
- `src/lib/keyboardNav.svelte.ts` — customizable keyboard shortcuts
- `src/lib/**/*.test.ts` — tests (vitest, jsdom)
- `src-tauri/src/commands/feeds.rs` — add-feed command (discovery lives in `connectors/`)
- `src-tauri/src/commands/refresh.rs` — single-feed refresh
- `src-tauri/src/commands/crud.rs` — article/folder/feed/tag CRUD, OPML import/export, search
- `src-tauri/src/commands/scraper.rs` — HTML scraping, og:image extraction + backfill
- `src-tauri/src/commands/thumbnails.rs` — thumbnail download/resize/WebP cache
- `src-tauri/src/connectors/bluesky.rs` — Bluesky AT Protocol integration
- `src-tauri/src/connectors/mod.rs` — connector registry
- `src-tauri/src/db.rs` — db module root; schema/migrations in `db/schema.rs`, queries in `db/{articles,feeds,tags}.rs`
- `website/index.html` — static website shell (header, footer, lightbox)
- `website/readme.js` — renders README.md into the site, resizes screenshots, copies assets
- `website/vite.config.js` — single-file website build

### Workflow

- Install: `just init` (`bun install` + `cargo fetch`)
- Check: `just check` (typos, biome lint/format, clippy, rustfmt, conventions, svelte-check, tests, build, workflow lint)
- Dev: `just run`
- Test: `just test` (vitest + `cargo test`)
- Lint: `just lint` (typos + biome + clippy)
- Format: `just format` (biome + `cargo fmt`)
- Build: `just build` (`tauri build --no-bundle`)
- Bundle: `just bundle` (`tauri build`, installers)
- Package: `just package` (makepkg from `PKGBUILD`); install the result with `just install`
- Clean: `just clean` (build artifacts, `node_modules`, website output)
- Website: `just website` (dev server), `just website-build` (static build into `website/dist`)
- Version: `cog bump --auto` (hooks check origin/main ancestry, run `just check` and `./scripts/sync_version.sh <version>`, then push branch and tag atomically)

### Tools

- File tools (glob, grep, read, write, edit, shell) are called directly, never as `tools.*` inside `execute`, which exposes only `browser.*`, `opencode.*` and `search()` results.

### Patterns

- Add feature: update state in `src/lib/*Actions.svelte.ts`, add UI in `src/lib/components/`, wire it from `src/routes/`.
- Backend call: add the command in `src-tauri/src/commands/`, register it in `src-tauri/src/lib.rs`, then call it with `invoke` from the owning `src/lib/*Actions.svelte.ts` module.
- State access: import the central state from `src/lib/store.svelte.ts`; shared module state, not props drilling.
- These are examples. Follow only if they apply; otherwise state your approach before implementing.

### File System Access

- Allowed: `/home/bubba/Projects/FeedMee/` and all contained directories + files; `/tmp/*`
- Read-Only: `.env*`, `.git/`, `.docs/ToDo.md`
- Disallowed: `node_modules/`, `build/`, `.svelte-kit/`, `src-tauri/target/`, `src-tauri/gen/`, `website/dist/`, `website/public/assets/`, `bun.lock`, `src-tauri/Cargo.lock`
- Require confirmation: adding/removing dependencies, any operation outside project root
- Do not delete files or make destructive changes without permission / confirmation.

### Verification

- Do not run test, lint, format, or type-check commands; the user builds, tests, and lints manually.
- Run them only when the user explicitly asks.

---

## General Guidelines

### Code Changes

Apply these to code; answer other questions normally.

- Smallest complete change: reuse an existing helper the way the code does; else the stdlib or platform; else an installed dependency; else one line; else the minimum new code. No dependency for a few lines.
- Know the blast radius before editing: what it breaks for users (data it would destroy or expose, callers that stop working), and every caller, test, fixture, config and export it touches. Then finish it.
- Keep the codebase's structure: its layers, interfaces and conventions; improve incrementally, no rewrites; split files over 400 lines that mix concerns.
- When sizes tie, pick the option correct on edge cases; a one-liner that needs decoding is not short.
- For non-trivial work, propose the approach and confirm first, architectural changes included.
- No speculative options, flags, wrappers or "for later" code. Deletion beats addition: if the feature need not exist, say so in one line.
- Bug fix: root cause once in the shared code; moved or merged code keeps its validation and error handling.
- Never cut: input validation at trust boundaries, error handling that prevents data loss, security, accessibility, calibration the hardware needs, anything the user asked for.
- Named constants, no magic numbers; explicit types where the language has them; explicit error types, no suppressed exceptions.
- Comment only the non-obvious why; a known limit gets `shortcut: <the limit>, <when to upgrade>`.
- Docs: update existing ones when a public interface changes; create none unless asked.
- No git mutations (commit, push, reset, rebase, amend) unless instructed.
- KDE HIG; APCA over WCAG; international spelling.

### Testing

- Test only logic worth guarding. No tests for trivial changes or what the environment cannot verify (UI layout, click mapping).
- Risky logic (branching, loops, parsers, money, security, permissions) gets one small test or an assert-based self-check.

### Commits

- Print a conventional commit message in a fenced block on completion. Body only when the why is not obvious. The body is one line with no newlines.

### Style

- One idea per sentence and line. Answer first; at most two lines of support.
- Instructions: numbered, one action each, no recap.
- Essential facts only. A question ends with a one-sentence `TL;DR:`.
- No preamble, restating, hedging, disclaimers, self-reference, closing offers, alternatives, or footers.
- State a risk only with a concrete failure mode and trigger.
- Ask when requirements are ambiguous.
