---
title: tui-cards
sources:
  - crates/panex-tui/src/ui.rs
  - crates/panex-tui/src/input.rs
  - crates/panex-tui/src/app.rs
  - crates/panex-tui/src/oko.rs
covers: >
  The card pane: the contract with the oko stream, how cards are drawn, and how selection, scrolling, keys and clicks behave in it.
max_lines: 100
generated: 2026-12-10
---

# Card pane

## Finding oko (`oko.rs:is_available`)

`oko --version` must exit 0 within 300 ms. It is asked once per run. Otherwise `O` is
unbound and not listed in help.

## Stream (`oko.rs:Stream`)

- `oko --follow` with no stdin, read on its own thread; dropping the stream kills the
  child.
- The first non-blank line is a JSON header with `schema`. Only `1` is drawn; another
  gives `oko speaks stream schema N; this build draws 1`.
- Each later non-blank line is a whole snapshot, `{"rows":[…]}`. Blank lines are
  keepalives. Unknown keys are ignored.
- A row (`oko.rs:Row`) needs `session_id` and `tab`; `name`, `path`, `status`, `age`,
  `job`, `file` may be null or absent.
- No readable header, or end of stream: the last stderr line, else `oko stopped`. A bad
  snapshot line: `unreadable line from oko: {e}`. A lost stream is not restarted.
- `app.rs:pump_oko` applies snapshots in the event loop; one equal to what is shown
  changes nothing.

## Opening and closing (`input.rs:toggle_oko_pane`)

- `O` opens the pane left of the active one and makes it active. There is at most one,
  and `O` from any pane closes it.
- It carries the folder of the pane it was opened from, never drawn, so a split of it
  gives a file pane there.
- If `oko` cannot be started the pane shows `could not start oko: {e}`.
- Closing it (`O` or `W`) returns to the pane that was active when it opened, else the
  first leaf. As the only pane it becomes a file pane at home (`input.rs:close_pane`).
- The selected session id is kept across closing and reopening.

## Drawing (`ui.rs:render_oko_pane`)

- A box titled `Oko`, a `Tabs` header, then cards, or one line: `connecting to oko…`,
  `no tabs to show`, or the loss message in red.
- Columns are body width / 60, at least 1. Only whole cards are drawn.
- One column (`ui.rs:render_oko_card_stacked`): the name with `⌘ tab` at the right, then
  path and activity indented 3, with a `┈` rule between cards.
- More (`ui.rs:render_oko_card_boxed`): 4-row boxes titled with tab and name.
- A missing name is `—`. Home in a path is `~` (`ui.rs:abbreviate`); long paths are cut
  from the left.
- The selection is marked only while the pane is active: a highlighted name line when
  stacked, an amber border and title when boxed.
- A scroll thumb counts in cards. The status bar of an active card pane says ` N tabs`,
  ` connecting` or ` no stream`.

## Activity line (`ui.rs:activity_line`)

| The row has | The line shows |
|---|---|
| `status` | `✻ claude`, a glyph and the status |
| a `job` in `ui.rs:job_ident` | its mark and name (`≈ hx`, `❯ zsh`, one markdown viewer), then `file` in white |
| another `job` | the job name |
| neither | nothing |

- `age` is right-aligned. Marks are orange, purple, magenta, lime; the word is grey.
- `ui.rs:status_style`: `ready` ● green, `working` ◐ teal, `waiting` ▲ amber, `stale` ○
  grey, `background` ◔ blue, anything else `·` grey.
- A narrow line drops mark and word together. A long file or job name is cut only to the
  full line width, so it removes the mark and pushes `age` off the card.

## Selection and scroll

- The selection is a session id. A new snapshot keeps it if present, else takes the
  first row. It does not scroll the view to it.
- A page (`ui.rs:oko_capacity`) is `1 + (rows - 3) / 4` stacked, `(rows / 4) * columns`
  boxed. The offset counts cards and is clamped to cards minus page at every draw.
- Boxed cards are drawn from the offset rounded down to a column multiple. So when the
  cards beyond one page are not a multiple of the columns, the last ones can be
  selected but never scrolled into view.

## Keys (`input.rs:handle_oko_keys`)

- `↑` `k`, `↓` `j` move the selection, wrapping, and scroll to it.
- `Enter` runs `oko --activate <id>` (`Jump failed: {line}`), using the stored id even
  while no cards are shown.
- `r` opens `Rename Tab`, filled with the card's name. `Enter` runs
  `oko --set-name <id> <name>`, with no name when the line is empty, which clears it.
  Pressing `Enter` unchanged sets the shown text as the name.
- Rename reports `Renamed tab to {name}`, `Tab name cleared` or `Rename failed: {e}`.
- Both commands run on the UI thread with no time limit (`oko.rs:run_command`).
- `q`, `O`, `W`, `|`, `_`, `+`, `=`, `-`, `?`, `Tab` work as elsewhere
  (`input.rs:acts_on_panes`); every other key is ignored.

## Mouse (`input.rs:click_card_at`, `input.rs:scroll_cards`)

- A click on a card selects it; a second at the same card position within 400 ms jumps.
  A click off every card cancels the pending pair.
- The wheel moves one card per event and drags the selection only when it would leave
  the page. With several columns not every event changes what is drawn.
