---
title: core-open
sources:
  - crates/panex-core/src/lib.rs
covers: >
  How panex-core opens files and terminals on each operating system, including the two layers of quoting a command line passes through.
max_lines: 60
generated: 2026-12-10
---

# Opening files and terminals

All in `crates/panex-core/src/lib.rs`. Launchers are spawned and not waited for: only a
failure to start is returned, the exit status is never read, and the child inherits the
caller's stdin, stdout and stderr.

## A file or folder (`lib.rs:open_entry_with_app`)

`Path does not exist: {path}` is checked first. `lib.rs:open_entry` passes no app.

| OS | no app | with app |
|---|---|---|
| macOS | `open <path>` | `open -a <app> <path>` |
| Windows | `cmd /C start "" <path>` | `<app> <path>` |
| Linux | `xdg-open <path>` | `<app> <path>` |

- Errors: `Failed to open: {e}`, `Failed to open with {app}: {e}`. On Windows the
  path reaches `cmd` as a plain argument, not through `cmd_quote`.
- `lib.rs:get_extension`: the text after the last dot; none for a name like `.bashrc`.

## A terminal in a folder (`lib.rs:open_in_terminal`)

`Not a directory: {path}` is checked first.

- macOS: `open -a iTerm <path>` if `/Applications/iTerm.app` exists, else `Terminal`.
- Windows: `cmd /C start cmd /K` with `cd /d` and the quoted path.
- Linux: the first of `x-terminal-emulator`, `gnome-terminal`, `konsole`, `xterm` that
  spawns; `gnome-terminal` gets `--working-directory`, the others start in the folder.
- Errors: `Failed to open terminal: {e}`, `No supported terminal emulator found`.

## A command in a terminal (`lib.rs:open_in_terminal_with_command`)

`command` is a shell fragment used as written (so `nvim -R` works); arguments are quoted.
No working directory is set and no path is checked.

- macOS runs AppleScript through `osascript -e`, choosing iTerm or Terminal as above.
  - iTerm: a new tab in the **current window**, then `write text`. It creates no window.
  - Terminal: `do script`.
  - `Failed to open iTerm: {e}` or `Failed to open Terminal: {e}` only when `osascript`
    itself does not start.
- Windows: `cmd /C start cmd /K` with the command and quoted arguments.
- Linux: the same terminal list, with `-- sh -c <line>` for `gnome-terminal` and
  `-e sh -c <line>` for the rest. `sh` is its own argument because these terminals exec
  the words they are given.

## Quoting

Two layers stack on macOS:
1. **Shell.** `lib.rs:shell_quote` wraps an argument in single quotes, writing `'` as
   `'\''`. `lib.rs:build_shell_command` joins the command and the quoted arguments.
2. **AppleScript.** `lib.rs:applescript_escape` escapes `\` and then `"` over the whole
   finished line, which sits inside an AppleScript string literal.

The order is shell first. The other way round, AppleScript's backslashes would land
inside the shell quotes as literal characters.

- Linux has the shell layer only; Windows has `lib.rs:cmd_quote` (drop any `"`, wrap in `"`).
- Tests in `lib.rs`, built on Unix only, run the shell layer through a real `sh`, and on
  macOS the AppleScript layer through `osascript`.
