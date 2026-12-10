---
title: tui-paste
sources:
  - crates/panex-tui/src/input.rs
covers: >
  The terminal program's clipboard and paste: what copy, cut and paste take and do, the status line after a paste, and what stays on the clipboard.
max_lines: 80
generated: 2026-12-10
---

# Clipboard and paste

`crates/panex-tui/src/input.rs`; the operation is `panex-core`'s `paste_entry` (see
`core-paste`). It runs on the UI thread, with no progress and no cancel.

## Clipboard (`input.rs:copy_to_clipboard`)

- `y` or `Ctrl+c` copies, `x` cuts.
- Takes the selected entries that are visible, in list order; with no selection, the
  focused entry.
- Replaces the clipboard, which is panex's own, not the system's: `Copied N item(s)` or
  `Cut N item(s)`. Cut entries look no different.
- If no selected entry is visible (filtered out, or gone) the result is
  `Copied 0 item(s)` and an empty clipboard.

## Paste (`input.rs:paste_clipboard`)

- `p` or `Ctrl+v`. With nothing on the clipboard: `Nothing to paste`.
- The destination is the active pane's folder, never the focused folder.
- Each entry, in clipboard order, goes to `paste_entry` with `OnClash::Refuse`. Nothing
  is asked, and one item's failure does not stop the rest.
- So a copy into its own folder lands as `name (2)` beside it; a cut there stays where it
  is; a folder pasted into itself or below it is refused; and a name taken in the
  destination is skipped, never replaced or merged.
- Every pane is re-read afterwards, with or without errors (`tui-file-actions`). The
  cursor does not move to a pasted entry.

## Status (`input.rs:paste_status`)

One item:

| Outcome | Status |
|---|---|
| placed under its own name | `Pasted 1 item(s)` |
| a copy into its own folder | `Pasted as {new name}` |
| a cut into its own folder | `Already here: {name}` |
| the name is taken | `Skipped {name}: the name is taken here` |
| an error | `Paste errors: {error}` |

Several items: parts joined with `; `, each only when its count is not zero:
`Pasted {n} item(s)` (placed and renamed together), with ` ({k} under a new name)`
attached, then `{m} already here`, `{s} skipped: name taken`, `errors: {e1}, {e2}`.
For example `Pasted 2 item(s); 1 skipped: name taken`.

- An empty clipboard (`Copied 0 item(s)`) pastes as `Pasted 0 item(s)`.
- Errors are core's strings, verbatim. A cut whose rename failed and whose copy fallback
  failed speaks in copy's words.
- A result core adds later and this code does not know counts as an error,
  `Unexpected paste result: …`, and its entry is kept.

## The clipboard afterwards

- After a copy: unchanged.
- After a cut: the entries that moved leave it; those already here, skipped or failed
  stay, still as a cut, so they can be pasted elsewhere. Emptied, it is none.
