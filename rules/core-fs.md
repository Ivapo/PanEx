---
title: core-fs
sources:
  - crates/panex-core/src/lib.rs
covers: >
  The file operations of panex-core other than copy and move: listing, rename, delete and create, what each one does, and the error strings it returns.
max_lines: 80
generated: 2026-12-10
---

# Core file operations

All in `crates/panex-core/src/lib.rs`. Each returns `Result<_, String>`; paths are
strings, converted with `to_string_lossy`. Copy, move and paste are in `core-paste`.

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

Rename and delete test existence with `exists()`, which follows symlinks, so a broken
link is reported as not existing.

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
