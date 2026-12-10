---
title: tui-file-actions
sources:
  - crates/panex-tui/src/input.rs
covers: >
  What clipboard, paste, rename, delete, create and open do from the terminal program, and which panes are refreshed after each.
max_lines: 70
generated: 2026-12-10
---

# File actions

`crates/panex-tui/src/input.rs`; the operations are `panex-core`'s (see `core-fs`). All
run on the UI thread, with no progress and no cancel. "Focused" is the entry under the
cursor; the selection is `selected_paths`.

## Clipboard (`input.rs:copy_to_clipboard`)

- Takes the selected entries that are visible, in list order; with no selection, the
  focused entry.
- Replaces the clipboard, which is panex's own, not the system's: `Copied N item(s)` or
  `Cut N item(s)`. Cut entries look no different.
- If no selected entry is visible (filtered out, or gone) the result is
  `Copied 0 item(s)` and an empty clipboard.

## Paste (`input.rs:paste_clipboard`)

- The destination is the active pane's folder, never the focused folder.
- Each entry goes to `copy_entry`, or `move_entry` after a cut. Nothing is checked or
  asked first, so core's rules apply: a copy into the folder it came from is refused
  (`Paste errors: Cannot copy '{name}' onto itself`), a cut there is a successful no-op,
  and a same-named file elsewhere is replaced.
- Errors do not stop the rest: `Pasted N item(s)`, `Paste errors: …`, `Nothing to paste`.
- A cut clears the clipboard even if some moves failed; a copy stays.

## Rename (`input.rs:start_rename`, `input.rs:handle_rename`)

- The focused entry only, selection ignored. The field starts with its name.
- An empty name closes the dialog. An unchanged name fails as already existing.
- `Renamed to {name}`, or `Rename failed: {e}`.

## Delete (`input.rs:start_delete`, `input.rs:confirm_execute`)

- The whole selection, **including entries a search or the hidden filter is not
  showing**; with no selection, the focused entry.
- Asks `Move "name" to trash?` or `Move N items to trash?`, with Yes highlighted.
- Always the trash. `Deleted N item(s)` or `Delete errors: …`.

## Create (`input.rs:start_new_file`, `input.rs:start_new_folder`)

- In the active pane's folder. The field starts as `untitled.txt` or `New Folder`; empty
  closes the dialog.
- `Created {name}` or `Create failed: {e}` (`input.rs:report_creation`).
- The cursor does not move to the new entry.

## Open

- `Enter` on a folder navigates. `Enter` on a file, and `o` on a file or folder, call
  `input.rs:open_file_with_config`.
- If `[open.tui]` names a command for the extension it runs in a new terminal, else the
  OS default opens the path. `Open failed: {e}`: path gone, or launcher not started.
- A symlink to a folder is listed as a file, so `Enter` hands it to the opener.
- `t` opens a terminal in the pane's folder (`Terminal failed: {e}`).

## Which panes are re-read afterwards

| Action | Panes re-read |
|---|---|
| paste, delete (with or without errors) | all |
| rename | the pane it was started in |
| new file, new folder | the active pane |
| failed rename or create, open, terminal | none |

- A pane not re-read still shows the old name, or lacks the new entry.
- A pane whose folder no longer exists keeps its old list, and its `Error: …` replaces
  the action's message.
- Selections survive: paths deleted, moved or renamed stay in `selected_paths`. Until
  `Esc` or navigation, `d`, `y` and `x` act on that selection, not on the focused entry.
  A second `d` after deleting a selection asks about the items already gone.
