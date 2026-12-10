---
title: tui-render
sources:
  - crates/panex-tui/src/ui.rs
covers: >
  How the screen outside the card pane is drawn: file panes, their column header and scroll thumb, the status bar, the dialogs and the help overlay.
max_lines: 90
generated: 2026-12-10
---

# Rendering outside the card pane

`ui.rs:draw` puts the layout in all rows but the last, the status bar in the last, then
the mode's dialog over them.

## Splits (`ui.rs:render_layout_node`)

`first` gets `ratio * 100` percent, truncated, and `second` the rest: a 0.625 split draws
as 62/38, a 0.375 split as 37/63.

## File pane (`ui.rs:render_pane`)

- A box, green border when active, dark grey otherwise.
- Title: the path, cut from the left with `…` to the width less 4. A favorite gets `★ `
  in front, not counted in that width, so a long favorite path loses its end.
- While searching, that pane's title is `🔍 query`. Outside search mode nothing shows
  that a filter is applied.
- Inside: the column header, then the list. Under 2 inner rows neither is drawn.

## Column header (`ui.rs:render_column_header`)

`Name │ Ext │ Size │ Modified`, the sort field cyan and bold with `▲` or `▼`. It is one
line of text, not laid out on the list's columns, so labels and columns do not line up.

## List (`ui.rs:render_file_list`)

- No entries, including no search match: `(empty)`.
- Columns: name (at least 10), extension 6, size 8, date 12, one space between.
- Icons are Nerd Font glyphs: U+F07B folder (amber), U+F016 file (grey).
- Folders: name blue and bold, no extension, size `—`.
- Backgrounds: the cursor row is dark grey, in the active pane only; selected rows are
  blue in any pane; a selected cursor row is blue with a bold name.
- The list scrolls to keep the cursor row visible.
- Size (`ui.rs:format_size`): steps of 1024, `B` to `TB`, one decimal above bytes.
- Date (`ui.rs:format_date`): `DD/MM/YY` computed in UTC; a zero time shows `—`.

## Scroll thumb (`ui.rs:render_scroll_thumb`)

`▐` over the right border beside the list, only when entries exceed rows. Its length is
proportional to the visible share (at least 1) and fixed while scrolling; it sits flush
at the top and at the bottom.

## Status bar (`ui.rs:render_status_bar`)

- Left: the status message in yellow, else ` N items` (visible entries of the active
  pane; for the card pane see `tui-cards`). Then the mode's hint.
- Right: the ` panex ` brand in its own column, which a long message cannot overwrite.

| Mode | Hint |
|---|---|
| Normal | `?:help  q:quit` |
| Help | `Esc/q/?:close` |
| Search | `Esc:cancel  Enter:confirm` |
| Rename | `Esc:cancel  Enter:rename` |
| Confirm | `←→:select  Enter:confirm  y/n  Esc:cancel` |
| Prompt (also Rename Tab) | `Esc:cancel  Enter:create` |
| Go to path | `Tab:complete  Bksp:up dir  Enter:go  Esc:cancel` |
| Favorites | `↑↓:select  Enter:go  e:edit path  d:remove  Esc:cancel` |

## Dialogs

| Dialog | Title | Width × height |
|---|---|---|
| Confirm (`ui.rs:render_confirm_dialog`) | the action's | 50% × 7 |
| Prompt, Rename (`ui.rs:render_prompt_dialog`) | the prompt's, or `Rename` | 60% × 7 |
| Go to path (same) | `Go to path`, with `(i/n)` while completing | 60% × 7 |
| Favorites (`ui.rs:render_favorites_dialog`) | `★ Favorites (e:edit path)` | 60% × count + 4 |

- Confirm shows the message over `Yes` (green when chosen) and `No` (red). Prompts show
  `> ` and the text with a block cursor.
- Text neither wraps nor scrolls; what exceeds the width is cut.
- The text is split at the cursor by bytes: a cursor inside, or just before, a
  non-ASCII character panics.
- Favorites is at most the screen height less 4 and does not scroll: entries past the box
  are not drawn, even the selected one.
- The 7-row dialogs are not shrunk to fit: on a terminal under 7 rows, opening one
  panics.

## Help (`ui.rs:render_help_dialog`)

- `Keyboard Shortcuts`, up to 74 wide, two columns: Navigation, Panes, Selection; then
  Files, View, Mouse, Other. `O` is listed only with a usable oko.
- It does not scroll and needs 27 terminal rows to show everything. At 24 rows the
  `Other` section (`?`, `q`) and Selection keys are cut off.
