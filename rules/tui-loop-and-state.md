---
title: tui-loop-and-state
sources:
  - crates/panex-tui/src/main.rs
  - crates/panex-tui/src/app.rs
  - crates/panex-tui/src/sort.rs
covers: >
  How the terminal program starts, how its event loop runs, what state App holds, and the rules by which a pane's list is refreshed, sorted and filtered.
max_lines: 80
generated: 2026-12-10
---

# Loop and state

## Startup (`main.rs:main`)

- Only the first argument is read (`main.rs:parse_args`): `-h`, `-H`, `--help` and `-V`,
  `-v`, `--version` print and exit 0; anything else is an error, exit 2. This happens
  before the terminal is touched.
- Then: panic hook, raw mode, alternate screen, mouse capture, `app.rs:new`.
- `App::new` lists the current directory (home if there is none), loads the config and
  probes for `oko`. If the home folder or the listing fails, the terminal is restored,
  `Failed to initialize: {e}` is printed, exit 1.
- The panic hook restores the terminal (`main.rs:restore_terminal`), then runs the
  default hook. An I/O error from `poll`, `read` or `draw` returns from `main` without
  restoring.

## Event loop (`main.rs:main`)

- It blocks until input, until the status message is 3 s old, or for 60 s; at most
  150 ms while a card pane is open.
- All pending events are handled before one redraw. A frame is drawn only after a key, a
  resize, a mouse event that changed something, new card data or an expired message.
- Key events are passed on whatever their kind. On Windows crossterm reports releases
  too, so there a key is handled on press and again on release.
- Handlers run on this thread; the screen and input wait until they return.

## State (`app.rs:App`)

- Per pane (`app.rs:PaneState`): `current_path`, visible `entries`, `selected_paths`,
  `focus_index` (-1 is none), `search_query`, `table_state` (cursor and scroll),
  `width_level`, `height_level`.
- Per app: layout tree, `active_pane_id`, `show_hidden`, `sort_field`, `sort_direction`
  (the last three shared by all panes), one file clipboard, unfiltered listings by pane
  (`raw_entries_map`), the last frame's pane rectangles, mode (`app.rs:AppMode`), status
  message with its time, config, last click, and the `oko_*` card fields.
- Pane ids are `pane-N` from a counter, never reused (`app.rs:next_pane_id`).
- Start: one pane, hidden files off, sorted by name ascending.

## Refresh and filter

Nothing watches the filesystem. A pane's list changes only through these:

| Function | Reads disk | Search query | Cursor | Selection |
|---|---|---|---|---|
| `app.rs:navigate_to` | yes | cleared | first row | cleared |
| `app.rs:refresh_pane` | yes | kept | same index | kept |
| `app.rs:refilter_pane` | no | kept | first row | kept |

- `navigate_to` stores the path as given. On success it clears the status message; on
  failure it sets `Error: {e}` and leaves the pane as it was.
- `refresh_pane` keeps the cursor's index, pulled back if past the end: the cursor stays
  on a position, not on a file. A pane whose list had become empty (`focus_index` -1)
  keeps no focused row after entries appear. On failure it sets `Error: {e}` and the
  old list stays.
- `refresh_pane` and `refilter_pane` never drop from `selected_paths` what is gone or
  filtered out.

## Sort and filter (`sort.rs:apply_sort_and_filter`)

- Drop names starting with `.` unless hidden files are on, keep names containing the
  query (case-insensitive), then sort.
- `sort.rs:sort_entries`: folders before files in both directions. `sort.rs:cycle` goes
  Name, Extension, Size, Modified.
- Name and extension compare lowercased. Extension is the text after the last dot (so
  `.bashrc` has `bashrc`), ties by name. Size and Modified ties keep listing order.
