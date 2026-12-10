---
title: tui-mouse
sources:
  - crates/panex-tui/src/input.rs
covers: >
  What the mouse does: how an event is matched to a pane and a row, how a double click is recognised, and how the wheel scrolls.
max_lines: 50
generated: 2026-12-10
---

# Mouse

`input.rs:handle_mouse_event` acts on the wheel (in Normal and Search modes) and on a
left press (in Normal only). Movement, drags, releases, other buttons and modifiers are
ignored. Dialogs and help take no mouse input. A mouse event does not clear the status
message.

## Hit testing

`input.rs:pane_at` matches the pointer against the pane rectangles of the last frame,
borders included.

## Click (`input.rs:click_at`)

- The pane under the pointer becomes active.
- If the pointer's row is within the list rows, the entry there (scroll offset plus row)
  gets the cursor. Only the row is tested, so the side borders count.
- Title, column header and space below the last entry only activate the pane.
- The selection is not changed.
- For the card pane see `tui-cards`.

## Double click

- A second press on the same pane and entry index within 400 ms
  (`input.rs:completes_double_click`, `input.rs:DOUBLE_CLICK_WINDOW`) does what `Enter`
  does. The first press only moves the cursor.
- After a pair the memory is cleared, so a third press starts over.
- The memory holds pane and index only. Keys, and presses that hit no entry in a file
  pane, do not clear it: two presses at one index within the window pair even if a key
  changed the folder in between.

## Wheel (`input.rs:scroll_pane_at`)

- Scrolls the pane under the pointer, active or not, without activating it.
- 3 rows per event; the offset stays between 0 and entries minus list height.
- The cursor moves only as far as needed to stay on screen. A pane with no focused row
  gets none.
- In the card pane one event is one card.
