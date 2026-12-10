---
title: tui-keys
sources:
  - crates/panex-tui/src/input.rs
covers: >
  The modes the keyboard can be in and the key table of each one.
max_lines: 100
generated: 2026-12-10
---

# Keys

`input.rs:handle_key_event` clears the status message, then dispatches on the mode.

## What arrives

- crossterm reports a shifted letter as the capital (`J` with Shift), so the `Shift+j`
  and `Shift+k` arms never match a real keypress. `Shift+↓` and `Shift+↑` do.
- Only `q`, `+`, `=`, `-` and `f` require Ctrl to be up. Elsewhere Ctrl is not looked
  at: `Ctrl+d` acts as `d`, `Ctrl+x` as `x`, and so on.

## Normal (`input.rs:handle_normal`)

With the card pane active, see `tui-cards`.

| Key | Action |
|---|---|
| `q` | quit |
| `↑` `k`, `↓` `j` | move the cursor, wrapping |
| `Shift+↑`, `Shift+↓` | move (stopping at the ends), then toggle the row landed on |
| `PgUp`, `PgDn` | move one list height, stopping at the ends |
| `g`, `G` | first row, last row |
| `Enter` | enter the folder, or open the file |
| `Backspace` | parent folder, cursor on its first row |
| `Home`, `~` | home folder |
| `F5` | re-read the active pane |
| `\|`, `_` | split left/right, top/bottom |
| `W`, `Tab` | close pane, next pane |
| `O` | card pane (bound only with oko) |
| `+` `=`, `-` | grow, shrink pane |
| `y` `Ctrl+c`, `x` | copy, cut |
| `p`, `Ctrl+v` | paste |
| `r` `F2`, `d` `Delete` | rename, delete to trash |
| `n`, `N` | new file, new folder |
| `o`, `t` | open the focused entry, terminal in the pane's folder |
| `Ctrl+a`, `Esc` | select all visible, clear selection (not the search filter) |
| `/`, `Ctrl+f` | search |
| `s`, `S` | next sort field, reverse direction (all panes) |
| `.` | show or hide dotfiles (all panes) |
| `e` | favorites list, or Go to path when there are none |
| `f` | add or remove the pane's folder as a favorite |
| `?` | help |

- Selecting with Shift does not toggle the row the cursor starts on; at either end each
  further press flips the same row. No key toggles just the focused row.
- `f` reports `★ Added to favorites`, `☆ Removed from favorites`, `Favorite error: {e}`.

## Help (`input.rs:handle_help`)

`Esc`, `Enter`, `q` or `?` closes it.

## Search (`input.rs:handle_search`)

Tied to the pane it started in. Starting again continues the existing query.

- A character is appended, `Backspace` removes one; each refilters. Ctrl is not looked
  at, so `Ctrl+c` types `c`.
- `Enter` or `↓` leaves search **with the filter still applied**.
- `Esc` clears the query and leaves.

## Rename and prompts (`input.rs:handle_rename`, `input.rs:handle_prompt`)

- `Enter` acts, `Esc` cancels; `Backspace`, `←`, `→` and typing edit the line.
- The cursor is a byte offset moved by one. A non-ASCII character leaves it inside a
  character, and the program panics: on typing one, or on `←` or `Backspace` over one
  already in the field.

## Confirm (`input.rs:handle_confirm`)

`←` `→` `h` `l` swap Yes and No; `Enter` takes the highlighted one; `y` is yes; `n` or
`Esc` is no.

## Go to path (`input.rs:handle_path_edit`)

The line starts as the pane's folder; the byte-cursor panic above applies here too.

- `Enter`: expand a leading `~`, navigate, close. A relative path resolves against the
  directory panex was started in, not the pane's.
- `Backspace` at the end of two or more characters removes the last path segment, and
  does nothing if there is no `/`. Elsewhere it removes one character.
- `Tab` completes the last segment (`input.rs:compute_completions`): case-insensitive
  prefix, files and dot entries included, folders get `/`. Further `Tab` / `Shift+Tab`
  cycle that same list until the line is edited or the cursor moved. A line with no `/`
  completes nothing, except `~`.

## Favorites list (`input.rs:handle_favorites_list`)

`↑` `↓` `k` `j` wrap; `Enter` navigates; `e` or `/` goes to Go to path; `Esc` closes;
`d` removes the entry (`Removed favorite: {path}`, `Error: {e}`), closing after the last.
