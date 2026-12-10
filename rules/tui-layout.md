---
title: tui-layout
sources:
  - crates/panex-tui/src/layout.rs
  - crates/panex-tui/src/input.rs
covers: >
  The tree of splits that arranges the panes, what splitting, closing and cycling panes do, and the size levels a pane is resized through.
max_lines: 50
generated: 2026-12-10
---

# Layout

## The tree (`layout.rs:LayoutNode`)

- A node is `Leaf { pane_id }` or `Split { direction, first, second, ratio }`.
- `Vertical` is left | right, `Horizontal` is top / bottom. `ratio` is the share of
  `first`; a new split has 0.5.
- `layout.rs:split_pane` turns a leaf into a split with the new pane second (right or
  below); `layout.rs:split_pane_on` with `Side::Before` puts it first.
- `layout.rs:remove_pane`: the sibling takes the parent's place, other ratios stay.
- `layout.rs:collect_leaf_ids` lists leaves in tree order, `first` before `second`.
- Depth and pane count have no limit.

## Pane operations

- Split (`input.rs:split_active_pane`): the new pane shows the active pane's folder with
  no selection or search, cursor on the first row. The active pane stays active. If the
  folder cannot be read the pane is added empty, with `Error: {e}`.
- Close (`input.rs:close_pane`): the last pane cannot be closed, with no message. After a
  close the first leaf becomes active. The card pane differs, see `tui-cards`.
- Cycle (`input.rs:cycle_pane`): next leaf in tree order, wrapping; no reverse.

## Size levels

- `layout.rs:ratio_for_level`: +1 is 0.625, 0 is 0.5, -1 is 0.375.
- `layout.rs:resize_axis` takes the pane's nearest ancestor split on one axis and gives
  the pane's side that ratio. It returns the panes sharing that boundary (not those
  behind a nearer split of the same axis), or `None` when there is no such split.
- `input.rs:resize_active_pane` moves the pane's width and height level by one, within
  -1 to +1. On each axis that has a split it applies the new level, even if unchanged,
  sets the level of every pane sharing the boundary to 0, then records this pane's.
- No split on either axis: `No split to resize — split first with | or _`.
- No level changed: `Pane already at its largest size` (or `smallest`).
- A sibling of a grown pane has level 0 but is drawn at 0.375: its first `-` changes
  nothing on that axis, and its first `+` goes straight to 0.625.
- Split and close do not reset levels. A pane at +1 whose split was closed, split again,
  grows on `+` and also reports that it is already at its largest size.
