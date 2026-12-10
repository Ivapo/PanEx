---
title: core-paste
sources:
  - crates/panex-core/src/lib.rs
covers: >
  Copy, move and paste in panex-core: when a destination is the source, its own folder, inside the source or a clash, the names a copy into its own folder gets, and what each writes or refuses, with every error string.
max_lines: 100
generated: 2026-12-10
---

# Copy, move and paste

All in `crates/panex-core/src/lib.rs`. `lib.rs:copy_entry` and `lib.rs:move_entry` place
the source under its own name in `dest_dir` and return that path; `lib.rs:paste_entry` is
the paste policy and returns a `lib.rs:Pasted`. Errors are strings; `{dest_dir}` is the
argument as passed, `{name}` the source's file name.

## The rules, one private function each

Every function that applies a rule calls the same one, so the three cannot disagree.

- **Taken** (`lib.rs:taken`): `symlink_metadata` succeeds. A dangling link takes a name,
  and on a case-insensitive volume so does a name differing only in case.
- **The same entry** (`lib.rs:same_entry`): equal `(dev, ino)` of `fs::metadata` on Unix;
  elsewhere `lib.rs:same_entry_by_path`, equal `canonicalize`, which does not see hard
  links. An error on either path, as on a dangling link, means not the same.
- **Own folder** (`lib.rs:own_folder`): the source's parent and `dest_dir` canonicalize
  equal. The source itself is not resolved. A failed canonicalize: not own.
- **Inside itself** (`lib.rs:inside_itself`): the source is a folder and the canonical
  `dest_dir` starts with it, per path component (`notes` into `notes-old` is not inside).
  A copy follows links: the source is canonicalized, so a link to a folder is a folder. A
  move takes the source as named: its canonical parent joined with its name, and a link
  is never a folder. Any error: not inside.
- **Free name** (`lib.rs:free_name`): the first `name (N)` not taken, N from 2 to 9999.
  A file is split by `file_stem` and `extension`: `report (2).txt`, `archive.tar (2).gz`,
  `.zshrc (2)`, `.config (2).json`, `notes (2)`. A folder is never split: `v1.2 (2)`. An
  existing ` (N)` is not parsed: `report (2) (2).txt`. None free:
  `No free name for '{name}' in {dest_dir}`.

## Copy (`lib.rs:copy_entry`)

Checks, in order, before any write:

1. `Source does not exist: {source}` (by `exists()`, so a broken link does not exist),
   `Destination is not a directory: {dest_dir}`, `Cannot determine file name`.
2. The name is taken by the same entry: `Cannot copy '{name}' onto itself`. That is its
   own folder however spelled, a link to the source, or, on Unix, a hard link of it in
   another folder.
3. Inside itself, links followed: `Cannot paste '{name}' inside itself`.
4. Taken: `'{name}' already exists in {dest_dir}`. Off Unix, a hard link of the source in
   another folder lands here. Nothing is overwritten and no folder is merged.

Then `lib.rs:copy_to` writes: a file with `fs::copy`, a folder with
`lib.rs:copy_dir_recursive`, which makes each level with `create_dir`, so a folder that
appeared since the check fails rather than merges.

- Symlinks are followed: a link is copied as its target's content. A broken link inside a
  folder stops the copy there. A link inside the folder pointing at it or above nests
  until a filesystem call fails.
- The first failure aborts; nothing is rolled back.
- Write errors: `Failed to create directory: {e}`, `Failed to read source directory: {e}`,
  `Failed to read entry: {e}`, `Failed to copy file: {e}`.

## Move (`lib.rs:move_entry`)

Checks, in order, before any write:

1. The three of copy's step 1.
2. Into its own folder it returns `dest_dir` plus the name, renaming and copying nothing.
3. Inside itself, as named: `Cannot paste '{name}' inside itself`. A link moved into a
   folder its target contains is allowed: it nests nothing.
4. Taken: `'{name}' already exists in {dest_dir}`, before `fs::rename`, which would
   replace a file silently. A link to the source, or a hard link of it, in another folder
   is a clash too.

Then `fs::rename`. On **any** rename error (another volume, no permission) it runs
`copy_entry`, whose own checks apply, then removes the source; a copy refusal or failure
keeps the source, and is reported in copy's words. Also
`Copied but failed to remove source: {e}`.

## Paste (`lib.rs:paste_entry`)

`paste_entry(source, dest_dir, kind, on_clash)`, with `lib.rs:PasteKind` `Copy` or `Cut`
and `lib.rs:OnClash` `Refuse`. `OnClash` and `Pasted` are `#[non_exhaustive]`.

1. The three of copy's step 1.
2. Inside itself (a copy follows links, a cut takes the source as named): `Err`,
   `Cannot paste '{name}' inside itself`. This comes before own folder, so a link `P/L`
   to `P`, copied into `P`, is refused rather than renamed and nested.
3. Own folder: a copy is written by `copy_to` at the free name, `Renamed(new path)`; a cut
   is `AlreadyHere`, and nothing is done.
4. Taken: `Clash(taken path)`, and nothing is written.
5. Otherwise `copy_entry` or `move_entry`: `Placed(path)`, or their error.

Checks and writes are separate calls: another program writing the folder in between is
not guarded against.
