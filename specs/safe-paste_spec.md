---
id: px-001
title: safe-paste
note: >
  Paste never destroys what it touches: a copy into its own folder gets a new name, a folder is never pasted inside itself, and a same-named entry elsewhere is not silently replaced or merged.
status: accepted
last_updated: 2026-12-10

phases:
  - name: "Phase 1 — core refuses a copy onto the source itself"
    reviewed: 2026-12-10
    shipped: 2026-12-10
    cut: null
    by: null
  - name: "Phase 2 — paste_entry: a new name in its own folder, nothing inside itself, a clash skipped"
    reviewed: 2026-12-10
    shipped: 2026-12-10
    cut: null
    by: null
  - name: "Phase 3 — the clash question: keep both, replace into the trash, or skip"
    reviewed: 2026-12-10
    shipped: null
    cut: null
    by: null

extends: null
supersedes: null
superseded_by: null
related: []
reference: null
---

# Safe paste

## 1. Goal

Paste in panex (`y` or `x`, then `p`) must never lose data. Today it can, in three
ways, all read from the code and recorded in `rules/core-fs.md` and
`rules/tui-file-actions.md`:

- **(a) A copy pasted into the folder it came from empties it.** `report.txt` becomes
  0 bytes and the status line says `Pasted 1 item(s)`. For a folder, every file inside
  is emptied, including files reached through symlinks that point outside it.
- **(b) A folder pasted into itself**, or into a folder inside it, nests copies of
  itself until a filesystem call fails. What was made stays.
- **(c) A same-named entry in another folder is replaced**, file over file, and a
  folder is merged into a same-named folder, without asking. Nothing goes to the
  trash.

The cause is in `panex-core`: `crates/panex-core/src/lib.rs:copy_entry` and
`crates/panex-core/src/lib.rs:move_entry` check nothing about the destination, and the
terminal program's `crates/panex-tui/src/input.rs:paste_clipboard` calls them directly.

**The observable** (CLAUDE.md): in a terminal, panex shows folders side by side in
panes, and a file copied, moved, renamed or deleted in one pane shows correctly in
every pane. A paste that empties a file shows *a 0-byte file* in every pane, which is
correct about the disk and wrong about what the user did. This spec makes the paste
itself correct; every pane already re-reads after a paste, and that stays (§2.11).

The end state, as a session in two panes both showing `~/notes`:

```
y on report.txt, p          → both panes list report.txt and "report (2).txt",
                              same size; status: Pasted as report (2).txt
x on report.txt, p          → nothing changes; status: Already here: report.txt;
                              the cut stays on the clipboard
y on folder drafts, enter drafts, p
                            → nothing changes; status:
                              Paste errors: Cannot paste 'drafts' inside itself
y on report.txt in ~/old, Tab to ~/notes (which has its own report.txt), p
                            → Phase 2: nothing changes; status:
                              Skipped report.txt: the name is taken here
                            → Phase 3: a dialog asks Keep both / Replace / Skip
                              (OQ-1, decided)
```

### 1.1 Non-goals

px-001 covers (a), (b) and (c), and nothing else from the paste code. Explicitly out:

- Progress, cancel, or moving copies off the UI thread.
- The destination being the active pane's folder rather than the focused folder.
- Stale `selected_paths` after a paste, and the clipboard taking only visible entries.
- Rename, delete, create, open: their behaviour is unchanged.
- How copy treats symlinks in general: a link is still copied as its target's content
  (`crates/panex-core/src/lib.rs:copy_dir_recursive` follows links). §2.9 covers links
  only where (a), (b) or (c) reach them.
- **Symlink cycles inside a copied folder** (a link inside `F` pointing at `F` or an
  ancestor). The recursive copy follows them and nests until a filesystem call fails.
  This is (b)'s symptom with a different cause; it is OQ-6, not this spec.
- Rolling back a copy that failed part way. Today nothing is rolled back; that stays.
  What px-001 guarantees is that a failure never leaves an *existing* entry changed.
- Races with other programs writing the same folder between the check and the write.
  §2.7 narrows the window where it is free to; it does not close it.
- Merging folders. No option in this spec merges (§2.7).
- Any change under `src-tauri/`, `src/` or `site/`. The GUI is frozen; §2.12 states
  what changes *for* it through the shared core.

### 1.2 Terms

- **Own folder**: the destination folder is the folder the source is in.
  `canonicalize(parent(source)) == canonicalize(dest_dir)`. The source itself is not
  resolved, so a link pasted into its own folder is in its own folder.
- **Inside itself**: the source is a folder (after following links, as copy does) and
  `canonicalize(dest_dir)` starts with `canonicalize(source)`, compared per path
  component (`Path::starts_with`), equality included.
- **Clash**: the destination is not the own folder, and `dest_dir/name` is taken.
  *Taken* means `symlink_metadata` succeeds, so a dangling link takes a name, and on a
  case-insensitive volume `Report.txt` takes `report.txt`.
- **The same entry**: two paths that reach the same file or folder after following
  links. On Unix, equal `(dev, ino)` from `fs::metadata`; elsewhere, equal
  `fs::canonicalize`. If either call fails on either path, as on a dangling link, the
  two are not the same entry: the answer is no, never an error.

## 2. Design

### 2.1 The facts this rests on

Checked on 2026-12-10 on macOS (APFS, case-insensitive) with a throwaway program in a
temporary folder, against `std` and not against panex:

| # | Call | Result |
|---|---|---|
| F1 | `fs::copy(x, x)` | `Ok(0)`; `x` is now 0 bytes |
| F2 | `fs::copy(x, alias/x)`, `alias` a symlink to x's folder | `Ok(0)`; `x` is 0 bytes |
| F3 | `fs::copy(x, d/x)`, `d/x` a hard link to `x` | `Ok(0)`; `x` is 0 bytes |
| F4 | `fs::copy(x, e/x)`, `e/x` a dangling link to `outside` | `Ok(5)`; `outside` is created. `e/x.exists()` is false, `symlink_metadata` is Ok |
| F5 | `fs::rename(x, x)` | `Ok`; nothing changes |
| F6 | `fs::rename(y, f/y)`, `f/y` an existing file | `Ok`; `f/y`'s old content is gone |
| F7 | `symlink_metadata(dir/X.TXT)` with `x.txt` present | Ok (case-insensitive volume) |
| F8 | `(dev, ino)` of `x` and `alias/x` | equal |
| F9 | `fs::create_dir` on an existing folder | `Err(AlreadyExists)` |
| F10 | `Path::new("/a/bc").starts_with("/a/b")` | false (per component) |
| F11 | `std::env::temp_dir()` | under `/var`, which canonicalizes to `/private/var` |
| F12 | `rename(A/F, B/F)`, `A/F` a folder, `B/F` a symlink to `A/F` | `Err(ENOTDIR)`; nothing changes |
| F13 | `rename(A/x, B/x)`, `B/x` a hard link of `A/x` | `Ok`; both names remain |
| F14 | `rename(N, name)`, `N` a folder, `name` an empty folder | `Ok`; the empty folder is gone, replaced |
| F15 | `rename(N, name)`: a folder onto a folder that is not empty; a file onto a folder; a folder onto a file | `ENOTEMPTY`, `EISDIR`, `ENOTDIR`; nothing changes |

F12 and F13 were added in review round 1, on the same day and volume, by calling
`rename(2)` directly, which is what `std::fs::rename` calls on Unix. F14 and F15 were
added in review round 1 of Phase 3, on the same day and volume, through Python's
`os.rename`, which calls `rename(2)`.

F2, F3 and F4 are why "own folder" and "the same entry" are not a string comparison:
a pane can reach a folder through a symlink (F11 makes every test do so on macOS),
and a hard link or a link at the destination reaches the source from another folder.
F4 is also why "taken" uses `symlink_metadata` and not `exists()`, which today's
`copy_entry` uses for the source.

### 2.2 Where each guard lives (decision, recorded)

**Two layers, one rule each.**

1. **The existing public functions only gain refusals.**
   `crates/panex-core/src/lib.rs:copy_entry` and
   `crates/panex-core/src/lib.rs:move_entry` keep their signatures
   (`(source: &str, dest_dir: &str) -> Result<String, String>`) and their meaning:
   place the source under its own name in `dest_dir`. They start refusing what can
   only destroy data: a destination that is the source (Phase 1), a folder inside
   itself (Phase 2), and a clash (Phase 2, OQ-2). They never start doing something
   new, such as inventing a name.
2. **The paste policy lives in one new core function**, `paste_entry` (Phase 2), which
   both front ends could call. It decides own folder, inside itself and clash, and
   returns what it did, so the caller can say so. The TUI calls it and nothing else.

Why core and not the TUI: (a) and (b) are wrong for every caller; no caller wants a
truncated source or a nested copy. A guard in the TUI alone would leave the GUI and any
future caller exposed, and would duplicate path-identity logic that belongs beside the
file operations. Why not change `copy_entry` to make the new name itself: the GUI's
same-folder flow (`src/main.ts:handleSameDirPaste`) and its keep-both flow
(`src/main.ts:handleDrop`) rename the result after calling `copy_entry`; a `copy_entry`
that invented a name would make those renames act on the source (§2.12). A refusal
turns a silent loss into an error alert; a new behaviour turns it into a different
silent surprise.

**No public signature changes.** Additions only: `paste_entry`, `PasteKind`, `OnClash`,
`Pasted` (Phase 2), and `paste_entry_with` plus new enum variants (Phase 3). `OnClash`
and `Pasted` are `#[non_exhaustive]` from Phase 2, so Phase 3's variants are not a
breaking change to a published version. `cargo check --workspace` is a gate of every
phase.

**Every change to what the existing functions accept lands by Phase 2** (decision,
recorded, 2026-12-10). OQ-3 puts the one release after Phase 2, so the refusals of
Phases 1 and 2, the clash refusal included, ship together in core 0.5.0, and Phase 3
adds API only (§2.14).

### 2.3 A destination that is the source: (a) (decision, recorded)

`copy_entry` computes `dest_path = dest_dir/name`. If `dest_path` is taken and is the
same entry as the source (§1.2), it returns
`Err("Cannot copy '{name}' onto itself")` before any write. That covers the own folder
spelled any way (F1, F2) and a hard link or a link to the source sitting in another
folder (F3, and a link at `dest_path` pointing at the source).

`move_entry` into the source's own folder (§1.2) returns `Ok(dest_path)` without
calling `fs::rename` or the copy fallback. Today the same result comes from
`fs::rename` doing nothing (F5); making it explicit removes the path where a failing
rename falls through to `copy_entry` onto the source and then deletes it. The no-op is
for the own folder only: a hard link of the source, or a link to it, in *another*
folder is a clash, which `move_entry` refuses from Phase 2 (§2.7). Until then those
cases keep today's behaviour: onto a hard link, `fs::rename` succeeds and changes
nothing (F13); onto a link to a source file, it replaces the link (F6).

The copy refusal also closes one loss in `move_entry`: a folder `A/F` moved into `B`
where `B/F` is a link to `A/F`. The rename fails (F12), the fallback calls
`copy_entry`, which today copies `A/F` onto itself through the link, emptying every
file, and then `move_entry` removes `A/F`. From Phase 1, `copy_entry` refuses, and
`move_entry` returns that error with `A/F` intact. The message says "copy" for a
move; that stays.

*CORRECTED 2026-12-10, review round 1 of Phase 2:* "that stays" holds until Phase 2.
From Phase 2, `B/F` here is a clash, refused before the rename with
`'F' already exists in {dest_dir}`, and a move no longer reaches the copy's
"onto itself" message. `A/F` is still intact. Phase 2's scope names the test this
changes.

This is the whole of Phase 1, and it is the smallest change after which (a) cannot
lose data.

**What the TUI shows after Phase 1 alone** (decision, recorded). The TUI is not
changed, so `crates/panex-tui/src/input.rs:paste_clipboard` reports every core error
as `Paste errors: {errors joined with ", "}`, and a paste with no error as
`Pasted {n} item(s)`:

- A copy pasted into its own folder: `Paste errors: Cannot copy 'report.txt' onto
  itself`. The file is unchanged, and the copy stays on the clipboard.
- Several items, some refused: `Paste errors: …` lists the refusals only; the items
  that pasted are not counted. Today's format; §2.10's counts come with Phase 2.
- A cut pasted into its own folder: `Pasted 1 item(s)`, and the clipboard is
  cleared, both as today. §2.5's `Already here` comes with Phase 2.

No TUI test gates these texts in Phase 1, because a TUI test needs `App::new()`,
which reads the real config (§2.13), and the test constructor comes with Phase 2.
What Phase 1 gates is the exact core string; the TUI's wrapping is today's code,
unchanged; and Phase 2's TUI gates test the paste end to end.

### 2.4 A copy into its own folder: the new name (decision, recorded)

Decided by the owner: a copy pasted into its own folder makes a copy under a new name
and never touches the source. The name:

| Source | First free name | Then |
|---|---|---|
| `notes` (file, no extension) | `notes (2)` | `notes (3)`, … |
| `report.txt` | `report (2).txt` | `report (3).txt`, … |
| `archive.tar.gz` | `archive.tar (2).gz` | the last extension only |
| `.zshrc` (dotfile) | `.zshrc (2)` | the leading dot is not an extension |
| `.config.json` | `.config (2).json` | |
| `drafts` (folder) | `drafts (2)` | |
| `v1.2` (folder) | `v1.2 (2)` | a folder's name is never split |
| `report (2).txt` | `report (2) (2).txt` | an existing ` (N)` is not parsed |

- The split is `Path::file_stem` and `Path::extension`, which work on `OsStr` and
  already treat a leading dot as part of the stem. It applies when what will be
  created is a file; a source that is a folder, after following links, is never
  split.
- `(N)` starts at 2 and counts up while the candidate is taken (§1.2, so case and
  dangling links count). It gives up at 9999 with
  `Err("No free name for '{name}' in {dest_dir}")`.
- **Why `(2)` and not Finder's `copy`:** the GUI already names its keep-both copies
  this way (`src/main.ts:generateUniqueName`), and one product should not name the
  same thing two ways. Why not parse an existing `(N)`: it is a guess about what the
  user meant by a name they chose, and the GUI does not do it either. The GUI splits
  folders' names too; this spec does not, because a folder has no extension.
- A link copied into its own folder is copied as its target, as everywhere else in
  copy (§1.1): `L (2)` is a regular file or folder.

### 2.5 A cut into its own folder (decision, recorded)

Nothing changes on disk. `paste_entry` returns `Pasted::AlreadyHere` without calling
`fs::rename`. The TUI's status for one item is `Already here: {name}`, and for several
it counts them (§2.10). **The cut stays on the clipboard**, because nothing moved: the
user can go to another folder and paste it there. Today a cut always clears the
clipboard (`crates/panex-tui/src/input.rs:paste_clipboard`); from Phase 2 a cut
removes from the clipboard only the entries that moved.

### 2.6 A folder inside itself: (b) (decision, recorded)

Before any write, if the source is inside-itself relative to `dest_dir` (§1.2), the
paste is refused: `Err("Cannot paste '{name}' inside itself")`. The same check is added
to `copy_entry` and `move_entry` in Phase 2, so the GUI is covered too.

For a move, the check is on the source as named, not followed: moving a link into a
folder its target contains renames the link, which nests nothing, and is allowed. If
that rename fails and `move_entry` falls back to a copy, the copy follows the link and
its own check refuses.

The comparison is per path component (F10), so pasting `notes` into `notes-old` is
not refused.

### 2.7 A clash in another folder: (c) (decision, recorded: B, by the owner, 2026-12-10)

**Decided by the owner (OQ-1): B.** One question per paste: Keep both (the default),
Replace with the old entry going to the trash, or Skip. Never a silent replace, never
a merge. Phase 2 refuses every clash, which is A, until Phase 3 adds the question.

**And the primitives refuse a clash too (OQ-2, decided by the owner).** From Phase 2,
`copy_entry` and `move_entry` return `Err("'{name}' already exists in {dest_dir}")`
when `dest_dir/name` is taken (§1.2) and is not the source in its own folder, before
any write. `move_entry` checks before `fs::rename`, because a rename replaces a file
silently (F6). What this changes for the GUI is §2.12.

What is taken (§1.2) is never written over in place, and no option merges folders.
The options the owner chose from, for files and folders alike:

| Option | What paste does on a clash | Cost |
|---|---|---|
| **A. Refuse** | Skip the item, say so; the rest paste | No new UI. Replacing a file means deleting it first, by hand |
| **B. Ask once per paste** (recommended; chosen) | One dialog for all clashing items of the paste: **Keep both** (default) / **Replace** (old goes to the trash) / **Skip**; `Esc` skips | A three-way dialog in the TUI; core gains keep-both and replace |
| C. Always keep both | Paste under `name (2)` without asking | No UI, but a duplicate every time the user meant to update a file |
| D. Always replace, old to the trash | Replace without asking | No UI; recoverable, but a surprise when the user did not know the name was taken |
| E. Ask per clashing item | B, one dialog per item | N dialogs for N clashes, or an "apply to all" control on top |

Merge (today's folder behaviour) is offered by none of them: a merge cannot be undone
as a unit, it mixes two trees, and with "replace" going through the trash there is a
recoverable way to get the new folder in place.

**Recommendation: B.** A clash's intent varies: sometimes the user is updating a file,
sometimes the same name is a coincidence. Any silent choice (C, D) is wrong for one of
the two. Asking once per paste keeps it to one keystroke however many items clash;
`Keep both` as the default is the choice that loses nothing if pressed by reflex;
replacing through the trash makes the destructive choice recoverable; and the GUI
already asks the same three-way question (`src/main.ts:handleDrop`), so the two front
ends would agree. A is what Phase 2 does in the meantime.

**How B's choices work** (Phase 3):

- **Keep both**: paste under the first free name (§2.4) in `dest_dir`.
- **Replace**: stage, then swap, so no failure leaves neither entry in place:
  1. paste under the first free name, as Keep both, giving `N`;
  2. move the existing entry to the trash;
  3. rename `N` to the original name.

  If 1 fails, the existing entry is untouched. If 2 fails (no trash on that volume, no
  permission), `N` stays beside it and the error says so:
  `Could not move '{name}' to the trash; the pasted copy is '{N}'`. If 3 fails, the old
  entry is in the trash and the new one is at `N`, and the error says that. Replace
  never falls back to a permanent delete. A folder replacing a folder trashes the whole
  old folder; a file may replace a folder and the other way round.
- **Skip**: nothing for that item.

*Review round 1 of Phase 3, 2026-12-10:* how these are built is §2.16. It adds a cut's
placing under a new name, a check before step 3, the exact error strings (step 2's
gains the trash's own error), and a refusal of Replace for a copy whose source is
inside the old entry.

### 2.8 Several items in one paste (decision, recorded)

Items are processed in clipboard order, each independently, as today: one item's
failure does not stop the others.

- **Phase 2**: own-folder copies get new names, own-folder cuts are already here,
  inside-itself items are errors, clashing items are skipped, the rest paste. One
  status line reports all of it (§2.10).
- **Phase 3**: a first pass with `OnClash::Refuse` pastes every item that does not
  clash and collects those that do. If any clash, one dialog asks about all of them
  (`"report.txt" already exists here` for one, `3 items already exist here` for
  several), and a second pass applies the one answer to each. The non-clashing items
  are already in place while the dialog is open, and the panes show them (§2.11). A
  clash that appears between the passes is reported as an error, not asked about.

  *Review round 1 of Phase 3, 2026-12-10:* that last sentence has no case. Only the
  items that clashed in the first pass reach the second, and the rest were placed
  already. The second pass runs from the dialog's key handler, not from
  `paste_clipboard`. §2.16 has the details.

Why one answer for all and not a dialog per item (option E's shape): a paste of
twenty files into a folder that has ten of them is one decision in the user's head.
Why the first pass does not wait for the answer: the non-clashing items need no
decision, and asking first would mean checking for clashes before writing, which is
the race §1.1 already accepts without adding a second one.

### 2.9 Symlinks, as far as (a), (b) and (c) reach them (decision, recorded)

| Case | Today | After px-001 |
|---|---|---|
| A link pasted (copy) into its own folder | `fs::copy` onto itself through the link: the target is emptied | `L (2)`, a copy of the target's content (§2.4) |
| The pane reached the folder through a symlink | own folder not recognised by string | recognised: §1.2 canonicalizes both sides |
| `dest_dir/name` is a link to the source, or a hard link of it | a copy empties the source (F3) | a copy: refused as the same entry (Phase 1); a move: refused as a clash (Phase 2) |
| `dest_dir/name` is a dangling link | the copy writes the link's target, outside `dest_dir` (F4) | a clash (§1.2), refused by every core function from Phase 2: never written through |
| A link to a folder, pasted (copy) into a folder its target contains | nests | refused: inside itself, links followed (§2.6) |
| A link to a folder, cut into a folder its target contains | the link moves | unchanged: allowed (§2.6) |
| A link inside the copied folder pointing at the copied folder or above | nests until failure | unchanged: OQ-6 |

Nothing else about links changes.

### 2.10 Status line and clipboard (decision, recorded)

Built from what `paste_entry` returned for each item.

One item:

| Outcome | Status |
|---|---|
| placed under its own name | `Pasted 1 item(s)` (today's text) |
| placed under a new name | `Pasted as {new name}` |
| a cut already in its folder | `Already here: {name}` |
| skipped on a clash (Phase 2, and Skip in Phase 3) | `Skipped {name}: the name is taken here` |
| an error | `Paste errors: {error}` (today's text) |

Several items: parts joined with `; `, each present only when its count is non-zero:
`Pasted {n} item(s)`, then ` ({k} under a new name)` attached to it,
`{m} already here`, `{s} skipped: name taken`, `errors: {e1}, {e2}`. `n` counts the
items `Placed` and `Renamed`; an item already here is counted in `m` only. A copy has
no item already here and a cut none under a new name, so examples are
`Pasted 3 item(s) (1 under a new name); 2 skipped: name taken` for a copy and
`Pasted 2 item(s); 1 already here; errors: Cannot paste 'F' inside itself` for a cut.
Phase 3 adds `{r} replaced` after the pasted part.

*Review round 1 of Phase 3, 2026-12-10:* §2.16 gives Phase 3's texts and the
clipboard after each choice. From Phase 3, Keep both places a cut under a new name, so
"a cut none under a new name" holds for Phase 2 only.

An error is core's string, verbatim. A cut that crosses volumes falls back to a copy
(`crates/panex-core/src/lib.rs:move_entry`), so if that copy fails, it reports in
copy's words (`Failed to copy file: …`), because the copy is what failed. That is
intended. From Phase 2 the clash check runs before the fallback, so a cut never
shows copy's `Cannot copy '{name}' onto itself` (§2.3's note). No gate covers the
cross-volume failure, because a test has no second volume.

After a cut, the entries that moved leave the clipboard and the rest stay; an emptied
clipboard is `None`. After a copy the clipboard stays, as today.

### 2.11 Which panes show the result (decision, recorded)

Every pane is re-read after a paste, with or without errors, as today
(`crates/panex-tui/src/input.rs:paste_clipboard` calls
`crates/panex-tui/src/app.rs:refresh_pane` for every pane). That is what the observable
needs: the destination folder may be open in several panes, and a cut also changes
the source's pane. In Phase 3, every pane is re-read after the first pass, so the
non-clashing items show while the dialog is open, and again after the second.

Not changed: the cursor does not move to a pasted entry, as after create
(`rules/tui-file-actions.md`). Moving it is a separate feature.

### 2.12 What changes for the GUI

No file under `src-tauri/` or `src/` changes, and no Tauri command changes
(`src-tauri/src/commands.rs:copy_entry` and `src-tauri/src/commands.rs:move_entry`
are thin wrappers). What changes is what the shared core does under them, through
Phases 1 and 2; Phase 3 changes nothing the GUI calls. The GUI shows a core error as a
browser alert carrying the error string after its own prefix, and then goes on to the
next entry. Every change below turns a silent loss into such an alert; none makes the
GUI lose more. The GUI's web demo uses its own file backend, not core, and is not
affected.

The core error strings the GUI can now show:

- `Cannot copy '{name}' onto itself` (Phase 1)
- `Cannot paste '{name}' inside itself` (Phase 2)
- `'{name}' already exists in {dest_dir}` (Phase 2, OQ-2)

| # | GUI flow | Today | What the GUI user sees after |
|---|---|---|---|
| G1 | A copy dropped in its own folder, if the GUI lets a drop land where it came from: `src/main.ts:handleDrop` asks, and "keep both" calls `copyEntry` into the same folder, then renames | the source is emptied, then renamed | Phase 1: `Operation failed: Cannot copy '{name}' onto itself`; the source is intact and not renamed |
| G2 | `handleDrop`, "keep both" on a clash in another folder, copy or move (a paste across folders comes here too, through `src/main.ts:handlePaste`) | `copyEntry` overwrites a file or merges a folder (`moveEntry` replaces), then the GUI renames the result: the old entry's content is gone | Phase 2: `Operation failed: '{name}' already exists in {dest_dir}`; both entries unchanged, no copy made, the move's source still in place. Keep both no longer works from the GUI; Replace and Cancel do. Accepted by the owner, 2026-12-10 (OQ-2); a fix touches GUI files and needs the owner's yes |
| G3 | `handleDrop`, "replace" | the GUI trashes the existing entry, then copies or moves | unchanged: the trash empties the name first, so core sees no clash |
| G4 | `handleDrop` with a clash it does not see: it compares against the pane's filtered list, so a hidden or searched-out name asks nothing | the entry is overwritten, or a folder merged, silently | Phase 2: `Operation failed: '{name}' already exists in {dest_dir}`; nothing changed |
| G5 | `src/main.ts:handleSameDirPaste`, "keep both": copies into the parent folder, renames it there, moves it back | a same-named entry in the parent is overwritten; a hidden entry in the pane's folder holding the new name is replaced by the move | Phase 2: `Copy failed: '{name}' already exists in {folder}`. If the parent held the name: nothing changed. If the move back hit a hidden name: the renamed copy is **left in the parent folder** under the new name, which is visible there; nothing is lost |
| G6 | `src/main.ts:handleDropOnFolder`, a drop onto a folder row | already refuses a folder dropped on itself or below; a clash inside the target folder is overwritten or merged without asking | Phase 2: `Operation failed: '{name}' already exists in {target}` per clashing entry; the others still land |
| G7 | A folder pasted or dropped into itself or a folder below it, through `handleDrop` | nests copies until a filesystem call fails | Phase 2: `Operation failed: Cannot paste '{name}' inside itself`; nothing made |
| G8 | A cut pasted into its own folder: `handlePaste` sends it to `handleDrop`, which sees the clash and asks | "keep both": `moveEntry` does nothing, then the GUI renames the source. "replace": the GUI trashes the source, then the move fails | unchanged: `moveEntry` into its own folder is still a successful no-op (§2.3). Both outcomes are the GUI's own, and frozen |

These are predictions from reading `src/main.ts`, not verified by any gate: the GUI has
no tests for them and is frozen. Whether to check any of them by hand is the owner's
call.

### 2.13 Tests: isolation (decision, recorded)

- **Files**: every test works in its own folder under `std::env::temp_dir()`, named
  with a tag and the process id and removed on drop, like the `TempDir` in
  `crates/panex-tui/src/input.rs:click_tests`. Expected paths are compared after
  `canonicalize`, because of F11.
- **The trash**: no test reaches `delete_entry(_, false)`. Phase 3's replace takes the
  trash as a parameter (`paste_entry_with`), and its tests pass a stand-in that renames
  into a `trash/` folder inside the test's temp folder. The TUI holds the trash
  function on `App`, real in normal use and the stand-in in tests.
  *Review round 1 of Phase 3, 2026-12-10:* `App::for_test` installs a trash that
  returns `Err("No trash in tests")`, so a TUI test reaches no trash unless it sets the
  stand-in on `App` itself. Core tests reach Keep both and Replace only through
  `paste_entry_with`. Where the stand-in puts things is in §2.16.
- **The config**: no new test calls `App::new()`, which reads `~/.panex/config.toml`
  and the start directory. Phase 2 adds a `#[cfg(test)]` constructor on
  `crates/panex-tui/src/app.rs:App` that takes a start folder, uses
  `PanexConfig::default()`, and sets `oko_available: false` without probing. Gate of
  Phases 2 and 3: the count of `App::new()` in `crates/panex-tui/src/` is at most 22
  (1 in `main.rs`, 21 in tests, on 2026-12-10; the gap must not grow, and moving an
  old test to the new constructor lowers it), counted with
  `grep -rn 'App::new()' crates/panex-tui/src | wc -l`. Phase 1 does not touch the
  TUI crate at all, and gates that instead (its gate 12).
- **oko**: tests run with a `PATH` that has no `oko`. oko can be installed beside the
  rustup proxies, so dropping that directory drops `cargo` too; use the toolchain's own
  directory instead. A cargo config may name a `rustc-wrapper` by bare name (on the
  owner's machine, `sccache`), which the short `PATH` no longer finds, and then every
  build fails before compiling. So the wrapper is passed by absolute path; when none
  is installed it is set empty, which cargo treats as no wrapper:

  ```bash
  TC="$(dirname "$(rustup which cargo)")"
  W="$(command -v sccache || true)"
  env RUSTC_WRAPPER="$W" PATH="$TC:/usr/bin:/bin" \
    sh -c '! command -v oko && cargo test -p panex-core -p panex-tui'
  ```

  Measured in review round 1 of Phase 1, 2026-12-10, on unchanged code: the earlier
  form of this command failed with `could not execute process 'sccache rustc -vV'`;
  this one passes, `cargo check --workspace` passes, and the tests read 10 passed in
  `panex-core`, and 79 passed and 1 ignored in `panex-tui`.

### 2.14 Release: what shipping the fix needs (decision, recorded: by the owner, 2026-12-10)

**Decided by the owner (OQ-3): one release, after Phase 2: core 0.5.0, then the TUI.
No core 0.4.4 for Phase 1 alone.** Nothing in this spec or its phases performs a
release step, and every step below still needs the owner's yes when it comes.

- Phase 1 ships (its exit gate passes) without a release of any kind: no core
  publish and no `tui-v*` tag. Until the release, the fix exists in the workspace only.
- `panex-tui` names `panex-core = { version = "0.4.3", path = "../panex-core" }`. The
  workspace and both release workflows build from the path, so a `tui-v*` tag would
  ship the fix in the GitHub release binaries without publishing core; crates.io's
  `cargo install panex-tui` builds against a published core, so it needs both.
- **The release after Phase 2.** Phase 2 adds API the TUI then uses, and changes what
  `copy_entry` and `move_entry` accept (§2.2), so core is **0.5.0**. The TUI's manifest
  then names `version = "0.5.0"`, because `^0.4.3` does not match 0.5, and bumps its
  own version. Core must be on crates.io before the TUI is published. **It waits until
  the Windows CI job of Phase 2 (OQ-4) passes** (decided by the owner, 2026-12-10).
  That run is also Phase 2's exit gate 12, and stays a condition of the release
  (decided by the owner, 2026-12-10).
- **Phase 3 after it.** Phase 3 adds API only (new `#[non_exhaustive]` variants and
  `paste_entry_with`), so its core is a 0.5.x patch, and the TUI then names that 0.5.x
  as its minimum, since 0.5.0 lacks what it calls. That is a second release, and a
  separate yes.
  *Review round 1 of Phase 3, 2026-12-10, decided by the owner:* like the release
  after Phase 2, it waits until the Windows run of Phase 3's gate 11 passes.
- `release.yml` (a `v*` tag) publishes core and then the TUI, and also builds the
  GUI; its core step fails if that core version is already published, which stops
  the TUI step. `release-tui.yml` publishes nothing.
- **`Cargo.lock` pins `pin-project-lite` 0.2.17, which is yanked on crates.io.**
  0.2.19 is current. Seen in review round 1 of Phase 2, 2026-12-10.
  - It is in the GUI's dependency tree only, not in `panex-core`'s or `panex-tui`'s,
    so publishing either crate never meets it.
  - A yanked version that is already locked still builds, `release.yml`'s GUI build
    included.
  - So the release of this section needs no `cargo update` for it.
  - **Left as it is** (decided by the owner, 2026-12-10). It is only in the GUI's
    tree, and the GUI is frozen, so there is no separate update while it stays
    frozen.
- Versions to bump, all needing the owner's yes: `crates/panex-core/Cargo.toml`,
  `crates/panex-tui/Cargo.toml` (its own version and the core version it names), and,
  for a `v*` tag, the GUI's `package.json`, `tauri.conf.json` and `src-tauri`
  manifest.

### 2.15 Reconciliation: rules and documentation each phase changes

| Phase | `rules/` | User-facing docs |
|---|---|---|
| 1 | `core-fs.md`, by `/sync-rules` from the code, so at least: Copy's "Nothing checks for … source = destination" and its "into the source's own folder" bullet give way to the refusal and its string; Move states the explicit own-folder no-op, and that its fallback no longer reaches the source through a link (F12). `tui-file-actions.md`: the Paste bullet drops "empties the file"; net lines ≤ 0, so it stays within 70 | none: an error where there was silent loss needs no instructions |
| 2 | split `core-fs.md` (80/80 after Phase 1). Its Copy and Move sections leave for a new `core-paste.md` (sources `crates/panex-core/src/lib.rs`, `max_lines: 100`), which holds copy, move and `paste_entry`, the names of §2.4, and the rules for the same entry, own folder, inside itself and a clash, with every error string. `core-fs.md` keeps Listing, Rename, Delete and Create, and its `covers` drops copy, move, overwrite and volumes. Split `tui-file-actions.md` (70/70): its Clipboard and Paste sections leave for a new `tui-paste.md` (sources `crates/panex-tui/src/input.rs`, `max_lines: 80`), which holds the clipboard, paste, §2.10's status and the clipboard after a cut. `tui-file-actions.md` keeps the rest, including its table of panes re-read. The two new caps, 100 and 80, were decided by the owner, 2026-12-10 | `crates/panex-tui/README.md` Features: one line on own-folder copies and clashes. `CLAUDE.md`: one line, beside the release workflows, naming `core-windows.yml`, what starts it (a push on any branch that touches core or the root manifests) and that it runs core's tests on Windows and starts no release |
| 3 | New `core-replace.md` (sources `crates/panex-core/src/lib.rs`, `max_lines: 60`), always made (OQ-9, decided by the owner, 2026-12-10): Keep both, Replace, `Replaced`, `paste_entry_with`, `move_to`, the trash (`move_to_trash`) and every new string; predicted about 45/60. `core-paste.md` (87/100): `OnClash`'s new variants named, and a one-line pointer to `core-replace.md`; predicted about 89/100. `tui-paste.md` (56/80): the two passes, the dialog's statuses, the clipboard after each choice. `tui-keys.md` (90/100): the dialog's keys. `tui-render.md` (85/90): the dialog and its status-bar hint. `tui-loop-and-state.md` (65/80): `App`'s trash function and the new mode. If `tui-keys.md` or `tui-render.md` would pass its cap, that part goes in `tui-paste.md` (below). If `tui-paste.md` would pass its cap of 80, the build stops before its rules commit and asks the owner (OQ-9). No existing cap changes | `crates/panex-tui/README.md`: the safe-paste line names the three choices. The help overlay is not changed (§2.16) |

*Row 3 revised in review round 1 of Phase 3, 2026-12-10.* It had left out `core-paste.md`
and `tui-loop-and-state.md`, both of which Phase 3 changes. It also named the help
overlay, which lists no dialog's keys, Confirm's included; the dialog's key hint is its
status-bar hint. The counts are body lines against caps, measured by `spec-lint` on
`0505a14`.

**`docs/file-operations.md` is left alone by every phase** (OQ-7, decided by the
owner, 2026-12-10). Its table of `copy_entry` and `move_entry` will no longer say what
they refuse; the rules are the record of that.

**Split, not a raised cap** (OQ-8, decided by the owner, 2026-12-10). The new rules
are `rules/tui-paste.md` and `rules/core-paste.md`, made in Phase 2's close-out; no
cap is raised. Their caps are `core-paste` 100 lines and `tui-paste` 80, and no
existing cap changes (decided by the owner, 2026-12-10). `tui-file-actions.md` is at 70/70 before paste grows a status table, a
clipboard rule and a dialog; raising the cap buys one phase. Paste is one subject with
its own sources of truth in both crates, and `rules/INDEX.md` is read before changing
a subsystem, so a `tui-paste` line there is easier to find than a longer
`tui-file-actions`. Both new rule files declare `sources`, `covers` and `max_lines`
and are filled by `/sync-rules`. If Phase 3's dialog would push `tui-keys.md` or
`tui-render.md` past its cap, the dialog's keys and drawing go in `tui-paste.md`
instead, rather than a cap being raised.

### 2.16 Phase 3 in detail (decision, recorded: review round 1 of Phase 3, 2026-12-10)

§2.7, §2.8 and §2.10 say what B is. This section says how Phase 3 builds it, and where
the two differ, this is the later word.

**Core: what `on_clash` does.** `paste_entry_with` makes `paste_entry`'s checks, in the
same order (`lib.rs:paste_entry`). Only a name taken in another folder reaches
`on_clash`:

| `on_clash` | What it does | Returns |
|---|---|---|
| `Refuse` | nothing (Phase 2) | `Clash(taken path)` |
| `KeepBoth` | places the source at `N`, the first free name of §2.4 in `dest_dir` | `Renamed(N)` |
| `Replace` | the steps below | `Replaced(dest_dir/name)` |

How the source is placed at `N`:
- A copy uses `lib.rs:copy_to`.
- A cut uses a new private `move_to(src, N)`: `fs::rename`. On any error it takes
  `move_entry`'s fallback: it refuses a folder inside itself with links followed (as
  `copy_entry` does there), then `copy_to`, then removes the source
  (`Copied but failed to remove source: {e}`).

**Replace.** For a copy, a check comes before any write. If the old entry, taken as
named, is a folder that holds the source (`inside_itself(old, parent(source), false)`),
the result is `Err("Cannot replace '{name}': the source is inside it")`. Trashing the
old entry would trash the source with it, and a copy promises that the source stays. A
cut is allowed, because step 1 moves the source out before step 2.

1. Place at `N`, as Keep both. A failure returns that error, and the old entry is
   untouched. A part-made `N` is not rolled back (§1.1).
2. `trash(old)`. On failure:
   `Err("Could not move '{name}' to the trash; the pasted copy is '{N}': {e}")`.
   `{N}` is a file name; `{e}` is the trash function's error. The `: {e}` that
   §2.7's wording lacked was decided by the owner, 2026-12-10.
3. If the name is still taken, the result is
   `Err("'{name}' is still taken after moving it to the trash; the pasted copy is '{N}'")`.
   That happens when a trash reported success, or another program wrote there. Without
   this check, the rename would silently replace a file (F6) or an empty folder (F14).
   Otherwise `fs::rename(N, dest_dir/name)`; on failure:
   `Err("Moved '{name}' to the trash, but could not rename '{N}' to it: {e}")`.

`{name}` is the source's name. On a case-insensitive volume, `report.txt` replacing
`Report.txt` leaves `report.txt`.

**The trash.** `pub fn move_to_trash(path: &Path) -> Result<(), String>` is what
`paste_entry` passes, and what `App::new` holds. It takes `path.to_str()` and calls
`lib.rs:delete_entry(s, false)`. A path that is not UTF-8 gives
`Err("Cannot move '{name}' to the trash: its path is not UTF-8")` and moves nothing.
`paste_entry_with` never passes one: what it trashes is `dest_dir` joined with the
source's file name, and both come from `&str`.

Two limits of the real trash are accepted. Neither loses data, and neither is gated,
because no test reaches the real trash:
- `delete_entry` checks `exists()`, which follows links. Replace over a dangling link
  therefore stops at step 2 with `Path does not exist: …`, and `N` stays. So does a cut
  onto a link to its own source, whose link dangles once step 1 has moved the source.
- A link that resolves is trashed as the link, not its target: the `trash` crate
  (5.2.5) canonicalizes the parent folder only (`canonicalize_paths`).

**TUI.**
- **Pass 1**, in `paste_clipboard`: as in Phase 2 (`paste_entry`, `OnClash::Refuse`).
  With no clash it ends as Phase 2 does. With any clash, every pane is re-read, no
  status is set, and the dialog opens.
- **The dialog.** Title `Name taken`. The message is `"{name}" already exists here`
  for one clash, or `{k} items already exist here` for several. Three buttons:
  `Keep both` (selected when it opens), `Replace`, `Skip`. It is drawn like the
  Confirm dialog, 50% × 7, with the selected button highlighted. Its status-bar hint is
  `←→:select  Enter:pick  k/r/s  Esc:skip`.
- **Keys.**
  - `←` `h` and `→` `l` move the selection one button, stopping at the ends.
  - `Enter` picks the selected button. `k`, `r` and `s` pick Keep both, Replace and
    Skip. `Esc` picks Skip.
  - Any other key does nothing. The mouse does nothing either, as in every dialog
    (`input.rs:handle_mouse_event` acts in Normal mode only).
  - The help overlay does not list these keys. It lists no dialog's keys, Confirm's
    included.
- **Pass 2**, from the dialog's key handler.
  - Skip calls nothing, and counts each clashing item as skipped.
  - Keep both and Replace call `paste_entry_with` for each clashing item, in clipboard
    order, with the trash function `App` holds. A name freed since pass 1 comes back
    `Placed`.
  - Then: the status, the clipboard, every pane re-read, and Normal mode.
- **Status.** One tally covers both passes, and `paste_status` reports it over the
  paste's item count. New texts:
  - one item replaced: `Replaced {name}`;
  - several items: `{r} replaced`, right after the pasted part. `n` does not count
    replaced items: three items with two replaced read `Pasted 1 item(s); 2 replaced`,
    and two items both replaced read `2 replaced`.
  - Keep both is counted as `Renamed`: `Pasted as {new name}` for one item,
    ` ({k} under a new name)` for several.
- **The clipboard after a cut.** An entry leaves it if it moved (`Placed`, `Renamed`,
  `Replaced`). It also leaves if its paste failed and its source path is no longer
  taken: a Replace that failed after step 1 had already moved it. The rest stay: already
  here, skipped, and failed with the source still in place. Every Phase 2 outcome stays
  as it was, with one exception: a cut whose source was gone before the paste
  (`Source does not exist`) now leaves the clipboard too, where Phase 2 kept it. No gate
  covers that exception. After a copy the clipboard is unchanged.
- **What the dialog holds.** `AppMode` derives `PartialEq` and `FileEntry` does not, so
  the dialog holds the clashing sources as paths, not entries. The tally type it holds
  derives `PartialEq`.
- **Known limit: a paste that clashes with itself.** The clipboard is the visible
  entries of one pane (`input.rs:copy_to_clipboard`), so its names come from one folder
  and do not repeat. The one way two of its items can clash with each other is names
  that differ only in case, copied from a case-sensitive volume into a case-insensitive
  one. Then pass 1 places the first, and Replace sends it to the trash for the second.
  It can be recovered from the trash; nothing guards against it.

**Tests.**
- The stand-in trash renames into `trash/{k}/{name}`, where `k` is one more than the
  number of entries already in `trash/`. `trash/` is in the test's temp folder, beside
  the folders the paste goes between, and never inside a folder a pane shows.
- A TUI test installs the stand-in by setting `App`'s trash function after
  `App::for_test`.

## 3. Open questions

- **OQ-1** — ~~For (c), which option of §2.7: A refuse, B ask once (recommended), C
  always keep both, D always replace into the trash, E ask per item? *(design call:
  owner.)* Blocks Phase 3 only; Phase 2 implements A as the interim. If A, Phase 3 is
  cut with `by: px-001`.~~
  **RESOLVED 2026-12-10, decided by the owner: B.** Ask once per paste: Keep both (the
  default), Replace with the old entry going to the trash, or Skip. Never a silent
  replace, never a merge. Phase 3 stays. Landed in §1, §2.7, §2.8 and Phase 3.
- **OQ-2** — ~~Should `copy_entry` and `move_entry` also refuse a clash, which changes
  the frozen GUI's behaviour as §2.12 lists (every change an alert where there was a
  loss)? Recommended yes, in Phase 3. *(design call: owner.)* Blocks Phase 3's scope.~~
  **RESOLVED 2026-12-10, decided by the owner: yes.** Both refuse a clash; the GUI's
  files stay frozen. Landed in §2.2, §2.7, §2.9 and §2.12 (each GUI flow and what its
  user sees). Built in Phase 2, not Phase 3, so that the one release after Phase 2
  (OQ-3) carries every change to what these functions accept (§2.2).
  **The GUI's "Keep both" (§2.12 row G2): accepted by the owner, 2026-12-10.** From
  Phase 2, "Keep both" on a clash in the GUI shows the G2 alert and changes nothing.
  A real fix touches GUI files, which are frozen, and needs the owner's yes. The clash
  refusal stays in Phase 2 (decided by the owner, 2026-12-10).
- **OQ-3** — ~~Version numbers and timing: core 0.4.4 after Phase 1 alone, or one
  release after Phase 2 or 3 with core 0.5.0 and a TUI bump? *(needs input: owner.)*
  Blocks no phase; blocks any release.~~
  **RESOLVED 2026-12-10, decided by the owner:** one release, after Phase 2: core
  0.5.0, then the TUI. No core 0.4.4 for Phase 1 alone. Every release step still needs
  the owner's yes when it comes. Landed in §2.2 and §2.14.
- **OQ-4** — ~~On Windows, "the same entry" falls back to `canonicalize`, which does
  not see hard links. Whether `fs::copy` onto a hard link of itself truncates on
  Windows was not checked (F1–F11 are macOS). *(deferred by evidence.)* Blocks no
  phase; the release workflows build a Windows binary, so the risk is recorded here.
  Review round 1 of Phase 1, 2026-12-10: no workflow runs a test or a check on
  Windows, and this machine has no Windows target installed. Phase 1 therefore puts the
  `canonicalize` comparison in a function compiled on every platform and tested on
  Unix (Phase 1 gate 9), so the only code no gate compiles is the one non-Unix line
  that calls it; a typo there would first show in a release's Windows build. Whether
  the guard guards on Windows (whether `fs::copy` onto itself truncates there at all,
  and the hard-link gap) is shown by nothing. (needs input: owner: whether to add a
  Windows check, such as `cargo check --target x86_64-pc-windows-msvc` with that
  target installed, or a CI job.) Blocks no phase; it bears on the release after
  Phase 2.~~
  **RESOLVED 2026-12-10, decided by the owner:** a CI job runs `panex-core`'s tests on
  Windows. It lands with Phase 2, and the release after Phase 2 waits until it passes.
  Phase 2's review settles its exact form (the workflow file and its triggers). It is
  not a Phase 1 gate, and Phase 1 is unchanged. The hard-link gap stays a known limit:
  on Windows, a hard link of the source in another folder is not recognised as the same
  entry (Phase 1 gate 9 records it as behaviour on Unix). Landed in Phase 2's scope,
  §2.14 and §2.15.
  **Review round 1 of Phase 2, 2026-12-10:**
  - The job's form is in Phase 2's scope, and its run is Phase 2's gate 12 and a
    condition of the release (decided by the owner, 2026-12-10).
  - From Phase 2, the hard-link gap no longer risks data. A hard link of the source in
    another folder takes the name, so where `same_entry` misses it, `copy_entry`
    refuses it as a clash. Only the message differs from Unix.
  - Phase 2's gate 5 tests this on every platform.
- **OQ-5** — ~~Is `report (2) (2).txt` acceptable for a copy of `report (2).txt`
  (§2.4)? Decided yes, for agreement with the GUI; listed in case the owner disagrees.
  *(design call: owner, non-blocking.)*~~
  **RESOLVED 2026-12-10, decided by the owner: accepted.** A copy of `report (2).txt`
  is named `report (2) (2).txt`, as the GUI names it. §2.4 already says so; nothing
  else changes.
- **OQ-6** — Symlink cycles inside a copied folder still nest until a filesystem call
  fails (§1.1, §2.9). A candidate for a later spec, not a phase of this one.
  *(deferred by scope.)*
- **OQ-7** — ~~`docs/file-operations.md` documents core's `copy_entry` and `move_entry`
  in a table, then the GUI's paste. It is not on CLAUDE.md's frozen list. Is it
  user-facing documentation Phase 2 updates, or GUI documentation to leave? *(needs
  input: owner.)* Blocks Phase 2's close-out.~~
  **RESOLVED 2026-12-10, decided by the owner:** `docs/file-operations.md` is left
  alone by every phase; the rules are the record. Landed in §2.15.
- **OQ-8** — ~~Split `tui-file-actions.md` and `core-fs.md` (recommended, §2.15), or
  raise their caps? *(design call: owner.)* Blocks Phase 2's close-out.~~
  **RESOLVED 2026-12-10, decided by the owner: split.** New rules `tui-paste` and
  `core-paste`; no cap is raised. Landed in §2.15 and Phase 2's close-out.
- **OQ-9** — ~~Phase 3's close-out may push `core-paste.md` (87/100, predicted about
  99) or `tui-paste.md` (56/80, predicted about 72) past its cap. OQ-8 says split, never
  raise, but a new rule file's cap is the owner's to set. If one would pass its cap,
  what splits off, and under what cap? *(design call: owner.)* Raised in review round 1
  of Phase 3, 2026-12-10.~~
  **RESOLVED, decided by the owner, 2026-12-10: split, decided now, not on a count.**
  - Keep both, Replace and the trash (`move_to_trash`) leave `core-paste.md` for a new
    `rules/core-replace.md` (sources `crates/panex-core/src/lib.rs`,
    `max_lines: 60`), made by `/sync-rules`. `core-paste.md` keeps a one-line pointer
    to it.
  - Phase 3's close-out always creates it, whatever the counts. Predicted after
    Phase 3: `core-paste.md` about 89/100, `core-replace.md` about 45/60.
  - `tui-paste.md` stays as it is. If the close-out would pass its cap of 80, the build
    stops before its rules commit and asks the owner.
  - No existing cap changes.
  - Landed in §2.15 row 3 and Phase 3's predictions and close-out.

  *CORRECTED 2026-12-10:* an earlier wording of this resolution made the split depend
  on `core-paste.md` passing 100 lines. The owner decided the split outright.

## 4. Implementation phases

Strictly sequential: each depends on the one before. Each is one plan-mode pass, one
push. Predictions are written before any build, and each gate can fail.

### Phase 1 — core refuses a copy onto the source itself

*Produces the observable: yes. After a copy pasted into its own folder, every pane
shows the file at its real size, where today it shows 0 bytes, and the status line
reads `Paste errors: Cannot copy '{name}' onto itself` where today it reads
`Pasted 1 item(s)`. §2.3 lists what the TUI shows after this phase alone.*

- **Scope:**
  - `crates/panex-core/src/lib.rs`: two private functions deciding "the same entry"
    (§1.2). `same_entry_by_path(a, b)` compares `fs::canonicalize` of both; it is
    compiled on every platform, with `#[cfg_attr(unix, allow(dead_code))]`.
    `same_entry(a, b)` compares `(dev, ino)` of `fs::metadata` on Unix, and calls
    `same_entry_by_path` elsewhere. In both, an error on either path means not the
    same entry. The only line no gate compiles is that one non-Unix call (OQ-4).
  - `crates/panex-core/src/lib.rs:copy_entry`: if `dest_path` is taken
    (`symlink_metadata` succeeds) and `same_entry(source, dest_path)`,
    `Err("Cannot copy '{name}' onto itself")` before any write.
  - `crates/panex-core/src/lib.rs:move_entry`: into the source's own folder (§1.2),
    `Ok(dest_path)` without `fs::rename` or the copy fallback (§2.3). If either side
    fails to canonicalize, it is not the own folder and the move goes on as today.
  - No TUI change: `crates/panex-tui/src/input.rs:paste_clipboard` already reports a
    core error as `Paste errors: …` (§2.3).
  - Tests in a new module, `#[cfg(test)] mod copy_move_tests`, in
    `crates/panex-core/src/lib.rs`. The existing `tests` module is macOS and Linux
    only, and this one is not. The gates marked Unix below sit under `#[cfg(unix)]`.
    Temp folders as §2.13. **No assertion prints an absolute path**, because a failure
    is quoted in a public commit message (gate 10): compare `result.err()` (a failing
    `Ok` then prints `None`), compare file contents, and name entries relative to the
    temp folder.
- **Exit gate:** each numbered test below is a test in `copy_move_tests`.
  1. `x.txt` holding `hello`; `copy_entry(x, its folder)` gives exactly
     `Err("Cannot copy 'x.txt' onto itself")`; `x.txt` still reads `hello`.
  2. A folder `F` holding `a.txt` and `sub/b.txt`; `copy_entry(F, its parent)` gives
     `Err("Cannot copy 'F' onto itself")`; both files keep their bytes.
  3. Unix: the folder named through a symlink to it, `copy_entry(x, alias)`: the
     error of gate 1; `x.txt` intact.
  4. Unix: `d/x.txt` a hard link of `x.txt`; `copy_entry(x, d)`: the error of
     gate 1; intact.
  5. Unix: `A/F` a folder holding `a.txt`, `B/F` a symlink to `A/F`;
     `move_entry(A/F, B)` gives `Err("Cannot copy 'F' onto itself")`; `A/F/a.txt`
     still reads `hello`, and `B/F` is still a link (§2.3, F12).
  6. `move_entry(x, its folder)`: `Ok`, the returned path's file name is `x.txt`,
     and `x.txt` keeps its bytes.
  7. `move_entry(x, another empty folder)`: `Ok`; `x.txt` is gone from its folder
     and is in the other one, reading `hello`. A too-wide own-folder check fails this.
  8. `copy_entry(x, another empty folder)`: `Ok`; the copy reads `hello` and the
     source is unchanged.
  9. Unix (every case makes a link): `same_entry_by_path`: `x.txt` and
     `alias/x.txt` (the folder through a symlink) are the same; a dangling link and
     anything are not; `x.txt` and a hard link of it are *not*, which records OQ-4's
     gap as behaviour.
  10. **Test first.** Gates 1–8 use no new code, and land in one commit before the
      fix. On that commit, the test command of §2.13 with `--no-fail-fast` added
      fails exactly gates 1–5 and nothing else, in both crates (without it, cargo
      stops after `panex-core` and runs no TUI test). Its commit message quotes each failing test's name and assertion
      message. A second person reproduces it by checking out that commit and running
      the command.
  11. On the last commit: `cargo check --workspace` passes, and the test command of
      §2.13 passes. After the rules commit, `spec-lint` reports 0 errors, so
      `rules/tui-file-actions.md` is within its 70-line cap.
  12. `git diff --name-only main...HEAD -- crates/` lists
      `crates/panex-core/src/lib.rs` and nothing else.
- **Predictions:** on today's code, gates 1–4 fail with `copy_entry` returning `Ok`
  and the source at 0 bytes (gate 2: both files). Gate 5 fails with `move_entry`
  returning `Ok`, `a.txt` emptied and `A/F` removed. All five pass after. Gates 6–8
  pass before and after. Gate 9 exists only after. No existing test changes outcome.
  `rules/core-fs.md` gets shorter. The §2.12 GUI row G1 changes with this phase, and
  no gate verifies it.
- **Close-out:** §2.15 row 1. Commits, in order: gates 1–8 (gate 10); the fix and
  gate 9; the rules. One push. Shipped date into `phases[0]`. No release follows
  (§2.14, OQ-3).
- **Measured, 2026-12-10** (appended at close-out; nothing above is changed):
  - Test first, on the gates commit: gates 1–5 failed and nothing else; `panex-core`
    13 passed and 5 failed, `panex-tui` 79 passed and 1 ignored. Gates 1–4 returned
    `Ok` with the source at 0 bytes (gate 2: both files). Gate 5 returned `Ok` with
    `A/F` removed and `B/F` still a link; that `a.txt` was emptied first cannot be
    observed once `A/F` is gone, so that part of the prediction is unmeasured.
  - After the fix: gates 1–9 pass; `panex-core` 19 passed, `panex-tui` 79 passed and
    1 ignored; `cargo check --workspace` passes. No existing test changed outcome.
  - **Missed: "`rules/core-fs.md` gets shorter."** It went from 78 to 80 body lines,
    at its cap of 80. Cause: the prediction counted the removed own-folder bullet but
    not what replaces it. The refusal has to say which destinations are the source
    (its own folder however spelled, a link, a hard link, and not a dangling link) and
    that the comparison off Unix misses hard links. Move gains the explicit own-folder
    no-op and the fallback's refusal. A first wording came to 84 lines and was
    tightened to 80; no claim was dropped. Phase 2's split of `core-fs.md` (§2.15)
    starts from a file with no room left.

### Phase 2 — paste_entry: a new name in its own folder, nothing inside itself, a clash skipped

*Produces the observable: yes. A copy pasted into its own folder shows in every pane
as `name (2)` beside the original; a cut moved between panes leaves one pane and
appears in the other; nothing a paste refuses changes any pane.*

- **Scope, core** (`crates/panex-core/src/lib.rs`):
  - `pub enum PasteKind { Copy, Cut }`; `#[non_exhaustive] pub enum OnClash { Refuse }`;
    `#[non_exhaustive] pub enum Pasted { Placed(String), Renamed(String), AlreadyHere,
    Clash(String) }` (the `String` is the new path, or the taken one for `Clash`).
  - `pub fn paste_entry(source: &str, dest_dir: &str, kind: PasteKind, on_clash:
    OnClash) -> Result<Pasted, String>`. Checks, in order: the source exists (as
    today, `exists()`); `dest_dir` is a folder; the name; inside itself (§2.6: a copy
    follows links, a cut takes the source as named; `Err`); own folder (copy →
    `Renamed` under §2.4's name, cut → `AlreadyHere`); clash (§1.2, `Refuse` →
    `Clash`); else place under its own name (`Placed`). Inside itself comes before own
    folder, so that a link copied into the folder it points at (`P/L → P`, copied into
    `P`) is refused, as §2.9 says, and not renamed and then nested.
  - **One private function per rule**, called by every function that applies the
    rule, so that `copy_entry`, `move_entry` and `paste_entry` cannot disagree:
    - `own_folder(src, dest_dir) -> bool` (§1.2): Phase 1's inline check in
      `move_entry`, moved out with no change in behaviour (a failed canonicalize: not
      own). `move_entry` and `paste_entry` call it. Phase 1's gates 6 and 7 still
      test it through `move_entry`, and gate 2 below tests it through `paste_entry`.
    - `inside_itself(src, dest_dir, follow_links: bool) -> bool` (§1.2, §2.6): copies
      pass `true`, cuts `false`.
    - `taken(path) -> bool`: `symlink_metadata(path).is_ok()` (§1.2).
    - the free-name function of §2.4.
  - A new folder's top level is made with `fs::create_dir`, not `create_dir_all`, so
    a folder that appeared since the check fails rather than merges (F9).
  - `copy_entry` and `move_entry` gain §2.6's refusal and the clash refusal of §2.7
    (OQ-2), `Err("'{name}' already exists in {dest_dir}")`, where `{dest_dir}` is the
    argument as passed. All of these checks come before any write, in this order:
    - `copy_entry`: Phase 1's same-entry refusal stays first, so a name taken by the
      source itself, including a hard link of it on Unix, still gives
      `Cannot copy '{name}' onto itself` (Phase 1 gate 4). Then inside itself, then
      the clash.
    - `move_entry`: Phase 1's own-folder no-op stays first. Then inside itself (on the
      source as named), then the clash, before `fs::rename`, because a rename replaces
      a file silently (F6). A move onto a link to the source, or onto a hard link of
      it in another folder, is therefore a clash (§2.9 row 3), and the copy fallback
      runs only after the name was found free.
  - **One existing test changes outcome, by design:** Phase 1's gate 5,
    `copy_move_tests::move_of_a_folder_onto_a_link_to_itself_keeps_it`. `B/F` is now
    refused as a clash before the rename, so its expected error becomes
    `'F' already exists in <tmp>/B`. Its other assertions stay as they are: `A/F/a.txt`
    reads `hello`, `A/F` is a folder, and `B/F` is still a link. The edit is made in
    the commit that adds the clash refusal. Phase 1's text above stays as the record.
  - New core tests go in `copy_move_tests`. **Every test that makes a symlink is
    `#[cfg(unix)]`**, as in Phase 1. Every other test runs on every platform,
    hard links included (`fs::hard_link` is portable), so the Windows job runs it. No
    assertion prints an absolute path (Phase 1's rule).
- **Scope, TUI:**
  - `crates/panex-tui/src/input.rs:paste_clipboard` calls `paste_entry` with
    `OnClash::Refuse` for each entry, builds the status of §2.10, and keeps on the
    clipboard the cut entries that did not move. Every pane is re-read, as today.
  - A `#[cfg(test)]` constructor on `crates/panex-tui/src/app.rs:App` (§2.13).
- **Scope, CI** (OQ-4, decided by the owner, 2026-12-10). The form below was settled in
  review round 1 of Phase 2.
  - A new file, `.github/workflows/core-windows.yml`, with exactly this content:

    ```yaml
    name: Core tests (Windows)

    on:
      push:
        branches: ['**']
        paths:
          - 'crates/panex-core/**'
          - 'Cargo.toml'
          - 'Cargo.lock'
          - '.github/workflows/core-windows.yml'
      workflow_dispatch:

    permissions:
      contents: read

    jobs:
      test:
        runs-on: windows-latest
        steps:
          - uses: actions/checkout@v4
          - uses: dtolnay/rust-toolchain@stable
          - run: cargo test -p panex-core --locked
    ```

  - Why each part of this form:
    - **`push` on every branch.** A phase's branch runs the job when it is pushed,
      before any merge, whether or not a pull request is opened.
    - **`branches: ['**']`.** Without a branch filter, a tag push would start the job
      too.
    - **`paths`.** A push that changes only TUI or GUI files does not start it.
    - **`windows-latest` and `dtolnay/rust-toolchain@stable`.** The release
      workflows build Windows on the same runner and toolchain.
    - **`--locked`.** It builds the committed lockfile.
    - **Core only.** The owner decided on core's tests, and the TUI's tests need a
      `PATH` with no oko (§2.13).
  - **It starts nothing else.** Its permissions are read-only, and it pushes nothing
    and makes no tag. `release.yml` and `release-tui.yml` start only on a `v*` or
    `tui-v*` tag, or by hand. `deploy-site.yml` starts only on a push to `main` that
    touches the site's paths.
  - **The older tests it runs.** It is the first workflow to run any test on Windows.
    The core tests that already exist and compile there are Phase 1's five that are
    not `#[cfg(unix)]`: gates 1, 2, 6, 7 and 8 of `copy_move_tests`. The module
    `tests` is macOS and Linux only, and `config.rs` has no tests.
  - **Its run is part of this phase's exit gate (gate 12)** (decided by the owner,
    2026-12-10). The release after this phase waits on it as well (§2.14).
- **Exit gate:**
  1. Core, names: every row of §2.4's table, each as a test in a temp folder. A taken
     `(2)` gives `(3)`. On a case-insensitive volume (detected at run time),
     `REPORT (2).TXT` makes `report (2).txt` taken. Unix: a dangling link named
     `report (2).txt` makes it taken.
  2. Core, own folder: copying `x.txt` gives `Renamed(.../x (2).txt)` with equal
     bytes, `x.txt` unchanged; a folder gives `F (2)` with an equal tree, `F`
     unchanged; a cut gives `AlreadyHere` and the folder's listing is unchanged.
  3. Core, inside itself: `copy_entry`, `move_entry` and `paste_entry` of `F` into
     `F` and into `F/sub` are `Err`, and `F`'s tree is unchanged. Unix: a copy of a
     link to `F` into `F/sub` is `Err`, and a cut of that link into `F/sub` is
     `Placed`; a copy of a link `P/L → P` into `P` is `Err` and nothing is made.
  4. Core, clash: a file and a folder each, in another folder: `Clash`, both sides
     unchanged (no merge: a file only in the destination folder is still there, a file
     only in the source is not added). Unix: a dangling link at the name: `Clash`, and
     its target is not created.
  5. Core, the primitives refuse a clash (OQ-2): `copy_entry` and `move_entry` of a
     file onto a same-named file in another folder, and of a folder onto a same-named
     folder, are `Err` naming the clash, and both sides are unchanged byte for byte.
     `move_entry` onto a hard link of the source in another folder is `Err` naming the
     clash, and the source is still in its folder. `copy_entry` onto a hard link of
     the source in another folder is `Err`, and the source keeps its bytes. On Unix
     the message is Phase 1's; elsewhere it is the clash's, because `same_entry` does
     not see hard links there (OQ-4). The hard-link cases run on every platform; a
     test that compares the clash text builds the expected `{dest_dir}` with
     `Path::join`, so Windows' separators match. Unix:
     `copy_entry` onto a dangling link at the name is `Err`, and the link's target is
     not created.
  6. TUI: two panes on the same temp folder; `y`, `p` on `x.txt`: both panes list
     `x.txt` and `x (2).txt` with equal sizes; status `Pasted as x (2).txt`.
  7. TUI: `x`, `p` in the same folder: status `Already here: x.txt`, the clipboard
     still holds the cut. Folder pasted into itself: the status contains
     `Cannot paste 'F' inside itself`, `F` unchanged.
  8. TUI: pane A on folder P, pane B on folder Q; cut `a.txt` in A, paste in B: A no
     longer lists it, B does.
  9. TUI: three items pasted into a folder holding one of their names: status
     `Pasted 2 item(s); 1 skipped: name taken`, the taken entry unchanged.
  10. On the last commit: `cargo check --workspace` passes; the test command of §2.13
      passes; the `App::new()` count of §2.13 is at most 22; `spec-lint` reports 0
      errors, so each rule file of §2.15 row 2 is within its cap.
  11. **Test first.** Gate 5's cases, except `copy_entry` onto a hard link (Phase 1
      already refuses it on Unix; it lands with the fix), and the `copy_entry` and
      `move_entry` cases of gate 3, land as tests in one commit before any new code.
      They sit in test functions of their own, because the `paste_entry` cases cannot
      compile yet. On that commit,
      the test command of §2.13 with `--no-fail-fast` added fails exactly those tests
      and nothing else, in both crates. Its commit message quotes each failing test's
      name and assertion message. A second person reproduces it by checking out that
      commit and running the command.
  12. **Windows.** After the phase's push, the run of `core-windows.yml` on the
      pushed head commit concludes `success`. Check it with
      `gh run list --workflow core-windows.yml --branch <branch> --json databaseId,headSha,conclusion`,
      and put the run's id in the Measured block. What to do if the run fails depends
      on what failed:
      - **A test Phase 2 adds.** Fix the code, or the test's own platform assumption
        (a path's spelling, say). Do not change what the test asserts about files
        and errors. Do not make a failing test Unix-only after the fact: which tests
        are Unix-only is fixed in the scope above. Push again; the gate is the run on
        the new head.
      - **An older test** (Phase 1's gates 1, 2, 6, 7 or 8). Phase 2 does not ship.
        The build does not change that test, or Phase 1's code for it. It stops and
        gives the owner the run's log: the failure would mean Phase 1's guard does
        not guard on Windows, and what to do about that is a decision (OQ-4).
      - **The job itself**, failing before any test runs (toolchain, runner). Fix
        the workflow file within the form above, and push again.
  13. `git diff --name-only main...HEAD` lists only files under
      `crates/panex-core/`, `crates/panex-tui/`, `rules/` and `specs/`, plus
      `.github/workflows/core-windows.yml` and `CLAUDE.md`. Nothing under
      `src-tauri/`, `src/` or `site/`, and no other workflow.
- **Predictions.** Measured on `main` at `4a0fdbc` in review round 1 of Phase 2, with
  a throwaway program that called core's `copy_entry` and `move_entry` in a temp
  folder.
  - **Gate 3's `copy_entry` and `move_entry` cases fail today.** Each nests `F` until
    `File name too long`, about 470 levels on APFS. The move's rename fails, and its
    copy fallback nests the same way. It keeps the source, and the nested copies stay.
  - **Gate 5 fails today on every case but one:**
    - a file is overwritten, and a folder merged, by copy and by move;
    - the copy onto a dangling link writes the link's target;
    - the move onto a hard link returns `Ok` and moves nothing;
    - the exception: the copy onto a hard link returns Phase 1's error, so on Unix
      that case already passes, and it is not in gate 11's commit.
  - **So gate 11's commit fails exactly its tests.**
  - **Gate 6 fails today,** but not as the spec said before this review. No
    `x (2).txt` is made, and the status is `Paste errors: Cannot copy 'x.txt' onto
    itself`. `x.txt` keeps its bytes, because Phase 1 shipped.
  - **Gates 7 and 9 describe what today's paste gets wrong:**
    - a same-folder cut reports `Pasted 1 item(s)` and clears the clipboard;
    - a folder pasted into itself nests;
    - three items with one name taken report `Pasted 3 item(s)` and overwrite it.
  - **Gate 8 passes on today's code:** a cut between folders works. It guards against
    a regression.
  - **Gates 1, 2 and 4, and gate 3's `paste_entry` cases,** use new API and pass only
    after.
  - **Existing tests:** exactly one changes outcome, Phase 1's gate-5 test, by the edit
    stated in scope.
  - **On Windows,** Phase 1's gates 1, 2, 6, 7 and 8 pass. This one is not measured:
    they compare paths by `canonicalize`, which gives both sides in the same form
    there.
  - **Rules:** `core-fs.md` gets shorter, because Copy and Move leave it.
  - **The GUI:** §2.12's rows G2 and G4–G7 change with this phase, and no gate verifies
    them.
- **Close-out:** §2.15 row 2: the split into `rules/core-paste.md` and
  `rules/tui-paste.md` (OQ-8), the README line, and the `CLAUDE.md` line on the
  Windows job; `docs/file-operations.md` untouched (OQ-7). Commits, in order:
  - gate 11's tests;
  - the core change, with Phase 1's gate-5 test edited;
  - the TUI change;
  - the workflow;
  - the rules and documentation.

  These make one push. Gate 12 is checked on that push. Once it passes, the shipped
  date goes into `phases[1]`, and what was measured goes in a Measured block under
  this phase. Both go in one commit that changes only this spec, pushed on its own:
  the date records a gate that only the push can run (decided by the owner,
  2026-12-10: the second push is accepted). The release of §2.14 follows
  this phase, with the owner's yes.
- **Measured, 2026-12-10** (appended at close-out; nothing above is changed):
  - **Gate 11, test first.** On the tests commit, §2.13's command with
    `--no-fail-fast` failed exactly gate 11's ten tests and nothing else: `panex-core`
    19 passed and 10 failed, `panex-tui` 79 passed and 1 ignored.
    - The first run did not get that far. `move_refuses_a_folder_into_itself`
      overflowed its stack, and the abort ended the whole core test binary before any
      result was printed. Cause: a test thread's default stack is 2 MiB, and the
      recursions over the nested tree, in a debug build, need more than that. The
      throwaway program behind the predictions ran on a main thread.
    - The four gate-3 cases were therefore moved onto a thread with a 64 MiB stack.
      What they assert did not change. The second run is the one recorded here, and
      the commit message says why.
  - **Gate 3 today: as predicted.** `copy_entry` and `move_entry` of `F`, into `F` and
    into `F/sub`, returned `Failed to create directory: File name too long (os error
    63)`, and `F` was changed. `F` then held 467 entries when the target was `F`, and
    312 when it was `F/sub`. The move kept its source. The depth of the nesting was
    not measured separately from those counts.
  - **Gate 5 today: as predicted**, on every case in gate 11:
    - a copy overwrote the file, and merged the folder: `only_src.txt` was added and
      `a.txt` was replaced;
    - a move replaced the file and removed the source; it merged the folder and
      removed the source folder;
    - the copy onto a dangling link created its target;
    - the move onto a hard link returned `Ok`, and the source stayed.
  - **Gates 6–9 were not measured on today's code.** Their tests need `App::for_test`,
    which comes with this phase. So these predictions are unmeasured: gate 6 fails
    today without truncation, gates 7 and 9 describe today's paste, and gate 8 passes
    today.
  - **Gates 1–10 and 13 pass on the last commit:**
    - `cargo check --workspace` passes;
    - `panex-core` 50 passed (19 before);
    - `panex-tui` 85 passed and 1 ignored (79 and 1 before);
    - the `App::new()` count is 22;
    - `spec-lint` reports 15 files, 0 errors and 0 warnings;
    - the branch's diff is `crates/panex-core/src/lib.rs`,
      `crates/panex-tui/src/{app,input}.rs`, `crates/panex-tui/README.md`, four rule
      files and `rules/INDEX.md`, `core-windows.yml` and `CLAUDE.md`.
  - **Existing tests: as predicted.** Only Phase 1's gate-5 test changed, by the edit
    in scope.
  - **Gate 12: run `48527854102`** of `core-windows.yml` on the pushed head concluded
    `success`.
    - It ran 31 tests: every `copy_move_tests` test that is not `#[cfg(unix)]`. Among
      them are Phase 1's gates 1, 2, 6, 7 and 8, which pass on Windows as predicted,
      and this phase's hard-link cases.
    - The run warns that `actions/checkout@v4` targets Node.js 20, which is
      deprecated and was forced onto Node.js 24. Both manifests warn that
      `package.homepage` is redundant. Neither warning failed the run.
  - **Rules: as predicted, `core-fs.md` got shorter:** 80 to 45 body lines. The other
    three:
    - `core-paste.md`: 87/100;
    - `tui-paste.md`: 56/80;
    - `tui-file-actions.md`: 70 to 51 of 70.
  - **The GUI rows of §2.12 (G2, G4–G7): not verified**, as predicted.

### Phase 3 — the clash question: keep both, replace into the trash, or skip

*OQ-1 decided B. Produces the observable: yes. After a clashing paste, every pane shows the
chosen result: both entries, the new one in place of the old, or nothing changed.*

*Scope, gates and predictions rewritten in review round 1 of Phase 3, 2026-12-10; the
design they build is §2.16.*

- **Scope, core** (`crates/panex-core/src/lib.rs`):
  - `OnClash` gains `KeepBoth` and `Replace`. `Pasted` gains `Replaced(String)`: the
    path the source now has, `dest_dir` joined with its name.
  - `pub fn paste_entry_with(source: &str, dest_dir: &str, kind: PasteKind, on_clash:
    OnClash, trash: &dyn Fn(&Path) -> Result<(), String>) -> Result<Pasted, String>`, as
    §2.16. `paste_entry` becomes `paste_entry_with(…, &move_to_trash)`, unchanged for
    `Refuse`.
  - `pub fn move_to_trash(path: &Path) -> Result<(), String>`, the wrapper over
    `lib.rs:delete_entry(_, false)` (§2.16).
  - A private `move_to(src, dest_path)`, the cut's counterpart of `lib.rs:copy_to`
    (§2.16).
  - Nothing changes in `copy_entry`, `move_entry` or `delete_entry`.
  - Tests go in `copy_move_tests`.
    - None makes a symlink, so none is `#[cfg(unix)]`, and all of them run on Windows.
    - Every Keep both and Replace call goes through `paste_entry_with` with a stand-in
      trash (§2.13, §2.16).
    - No assertion prints an absolute path (Phase 1's rule).
    - The helper `TempDir::show` matches `Pasted` exhaustively. Inside its own crate
      `#[non_exhaustive]` does not relax a match, so it gains a `Replaced` arm. No
      assertion changes.
- **Scope, TUI:**
  - `crates/panex-tui/src/app.rs:AppMode` gains a variant for the dialog. It holds the
    destination, the paste kind, the clashing sources' paths, the first pass's tally,
    the paste's item count and the selected button (§2.16 says why paths).
  - `crates/panex-tui/src/app.rs:App` gains its trash function,
    `Box<dyn Fn(&Path) -> Result<(), String>>`. `App::new` sets `move_to_trash`, and
    `App::for_test` a function returning `Err("No trash in tests")` (§2.13).
  - `crates/panex-tui/src/input.rs:paste_clipboard` runs pass 1 and opens the dialog
    (§2.16). A new key handler for the mode, dispatched from
    `input.rs:handle_key_event`, runs pass 2. The tally gains `replaced`, and
    `input.rs:paste_status` gets its texts.
  - `crates/panex-tui/src/ui.rs`: the dialog drawn beside `ui.rs:render_confirm_dialog`,
    and its hint in `ui.rs:render_status_bar`.
  - **One existing test changes, by design:** Phase 2's gate 9,
    `paste_tests::a_taken_name_is_skipped_and_the_rest_paste`.
    - Its `p` now opens the dialog, so the test presses `Esc` after `p`.
    - What it asserts stays, the status included
      (`Pasted 2 item(s); 1 skipped: name taken`), because the status after the dialog
      counts both passes.
    - The edit lands in the commit that adds the dialog. On today's code `Esc` in
      Normal mode clears the status, so the edited test fails there.
- **Exit gate:** gates 1–8 are tests: 1–4 in `copy_move_tests`, 5–8 in `paste_tests`.
  Each one in core runs for a copy and for a cut unless it says otherwise.
  1. **Core, Keep both**, with a stand-in trash.
     - Setup: `s/x.txt` and `s/F` (holding `a.txt` and `sub/b.txt`), into `d`, which
       holds its own `x.txt` and `F`.
     - Results: `Renamed(d/x (2).txt)` and `Renamed(d/F (2))`. Each new entry has its
       source's bytes or tree. `d/x.txt` and `d/F` are unchanged. The trash is empty.
     - After a copy the source is unchanged; after a cut it is gone from `s`.
  2. **Core, Replace**, with the stand-in: file over file, folder over folder, file
     over folder, folder over file. Each of the eight runs (four cases, as a copy and as
     a cut) has its own temp folder, and so its own `trash/`.
     - `Replaced(d/{name})`, and the name holds exactly the source's bytes or tree: a
       file only in the old folder is not there.
     - The old entry is at `trash/1/{name}` with its bytes or tree. No `{name} (2)`
       remains.
     - After a copy the source is unchanged; after a cut it is gone.
  3. **Core, Replace that fails**, a file copied onto a file.
     - A trash returning `Err("refused")` gives exactly
       `Err("Could not move 'x.txt' to the trash; the pasted copy is 'x (2).txt': refused")`.
     - A trash returning `Ok(())` that moves nothing gives exactly
       `Err("'x.txt' is still taken after moving it to the trash; the pasted copy is 'x (2).txt'")`.
       A step 3 that renames without checking fails this, because the rename replaces
       `d/x.txt` (F6).
     - In both, `d/x.txt` keeps its old bytes, and `d/x (2).txt` holds the new.
  4. **Core, the old entry holds the source.** `A/F` holds `keep.txt` and
     `sub/F/new.txt`. Replace `A/F/sub/F` into `A`:
     - A copy gives exactly `Err("Cannot replace 'F': the source is inside it")`.
       `A`'s tree is unchanged, and the trash is empty.
     - A cut gives `Replaced(A/F)`. `A/F` then holds exactly `new.txt`, and the trash
       holds the old `F`, with `keep.txt` and an empty `sub`.
  5. **TUI, three items, two clashing.**
     - Setup: two panes, on `S` (holding `a.txt`, `b.txt`, `c.txt`, reading `new`) and
       `D` (holding `b.txt`, `c.txt`, reading `old`). The stand-in is installed.
       `Ctrl+a`, `y`, `Tab`, `p`.
     - At that point: the mode is the dialog, its message is
       `2 items already exist here`, `D`'s pane lists `a.txt`, and the trash is empty.
     - Each of the following is its own test from that state. After each, the mode is
       Normal.
     - `k`, and `Enter` with nothing moved: `D` lists `a.txt`, `b (2).txt`, `b.txt`,
       `c (2).txt`, `c.txt`. `b.txt` and `c.txt` read `old`. Status
       `Pasted 3 item(s) (2 under a new name)`. The trash is empty.
     - `r`, and `→` `Enter`: `D` lists `a.txt`, `b.txt`, `c.txt`, all reading `new`.
       The trash holds two entries, reading `old`. Status `Pasted 1 item(s); 2 replaced`.
     - `s`, `Esc`, and `→` `→` `→` `Enter` (the selection stops at Skip): `D` lists
       `a.txt`, `b.txt`, `c.txt`, with `b.txt` and `c.txt` reading `old`. Status
       `Pasted 1 item(s); 2 skipped: name taken`. The trash is empty.
  6. **TUI, a cut of one item.** `b.txt` from `S` into `D`, which holds a `b.txt`; the
     stand-in is installed.
     - `r`: status `Replaced b.txt`. `S` no longer lists it, `D`'s `b.txt` reads `new`,
       and the clipboard is empty (none).
     - `Esc` instead: status `Skipped b.txt: the name is taken here`. The clipboard
       still holds `b.txt` as a cut.
  7. **TUI, `App::for_test`'s own trash.** The cut of gate 6, then `r`, with no
     stand-in installed.
     - Status:
       `Paste errors: Could not move 'b.txt' to the trash; the pasted copy is 'b (2).txt': No trash in tests`.
     - `D` lists `b (2).txt` (reading `new`) and `b.txt` (reading `old`). `S` no longer
       lists `b.txt`.
     - The clipboard is empty, because its source moved (§2.16).
  8. Phase 2's gate-9 test, edited as in scope, passes.
  9. **No test reaches the real trash.** Each hit below is recorded in the Measured
     block.
     - `grep -n 'delete_entry(\|move_to_trash' crates/panex-core/src/lib.rs crates/panex-tui/src/input.rs crates/panex-tui/src/app.rs`:
       every hit is above its file's first test module, the first line
       `grep -nE '^#\[cfg\((all\()?test'` finds: `lib.rs`'s module `tests` and
       `input.rs`'s first test module on `0505a14`. `app.rs` has none.
     - `grep -n 'OnClash::KeepBoth\|OnClash::Replace' crates/panex-core/src/lib.rs crates/panex-tui/src/input.rs`:
       every hit below that line is an argument of a `paste_entry_with(` call whose
       trash is a stand-in.
     - `grep -n "Char('p')\|Char('v')\|paste_clipboard(" crates/panex-tui/src/*.rs`:
       every hit in a test module is in a test that builds its `App` with
       `App::for_test`.
  10. On the last commit:
      - `cargo check --workspace` passes;
      - the test command of §2.13 passes;
      - the `App::new()` count of §2.13 is at most 22;
      - `spec-lint` reports 0 errors, so each rule file of §2.15 row 3 is within its
        cap; it lists `rules/core-replace.md`, which `rules/INDEX.md` names (OQ-9,
        decided by the owner, 2026-12-10).
  11. **Windows.** Phase 2's gate 12 applies to this phase: the run of
      `core-windows.yml` on the pushed head concludes `success`. It is checked with
      the same command, and the run's id goes in the Measured block. If the run fails,
      Phase 2's gate 12 says what to do, with two readings:
      - "a test Phase 2 adds" means a test this phase adds;
      - "an older test" means any test of Phases 1 and 2 compiled there.
  12. `git diff --name-only main...HEAD` lists only files under `crates/panex-core/`,
      `crates/panex-tui/`, `rules/` and `specs/`.
- **Predictions.** Measured on `0505a14` in review round 1 of Phase 3: `panex-core` 50
  passed; `panex-tui` 85 passed and 1 ignored; `cargo check --workspace` passes;
  `App::new()` count 22.
  - **No test-first commit.** Every test of gates 1–7 needs API or a mode that does not
    exist yet, so none compiles on today's code.
  - **Existing tests.** Exactly one changes outcome: Phase 2's gate-9 test, by the edit
    in scope. `TempDir::show` gains an arm. Every other test of both crates passes
    unchanged, Phase 2's gate 5 included, because the primitives still refuse every
    clash.
  - **Gate 9's searches** hit `lib.rs:delete_entry`, `lib.rs:paste_entry`,
    `input.rs:confirm_execute`, `app.rs:App::new`, and the new `move_to_trash`, all
    outside test modules. Unmeasured.
  - **Windows.** Phase 3's core tests pass there. Unmeasured. The stand-in and the
    swap rename a file or a folder to a free name on one volume, which Windows allows.
  - **Rules**, body lines against cap, measured, then predicted:
    - `core-replace.md`, new → about 45/60;
    - `core-paste.md` 87/100 → about 89, because Keep both, Replace and the trash go
      to `core-replace.md` (OQ-9, decided by the owner, 2026-12-10);
    - `tui-paste.md` 56/80 → about 72;
    - `tui-keys.md` 90/100 → about 94;
    - `tui-render.md` 85/90 → about 88;
    - `tui-loop-and-state.md` 65/80 → about 67.

    `tui-paste.md` has the least room that no split relieves. If it would pass 80, the
    build stops before its rules commit and asks the owner (OQ-9).
  - **The GUI** sees no change (§2.12).
- **Close-out:** §2.15 row 3. Commits, in order:
  - core: the API, `move_to`, the tests and `show`'s arm;
  - TUI: the dialog, its keys and drawing, the trash on `App`, the gate-9 edit, and
    the tests;
  - rules and README. These include the new `rules/core-replace.md` and
    `core-paste.md`'s pointer to it, made whatever the counts (OQ-9, decided by the
    owner, 2026-12-10). The commit also has `rules/INDEX.md`, regenerated with
    `spec-lint --write-index`.

  These make one push, and gate 11 runs on it. Then the shipped date goes into
  `phases[2]` and a Measured block under this phase, in a spec-only commit pushed on
  its own, as for Phase 2. Phase 3's release is a second one, after the owner's yes
  (§2.14). At that release, `crates/panex-tui/Cargo.toml` must name the 0.5.x of core
  that has `paste_entry_with`; it names 0.5.0 today, which lacks it.

<!--
The review record is a sibling file, not a section: it lives at
specs/reviews/px-001.md, append-only, one heading per round. See §7.
-->
