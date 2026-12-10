# PanEx

A multi-pane file explorer. One Cargo workspace, three members.

## The product in daily use: the terminal program

- Crate `panex-tui`, in `crates/panex-tui/`. It builds the command `panex`.
- It takes no arguments except `--help` and `--version`, and opens in the
  current directory.
- "TUI" in this repo means this terminal program. The GUI also has a colour
  theme named "tui"; that theme is GUI, not this.

## Workspace

| Member | Path | What it is |
|---|---|---|
| `panex-core` | `crates/panex-core/` | Library: filesystem operations and the `~/.panex/config.toml` config |
| `panex-tui` | `crates/panex-tui/` | The terminal program (`panex`), built on ratatui and crossterm |
| `pane-explorer` | `src-tauri/` | The GUI's Rust side (Tauri v2) |

- `panex-core` is shared by the TUI and the GUI. **A change to it must keep the
  GUI compiling: `cargo check --workspace` is a gate.**
- `panex-tui` depends on `panex-core` by a published version number and by
  path: the workspace builds from the path, crates.io uses the version.
- `src-tauri` depends on `panex-core` by path only.
- The TUI reads [oko](https://github.com/Ivapo/oko) as a child process
  (`oko --follow`), not as a crate. Without a usable `oko` on `PATH` the card
  pane and its `O` key do not exist.

## The GUI is frozen

`src-tauri/`, `src/`, `site/`, `docs/ui.md` and `docs/web-version.md` are
frozen, not abandoned. **Do not change them without the owner's yes.**

What it is: a Tauri v2 desktop app, "PaneExplorer". `src/` is a TypeScript
frontend with no framework, built with Vite and Bun. `src-tauri/src/commands.rs`
holds the Tauri commands; each is a thin wrapper over `panex-core`. `site/` is
the website; a push to `main` that touches `site/` or `src/` redeploys it,
with a web demo, to GitHub Pages.

No spec and no `rules/` file is written for the GUI. Specs and `rules/` cover
the two crates under `crates/` only.

## Commands

Run from the repo root.

```bash
cargo build -p panex-tui                  # builds target/debug/panex
cargo run -p panex-tui                    # runs it in the current directory
cargo test -p panex-core -p panex-tui     # the tests of the two crates
cargo check --workspace                   # the gate: compiles the GUI crate too
```

- **Run your build from `target/`.** Do not `cargo install`: the installed
  `panex` is the owner's working tool and a session does not replace it.
- **Tests never touch the user's real files, `~/.panex/config.toml` or the
  real trash.** File operations in tests use a temporary folder. Two gaps
  exist today and must not grow: `App::new()` reads the real config and the
  start directory, and two card-pane tests run `oko` when it is installed.

## Releases need the owner's yes

Never without being asked:

- push a `tui-v*` tag: it starts `release-tui.yml`, which builds `panex` for
  four targets and makes a GitHub release
- push a `v*` tag: it starts `release.yml`, which builds the GUI and `panex`,
  makes a GitHub release, and runs `cargo publish` for both crates
- run `cargo publish`
- bump a version in any `Cargo.toml`, `package.json` or `tauri.conf.json`

`core-windows.yml` needs no yes: a push on any branch that touches `crates/panex-core/`,
the root `Cargo.toml` or `Cargo.lock` starts it; it runs `panex-core`'s tests on
Windows and starts no release.

## This repo is public

Do not put into any file or commit message:

- the name of any private project of the owner, or of its folder
- a path from the owner's machine, other than the methodology path below
- anything about session logs or real prompts
- a `Claude-Session:` trailer (the `Co-Authored-By:` line stays)

Of the owner's other projects, only oko, qipi and mdview may be named.

## Development flow

This repo is developed spec-driven. Two artifacts, one job each:

- **`specs/<name>_spec.md`**: why we decided something, and the plan.
  Append-only once `accepted`; it does not track the code and may drift from it.
- **`rules/<subsystem>.md`**: what is true right now. It **does** track the
  code, and is corrected against its own sources, freely, with no dated note.
  Each one declares its own `sources`, `covers` and `max_lines`. What each
  module does belongs there, not in this file.

The methodology is `/Users/ivapo/dev/main/spec-driven-dev/spec-authoring.md`:
the frontmatter schema, the phase gate, the review loop. Section references
below (`§3`, `§6.1`) resolve against that file. Spec ids are `px-NNN`,
allocated as `max(existing) + 1` and never reused.

**The observable this project produces is: in a terminal, panex shows folders
side by side in panes, and a file copied, moved, renamed or deleted in one pane
shows correctly in every pane.** Every phase says whether it produces one; a
phase that does not is argued for explicitly.

**Before drafting or changing a spec, read `specs/INDEX.md`. Before changing a
subsystem, read `rules/INDEX.md`.** Both are generated from frontmatter by
`spec-lint --write-index`. Never hand-edit them.

**A phase is not cleared to build until its own review round has converged.**
That is `reviewed` on the phase, not `status` on the document. Run
`/review-spec <spec> --phase N`.

**When a conversation settles on a feature, work §6.1's ordered test before
assuming a new document.** Step 0 asks whether a decision changed at all.
Step 2, appending a phase to the spec that owns the subject, is the commonest
real answer, and the one a fresh context is least likely to reach for.

**"Implement Phase N of `specs/X`" carries two standing plan steps and a
close-out** (§3). The plan states a **commit plan** (a phase is one plan, one
push, and as many commits as the work wants) and a **reconciliation step**
naming which `rules/` files, which user-facing documentation and which stanza
the phase changes, or "none needed" with a reason. When the exit gate passes,
**write that phase's `shipped` date** into `phases[]`: `/review-spec` owns
`reviewed`, and nothing else owns `shipped`.

`spec-lint` is not on `PATH` here. Run it by path, against the repo root,
before committing a spec or rule change:
`/Users/ivapo/dev/main/spec-driven-dev/bin/spec-lint .`
