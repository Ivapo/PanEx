---
title: core-config
sources:
  - crates/panex-core/src/config.rs
covers: >
  The shape of the config file, how it is loaded and saved, and how favorites and per-extension openers are looked up.
max_lines: 40
generated: 2026-12-10
---

# Config

`crates/panex-core/src/config.rs:PanexConfig`, stored at `~/.panex/config.toml`
(`config.rs:config_path`). Every table and key is optional.

```toml
[favorites]
paths = ["/home/me/projects", "~/notes"]
[open.tui]
".md" = "nvim"      # looked up by get_tui_app
[open.gui]
".md" = "Typora"    # looked up by get_gui_app
```

## Load and save

- `config.rs:load` never fails: no home folder, no file, an unreadable file, or any parse
  or type error gives the empty default, with no message.
- `config.rs:save` creates `~/.panex/` and writes the whole struct over the file.
  Comments and unknown keys are not kept.
- A save writes what is in memory. After a failed load that is the default plus the one
  change, and edits made to the file since the load are lost.
- Errors: `Failed to create config directory: {e}`, `Failed to serialize config: {e}`,
  `Failed to write config: {e}`.

## Favorites

- Paths compare after `config.rs:normalize_path`: a leading `~` becomes the home folder
  and trailing `/` are trimmed. Nothing else is resolved; case matters.
- `/` normalizes to the empty string, so adding the root stores `""`.
- `config.rs:add_favorite` appends if absent, `config.rs:remove_favorite` drops all; both save.
- `config.rs:toggle_favorite` returns true when it added. If the save fails, the list in
  memory has still changed.

## Openers

- `config.rs:get_tui_app` and `config.rs:get_gui_app` take an extension with or without
  its dot and look up `.ext`.
- The match is exact: case matters, and a key written without the dot never matches.
