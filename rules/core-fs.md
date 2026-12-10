---
title: core-fs
sources:
  - crates/panex-core/src/lib.rs
covers: >
  The file operations of panex-core: what each one does, the error strings it returns, and how it behaves on overwrite and across volumes.
max_lines: 80
generated: 2026-12-10
---

# Core file operations

All in `crates/panex-core/src/lib.rs`. Each returns `Result<_, String>`; paths are
strings, converted with `to_string_lossy`.

## Listing

- `lib.rs:read_directory` returns `name`, `path`, `is_dir`, `size`, `modified` per entry,
  folders first, then by lowercased name. Dotfiles are included.
- It does not follow symlinks: a link to a folder has `is_dir: false`.
- `size` is disk usage (`blocks * 512`) on Unix and file length elsewhere
  (`lib.rs:disk_size`). `modified` is Unix seconds, 0 when unavailable.
- One entry whose metadata cannot be read fails the whole listing.
- Errors: `Not a directory: {path}`, `Failed to read directory: {e}`,
  `Failed to read entry: {e}`, `Failed to read metadata: {e}`.
- `lib.rs:calculate_directory_size` sums `disk_size` of the non-folders below, skipping what it
  cannot read and not following links. Error: `Not a directory: {path}`.

Rename, delete, copy and move test existence with `exists()`, which follows symlinks, so
a broken link is reported as not existing.

## Copy (`lib.rs:copy_entry`)

- The destination is `dest_dir` plus the source's file name; that path is returned.
- **A destination that is the source** is refused before any write:
  `Cannot copy '{name}' onto itself`: the name is taken (`symlink_metadata`) by the same
  entry (`lib.rs:same_entry`: `(dev, ino)` on Unix, else `lib.rs:same_entry_by_path`,
  blind to hard links). So its own folder however spelled, a link to the source, or a
  hard link of it elsewhere; never a dangling link.
- Nothing else is checked: not an existing destination, nor one inside the source.
- File onto a file: overwritten, nothing asked or trashed.
- Folder onto a folder: merged; same-named files are overwritten, others stay.
- File onto a folder, or folder onto a file: error.
- **A folder into itself or a descendant** copies its own copy, nesting folders until a
  filesystem call fails. What was made stays.
- Symlinks are followed: a link is copied as its target's content. A broken link inside a
  folder stops the copy there.
- The first failure aborts; nothing is rolled back.
- Errors: `Source does not exist: {source}`, `Destination is not a directory: {dest_dir}`,
  `Cannot determine file name`, `Cannot copy '{name}' onto itself`,
  `Failed to create directory: {e}`, `Failed to read source directory: {e}`,
  `Failed to read entry: {e}`, `Failed to copy file: {e}`.

## Move (`lib.rs:move_entry`)

- Into the source's own folder (parent and `dest_dir` canonicalize equal) it returns
  `dest_dir` plus the name, renaming and copying nothing; a failed canonicalize: not own.
- Else `fs::rename` there, which on Unix silently replaces a file with a file, or an
  empty folder with a folder.
- On **any** rename error (another volume, a non-empty folder in the way, no permission)
  it runs `copy_entry`, then removes the source; a copy refusal keeps the source, as for
  `A/F` moved into `B` where `B/F` is a link to `A/F`.
- So moving a folder onto a non-empty folder of the same name merges the two.
- A folder moved into its own subtree nests as in copy, fails, and keeps the source.
- Errors: those of copy, and `Copied but failed to remove source: {e}`.

## Rename (`lib.rs:rename_entry`)

- The destination is the source's parent joined with `new_name`, which is not checked: a
  `/` or `..` in it moves the entry, and an absolute path replaces the parent.
- An existing destination gives `A file named '{new_name}' already exists`. That includes
  the current name, and on a case-insensitive volume a change of case only.
- Other errors: `Path does not exist: {path}`, `Cannot determine parent directory`,
  `Failed to rename: {e}`.

## Delete (`lib.rs:delete_entry`)

- `permanent: false` moves to the trash with the `trash` crate, on macOS with
  `DeleteMethod::NsFileManager`. Error: `Failed to move to trash: {e}`.
- `permanent: true` removes the file or tree. Error: `Failed to delete: {e}`.
- Missing: `Path does not exist: {path}`.

## Create

- `lib.rs:create_file` makes an empty file: `A file named '{name}' already exists`,
  `Failed to create file: {e}`.
- `lib.rs:create_folder` makes one level: `A folder named '{name}' already exists`,
  `Failed to create folder: {e}`.
- `name` is not checked; it may hold separators or be absolute.
