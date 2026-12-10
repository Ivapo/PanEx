pub mod config;

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Serialize, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: u64,
}

pub fn get_home_dir() -> Result<String, String> {
    dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine home directory".to_string())
}

pub fn read_directory(path: &str) -> Result<Vec<FileEntry>, String> {
    let dir_path = Path::new(path);
    if !dir_path.is_dir() {
        return Err(format!("Not a directory: {}", path));
    }

    let mut entries = Vec::new();

    let read_dir = fs::read_dir(dir_path).map_err(|e| format!("Failed to read directory: {}", e))?;

    for entry in read_dir {
        let entry = entry.map_err(|e| format!("Failed to read entry: {}", e))?;
        let metadata = entry
            .metadata()
            .map_err(|e| format!("Failed to read metadata: {}", e))?;

        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        entries.push(FileEntry {
            name: entry.file_name().to_string_lossy().to_string(),
            path: entry.path().to_string_lossy().to_string(),
            is_dir: metadata.is_dir(),
            size: disk_size(&metadata),
            modified,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

pub fn rename_entry(path: &str, new_name: &str) -> Result<(), String> {
    let source = PathBuf::from(path);
    if !source.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let parent = source
        .parent()
        .ok_or_else(|| "Cannot determine parent directory".to_string())?;
    let dest = parent.join(new_name);

    if dest.exists() {
        return Err(format!("A file named '{}' already exists", new_name));
    }

    fs::rename(&source, &dest).map_err(|e| format!("Failed to rename: {}", e))
}

pub fn open_entry(path: &str) -> Result<(), String> {
    open_entry_with_app(path, None)
}

/// Open a file with a specific application, or the system default if None.
pub fn open_entry_with_app(path: &str, app: Option<&str>) -> Result<(), String> {
    let target = std::path::PathBuf::from(path);
    if !target.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if let Some(app_name) = app {
            cmd.args(["-a", app_name]);
        }
        cmd.arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open: {}", e))?;
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(app_name) = app {
            std::process::Command::new(app_name)
                .arg(path)
                .spawn()
                .map_err(|e| format!("Failed to open with {}: {}", app_name, e))?;
        } else {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", path])
                .spawn()
                .map_err(|e| format!("Failed to open: {}", e))?;
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(app_name) = app {
            std::process::Command::new(app_name)
                .arg(path)
                .spawn()
                .map_err(|e| format!("Failed to open with {}: {}", app_name, e))?;
        } else {
            std::process::Command::new("xdg-open")
                .arg(path)
                .spawn()
                .map_err(|e| format!("Failed to open: {}", e))?;
        }
    }

    Ok(())
}

/// Get the file extension (without dot) from a path.
pub fn get_extension(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_string())
}

pub fn delete_entry(path: &str, permanent: bool) -> Result<(), String> {
    let target = PathBuf::from(path);
    if !target.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    if permanent {
        if target.is_dir() {
            fs::remove_dir_all(&target).map_err(|e| format!("Failed to delete: {}", e))
        } else {
            fs::remove_file(&target).map_err(|e| format!("Failed to delete: {}", e))
        }
    } else {
        {
            #[cfg(target_os = "macos")]
            {
                use trash::macos::{DeleteMethod, TrashContextExtMacos};
                use trash::TrashContext;
                let mut ctx = TrashContext::default();
                ctx.set_delete_method(DeleteMethod::NsFileManager);
                ctx.delete(&target).map_err(|e| format!("Failed to move to trash: {}", e))
            }
            #[cfg(not(target_os = "macos"))]
            {
                trash::delete(&target).map_err(|e| format!("Failed to move to trash: {}", e))
            }
        }
    }
}

pub fn copy_entry(source: &str, dest_dir: &str) -> Result<String, String> {
    let src = PathBuf::from(source);
    if !src.exists() {
        return Err(format!("Source does not exist: {}", source));
    }
    let dest = PathBuf::from(dest_dir);
    if !dest.is_dir() {
        return Err(format!("Destination is not a directory: {}", dest_dir));
    }

    let file_name = src
        .file_name()
        .ok_or_else(|| "Cannot determine file name".to_string())?;
    let dest_path = dest.join(file_name);

    // `fs::copy` onto its own source truncates it and succeeds, however the
    // destination reaches it: its own folder, a link to that folder, a hard
    // link. Refuse before any write.
    if taken(&dest_path) && same_entry(&src, &dest_path) {
        return Err(format!(
            "Cannot copy '{}' onto itself",
            file_name.to_string_lossy()
        ));
    }
    if inside_itself(&src, &dest, true) {
        return Err(inside_itself_error(file_name));
    }
    if taken(&dest_path) {
        return Err(clash_error(file_name, dest_dir));
    }

    copy_to(&src, &dest_path)?;
    Ok(dest_path.to_string_lossy().to_string())
}

/// How a paste places its entry: a copy, or a move after a cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteKind {
    Copy,
    Cut,
}

/// What a paste does when the name is taken in another folder.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnClash {
    /// Leave both entries as they are and report `Pasted::Clash`.
    Refuse,
}

/// What `paste_entry` did. Paths are `dest_dir` joined with a name.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pasted {
    /// Placed under its own name; the new path.
    Placed(String),
    /// A copy into its own folder, placed under a new name; the new path.
    Renamed(String),
    /// A cut into its own folder: nothing to do, nothing done.
    AlreadyHere,
    /// The name is taken in the destination; nothing done. The taken path.
    Clash(String),
}

/// Paste `source` into `dest_dir`: the paste policy, in one place.
///
/// Checked in this order, before any write: the source exists, `dest_dir` is
/// a folder, the name; a folder pasted inside itself is an error (a copy
/// follows links, a cut takes the source as named); into its own folder a
/// copy is made under the first free `name (N)` and a cut is already here;
/// a taken name is a clash; anything else goes to `copy_entry` or
/// `move_entry`, whose own checks apply too.
pub fn paste_entry(
    source: &str,
    dest_dir: &str,
    kind: PasteKind,
    on_clash: OnClash,
) -> Result<Pasted, String> {
    let src = PathBuf::from(source);
    if !src.exists() {
        return Err(format!("Source does not exist: {}", source));
    }
    let dest = PathBuf::from(dest_dir);
    if !dest.is_dir() {
        return Err(format!("Destination is not a directory: {}", dest_dir));
    }
    let file_name = src
        .file_name()
        .ok_or_else(|| "Cannot determine file name".to_string())?;

    if inside_itself(&src, &dest, kind == PasteKind::Copy) {
        return Err(inside_itself_error(file_name));
    }

    if own_folder(&src, &dest) {
        return match kind {
            PasteKind::Copy => {
                let new_path = free_name(&dest, file_name, src.is_dir(), dest_dir)?;
                copy_to(&src, &new_path)?;
                Ok(Pasted::Renamed(new_path.to_string_lossy().to_string()))
            }
            PasteKind::Cut => Ok(Pasted::AlreadyHere),
        };
    }

    let dest_path = dest.join(file_name);
    if taken(&dest_path) {
        return match on_clash {
            OnClash::Refuse => Ok(Pasted::Clash(dest_path.to_string_lossy().to_string())),
        };
    }

    let placed = match kind {
        PasteKind::Copy => copy_entry(source, dest_dir)?,
        PasteKind::Cut => move_entry(source, dest_dir)?,
    };
    Ok(Pasted::Placed(placed))
}

fn inside_itself_error(name: &std::ffi::OsStr) -> String {
    format!("Cannot paste '{}' inside itself", name.to_string_lossy())
}

fn clash_error(name: &std::ffi::OsStr, dest_dir: &str) -> String {
    format!("'{}' already exists in {}", name.to_string_lossy(), dest_dir)
}

/// Whether a name is taken: anything there, a dangling link included, and on
/// a case-insensitive volume a name that differs only in case.
fn taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Whether `dest` is the folder `src` is in, however either is spelled. The
/// source itself is not resolved. If either side fails to canonicalize, no.
fn own_folder(src: &Path, dest: &Path) -> bool {
    match (src.parent().map(fs::canonicalize), fs::canonicalize(dest)) {
        (Some(Ok(parent)), Ok(dest_canon)) => parent == dest_canon,
        _ => false,
    }
}

/// Whether `src` is a folder and `dest` is that folder or below it, compared
/// per path component. With `follow_links` the source is resolved, as a copy
/// does; without, it is taken as named, as a move does, so a link is never a
/// folder. Any error means no.
fn inside_itself(src: &Path, dest: &Path, follow_links: bool) -> bool {
    let source = if follow_links {
        if !src.is_dir() {
            return false;
        }
        fs::canonicalize(src)
    } else {
        let is_dir = fs::symlink_metadata(src).map(|m| m.is_dir()).unwrap_or(false);
        let (Some(parent), Some(name), true) = (src.parent(), src.file_name(), is_dir) else {
            return false;
        };
        let parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        fs::canonicalize(parent).map(|p| p.join(name))
    };
    match (source, fs::canonicalize(dest)) {
        (Ok(source), Ok(dest)) => dest.starts_with(source),
        _ => false,
    }
}

/// The first free `name (N)` in `dest`, N from 2. A file's name is split
/// before its last extension (`report (2).txt`, a leading dot is not one);
/// a folder's never is. Gives up after 9999.
fn free_name(
    dest: &Path,
    name: &std::ffi::OsStr,
    is_dir: bool,
    dest_dir: &str,
) -> Result<PathBuf, String> {
    let as_path = Path::new(name);
    let (stem, ext) = if is_dir {
        (name, None)
    } else {
        (as_path.file_stem().unwrap_or(name), as_path.extension())
    };
    for n in 2..=9999 {
        let mut candidate = std::ffi::OsString::from(stem);
        candidate.push(format!(" ({})", n));
        if let Some(ext) = ext {
            candidate.push(".");
            candidate.push(ext);
        }
        let path = dest.join(&candidate);
        if !taken(&path) {
            return Ok(path);
        }
    }
    Err(format!(
        "No free name for '{}' in {}",
        name.to_string_lossy(),
        dest_dir
    ))
}

/// Write a copy of `src` at `dest_path`, which the caller found free.
fn copy_to(src: &Path, dest_path: &Path) -> Result<(), String> {
    if src.is_dir() {
        copy_dir_recursive(src, dest_path)
    } else {
        fs::copy(src, dest_path)
            .map(|_| ())
            .map_err(|e| format!("Failed to copy file: {}", e))
    }
}

/// Whether two paths reach the same file or folder after following links.
/// Any error on either path, as on a dangling link, means no.
#[cfg(unix)]
fn same_entry(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

/// Elsewhere by canonical path, which does not see hard links.
#[cfg(not(unix))]
fn same_entry(a: &Path, b: &Path) -> bool {
    same_entry_by_path(a, b)
}

/// Compiled on every platform so that the non-Unix `same_entry` is tested
/// here, on Unix, where nothing else calls it.
#[cfg_attr(unix, allow(dead_code))]
fn same_entry_by_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<(), String> {
    // `create_dir`, not `create_dir_all`: a folder that appeared since the
    // caller found the name free fails here rather than being merged into.
    fs::create_dir(dest).map_err(|e| format!("Failed to create directory: {}", e))?;

    let entries =
        fs::read_dir(src).map_err(|e| format!("Failed to read source directory: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read entry: {}", e))?;
        let entry_dest = dest.join(entry.file_name());

        if entry.path().is_dir() {
            copy_dir_recursive(&entry.path(), &entry_dest)?;
        } else {
            fs::copy(entry.path(), &entry_dest)
                .map_err(|e| format!("Failed to copy file: {}", e))?;
        }
    }

    Ok(())
}

pub fn calculate_directory_size(path: &str) -> Result<u64, String> {
    let dir_path = Path::new(path);
    if !dir_path.is_dir() {
        return Err(format!("Not a directory: {}", path));
    }

    fn walk(dir: &Path) -> u64 {
        let mut total: u64 = 0;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_dir() {
                        total += walk(&entry.path());
                    } else {
                        total += disk_size(&meta);
                    }
                }
            }
        }
        total
    }

    Ok(walk(dir_path))
}

/// Returns actual disk usage (blocks * 512) on Unix, logical size on Windows.
#[cfg(unix)]
fn disk_size(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.blocks() * 512
}

#[cfg(not(unix))]
fn disk_size(meta: &fs::Metadata) -> u64 {
    meta.len()
}

pub fn create_file(dir: &str, name: &str) -> Result<(), String> {
    let path = Path::new(dir).join(name);
    if path.exists() {
        return Err(format!("A file named '{}' already exists", name));
    }
    fs::File::create(&path).map_err(|e| format!("Failed to create file: {}", e))?;
    Ok(())
}

pub fn create_folder(dir: &str, name: &str) -> Result<(), String> {
    let path = Path::new(dir).join(name);
    if path.exists() {
        return Err(format!("A folder named '{}' already exists", name));
    }
    fs::create_dir(&path).map_err(|e| format!("Failed to create folder: {}", e))?;
    Ok(())
}

pub fn open_in_terminal(path: &str) -> Result<(), String> {
    let dir = Path::new(path);
    if !dir.is_dir() {
        return Err(format!("Not a directory: {}", path));
    }

    #[cfg(target_os = "macos")]
    {
        // Prefer iTerm2 if installed, fall back to Terminal.app
        let app = if Path::new("/Applications/iTerm.app").exists() {
            "iTerm"
        } else {
            "Terminal"
        };
        std::process::Command::new("open")
            .args(["-a", app, path])
            .spawn()
            .map_err(|e| format!("Failed to open terminal: {}", e))?;
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "cmd", "/K", &format!("cd /d {}", cmd_quote(path))])
            .spawn()
            .map_err(|e| format!("Failed to open terminal: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        // Try common terminal emulators in order
        let terminals = ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"];
        let mut launched = false;
        for term in &terminals {
            let result = if *term == "gnome-terminal" {
                std::process::Command::new(term)
                    .arg("--working-directory")
                    .arg(path)
                    .spawn()
            } else {
                std::process::Command::new(term)
                    .current_dir(path)
                    .spawn()
            };
            if result.is_ok() {
                launched = true;
                break;
            }
        }
        if !launched {
            return Err("No supported terminal emulator found".to_string());
        }
    }

    Ok(())
}

/// Open a terminal running a specific command (e.g., "hx /path/to/file").
pub fn open_in_terminal_with_command(command: &str, args: &[&str]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut full_cmd = build_shell_command(command, args);
        // Two quoting layers stack here: the shell that iTerm/Terminal feeds
        // the line to, handled above, and the AppleScript string literal the
        // line is embedded in, handled now. Escaping first would bury the
        // AppleScript backslashes inside the shell quotes, where they are
        // literal characters rather than escapes.
        full_cmd = applescript_escape(&full_cmd);

        let app = if Path::new("/Applications/iTerm.app").exists() {
            "iTerm"
        } else {
            "Terminal"
        };

        if app == "iTerm" {
            // Use AppleScript to open a new iTerm tab with the command
            let script = format!(
                r#"tell application "iTerm"
                    activate
                    tell current window
                        create tab with default profile
                        tell current session
                            write text "{}"
                        end tell
                    end tell
                end tell"#,
                full_cmd
            );
            std::process::Command::new("osascript")
                .args(["-e", &script])
                .spawn()
                .map_err(|e| format!("Failed to open iTerm: {}", e))?;
        } else {
            // Terminal.app via AppleScript
            let script = format!(
                r#"tell application "Terminal"
                    activate
                    do script "{}"
                end tell"#,
                full_cmd
            );
            std::process::Command::new("osascript")
                .args(["-e", &script])
                .spawn()
                .map_err(|e| format!("Failed to open Terminal: {}", e))?;
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut full_cmd = command.to_string();
        for arg in args {
            full_cmd.push(' ');
            full_cmd.push_str(&cmd_quote(arg));
        }
        std::process::Command::new("cmd")
            .args(["/C", "start", "cmd", "/K", &full_cmd])
            .spawn()
            .map_err(|e| format!("Failed to open terminal: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        let full_cmd = build_shell_command(command, args);
        let terminals = ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"];
        let mut launched = false;
        for term in &terminals {
            // Every one of these passes the words after the separator to
            // execvp, so `sh` has to be its own argument — folding it into one
            // string asks the terminal to exec a program named "sh -c ...".
            let result = if *term == "gnome-terminal" {
                std::process::Command::new(term)
                    .args(["--", "sh", "-c", &full_cmd])
                    .spawn()
            } else {
                std::process::Command::new(term)
                    .args(["-e", "sh", "-c", &full_cmd])
                    .spawn()
            };
            if result.is_ok() {
                launched = true;
                break;
            }
        }
        if !launched {
            return Err("No supported terminal emulator found".to_string());
        }
    }

    Ok(())
}

/// Quote one argument for a POSIX shell. Single quotes protect everything
/// except a single quote itself, which has to be closed, escaped, and reopened.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Join a command and its arguments into one line for a POSIX shell.
///
/// `command` comes from the user's config (`[open.tui]`) and is passed through
/// as a shell fragment, so an entry like `"nvim -R"` works as written. The
/// arguments are paths we supply, so those are quoted.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn build_shell_command(command: &str, args: &[&str]) -> String {
    let mut line = command.to_string();
    for arg in args {
        line.push(' ');
        line.push_str(&shell_quote(arg));
    }
    line
}

/// Make a finished command line safe inside an AppleScript string literal.
/// This is the outer of the two quoting layers, not a substitute for the inner
/// one — it says nothing about how a shell will later split the line.
#[cfg(target_os = "macos")]
fn applescript_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Quote one argument for `cmd.exe`. Windows filenames cannot contain `"`, so
/// wrapping is enough; the character is stripped rather than trusted.
#[cfg(target_os = "windows")]
fn cmd_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', ""))
}

pub fn move_entry(source: &str, dest_dir: &str) -> Result<String, String> {
    let src = PathBuf::from(source);
    if !src.exists() {
        return Err(format!("Source does not exist: {}", source));
    }
    let dest = PathBuf::from(dest_dir);
    if !dest.is_dir() {
        return Err(format!("Destination is not a directory: {}", dest_dir));
    }

    let file_name = src
        .file_name()
        .ok_or_else(|| "Cannot determine file name".to_string())?;
    let dest_path = dest.join(file_name);

    // Into its own folder, however spelled, a move is already done. Saying so
    // here keeps a failing rename from falling back to a copy onto the
    // source. If either side fails to canonicalize, it is not its own folder.
    if own_folder(&src, &dest) {
        return Ok(dest_path.to_string_lossy().to_string());
    }
    // The source as named: a link moved into a folder its target contains
    // nests nothing. If its rename fails, the copy fallback follows the link
    // and refuses on its own.
    if inside_itself(&src, &dest, false) {
        return Err(inside_itself_error(file_name));
    }
    // Before the rename, which replaces a file silently. A link to the
    // source, or a hard link of it, in another folder is a clash too.
    if taken(&dest_path) {
        return Err(clash_error(file_name, dest_dir));
    }

    // Try fast rename first (works on same volume)
    match fs::rename(&src, &dest_path) {
        Ok(()) => Ok(dest_path.to_string_lossy().to_string()),
        Err(_) => {
            // Cross-volume: copy then delete
            copy_entry(source, dest_dir)?;
            if src.is_dir() {
                fs::remove_dir_all(&src)
                    .map_err(|e| format!("Copied but failed to remove source: {}", e))?;
            } else {
                fs::remove_file(&src)
                    .map_err(|e| format!("Copied but failed to remove source: {}", e))?;
            }
            Ok(dest_path.to_string_lossy().to_string())
        }
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;

    /// The bug in #1: a path with spaces reached the target program as many
    /// arguments, because nothing ever quoted it for the shell.
    #[test]
    fn quotes_paths_containing_spaces() {
        let line = build_shell_command("mdview", &["/Users/me/A stochastic delay model.md"]);
        assert_eq!(line, "mdview '/Users/me/A stochastic delay model.md'");
    }

    /// An apostrophe has to close the quoting, escape itself, and reopen, or
    /// the line ends mid-string and the shell waits for a terminator.
    #[test]
    fn quotes_paths_containing_apostrophes() {
        assert_eq!(shell_quote("Ivan's notes.md"), r"'Ivan'\''s notes.md'");
    }

    /// Inside single quotes a backslash is a literal, so paths keep theirs.
    #[test]
    fn leaves_backslashes_alone_inside_shell_quotes() {
        assert_eq!(shell_quote(r"a\b"), r"'a\b'");
    }

    #[test]
    fn quotes_every_argument_separately() {
        let line = build_shell_command("diff", &["/tmp/a b", "/tmp/c d"]);
        assert_eq!(line, "diff '/tmp/a b' '/tmp/c d'");
    }

    /// The config value is the user's own shell fragment, so flags survive.
    #[test]
    fn passes_the_command_through_as_a_shell_fragment() {
        let line = build_shell_command("nvim -R", &["/tmp/a b.md"]);
        assert_eq!(line, "nvim -R '/tmp/a b.md'");
    }

    /// The assertions above say the line looks right. This one says a real
    /// shell agrees, which is the property the bug was actually about: with
    /// `printf '[%s]'`, one argument prints once and a split path prints once
    /// per fragment.
    fn one_argument_survives_a_real_shell(path: &str) {
        let line = build_shell_command("printf '[%s]'", &[path]);
        let out = std::process::Command::new("sh")
            .args(["-c", &line])
            .output()
            .expect("failed to run sh");
        assert_eq!(String::from_utf8_lossy(&out.stdout), format!("[{}]", path));
    }

    #[test]
    fn spaced_path_reaches_the_program_as_one_argument() {
        one_argument_survives_a_real_shell("/Users/me/A stochastic delay model.md");
    }

    #[test]
    fn apostrophed_path_reaches_the_program_as_one_argument() {
        one_argument_survives_a_real_shell("/Users/me/Ivan's notes.md");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn escapes_applescript_metacharacters() {
        assert_eq!(applescript_escape(r#"say "hi""#), r#"say \"hi\""#);
        assert_eq!(applescript_escape(r"a\b"), r"a\\b");
    }

    /// Order matters: the shell quotes go on first, then the whole line is
    /// escaped once for AppleScript. Backslashes in the path survive both.
    #[cfg(target_os = "macos")]
    #[test]
    fn layers_shell_quoting_inside_applescript_escaping() {
        let line = build_shell_command("hx", &[r"/tmp/a b\c"]);
        assert_eq!(applescript_escape(&line), r"hx '/tmp/a b\\c'");
    }

    /// The outer layer against the real AppleScript parser rather than our
    /// idea of it: what osascript hands back has to be the shell line we
    /// built, character for character, or the shell sees something else.
    #[cfg(target_os = "macos")]
    fn survives_applescript(command: &str, path: &str) {
        let line = build_shell_command(command, &[path]);
        let script = format!("return \"{}\"", applescript_escape(&line));
        let out = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .expect("failed to run osascript");
        assert!(
            out.status.success(),
            "osascript rejected {script:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim_end(), line);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn escaped_line_round_trips_through_applescript() {
        survives_applescript("mdview", "/Users/me/A stochastic delay model.md");
        survives_applescript("hx", "/tmp/Ivan's notes.md");
        survives_applescript("hx", r"/tmp/a b\c");
        survives_applescript("hx", "/tmp/a\"b");
    }
}

/// px-001 Phase 1: a copy is never written onto its own source. Every test
/// works in its own temp folder, and no assertion prints an absolute path:
/// errors are compared with the temp folder replaced by `<tmp>`, and files are
/// compared by content.
#[cfg(test)]
mod copy_move_tests {
    use super::*;

    /// A folder under the system temp dir, removed when the test ends.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("panex-core-{}-{}", tag, std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self, rel: &str) -> PathBuf {
            self.0.join(rel)
        }

        fn s(&self, rel: &str) -> String {
            self.path(rel).to_string_lossy().to_string()
        }

        fn mkdir(&self, rel: &str) {
            fs::create_dir_all(self.path(rel)).unwrap();
        }

        fn write(&self, rel: &str, text: &str) {
            fs::write(self.path(rel), text).unwrap();
        }

        fn read(&self, rel: &str) -> String {
            fs::read_to_string(self.path(rel))
                .unwrap_or_else(|e| format!("unreadable: {:?}", e.kind()))
        }

        /// The error of `r`, with the temp folder named `<tmp>`. The canonical
        /// form goes first: on macOS it holds the plain one (`/private/var`
        /// against `/var`).
        fn err<T>(&self, r: &Result<T, String>) -> Option<String> {
            r.as_ref().err().map(|e| {
                let mut e = e.clone();
                if let Ok(canon) = fs::canonicalize(&self.0) {
                    e = e.replace(canon.to_string_lossy().as_ref(), "<tmp>");
                }
                e.replace(self.0.to_string_lossy().as_ref(), "<tmp>")
            })
        }

        /// Every path below `rel`, relative to it, joined with `/`, sorted.
        /// What cannot be read is left out.
        fn tree(&self, rel: &str) -> Vec<String> {
            fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
                let Ok(entries) = fs::read_dir(dir) else { return };
                for entry in entries.flatten() {
                    let name = format!("{}{}", prefix, entry.file_name().to_string_lossy());
                    out.push(name.clone());
                    let is_dir = fs::symlink_metadata(entry.path())
                        .map(|m| m.is_dir())
                        .unwrap_or(false);
                    if is_dir {
                        walk(&entry.path(), &format!("{}/", name), out);
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.path(rel), "", &mut out);
            out.sort();
            out
        }
    }

    /// The clash error for `name` in the folder `rel` of the temp folder,
    /// with the temp folder named `<tmp>`. Built with `Path::join`, so the
    /// separator is the platform's, as in the error itself.
    fn clash(name: &str, rel: &str) -> Option<String> {
        Some(format!(
            "'{}' already exists in {}",
            name,
            Path::new("<tmp>").join(rel).display()
        ))
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn some(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    /// Gate 1.
    #[test]
    fn copy_refuses_a_file_into_its_own_folder() {
        let t = TempDir::new("gate1");
        t.mkdir("d");
        t.write("d/x.txt", "hello");
        let r = copy_entry(&t.s("d/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.read("d/x.txt")),
            (some("Cannot copy 'x.txt' onto itself"), "hello".to_string())
        );
    }

    /// Gate 2.
    #[test]
    fn copy_refuses_a_folder_into_its_own_parent() {
        let t = TempDir::new("gate2");
        t.mkdir("F/sub");
        t.write("F/a.txt", "hello");
        t.write("F/sub/b.txt", "world");
        let r = copy_entry(&t.s("F"), &t.0.to_string_lossy());
        assert_eq!(
            (t.err(&r), t.read("F/a.txt"), t.read("F/sub/b.txt")),
            (
                some("Cannot copy 'F' onto itself"),
                "hello".to_string(),
                "world".to_string()
            )
        );
    }

    /// Gate 3: the folder named through a symlink to it.
    #[cfg(unix)]
    #[test]
    fn copy_refuses_its_own_folder_through_a_symlink() {
        let t = TempDir::new("gate3");
        t.mkdir("d");
        t.write("d/x.txt", "hello");
        std::os::unix::fs::symlink(t.path("d"), t.path("alias")).unwrap();
        let r = copy_entry(&t.s("d/x.txt"), &t.s("alias"));
        assert_eq!(
            (t.err(&r), t.read("d/x.txt")),
            (some("Cannot copy 'x.txt' onto itself"), "hello".to_string())
        );
    }

    /// Gate 4: a hard link of the source in another folder.
    #[cfg(unix)]
    #[test]
    fn copy_refuses_a_hard_link_of_the_source() {
        let t = TempDir::new("gate4");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        fs::hard_link(t.path("s/x.txt"), t.path("d/x.txt")).unwrap();
        let r = copy_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.read("s/x.txt")),
            (some("Cannot copy 'x.txt' onto itself"), "hello".to_string())
        );
    }

    /// Gate 5: `B/F` is a link to `A/F`. The rename fails (F12), and the
    /// copy fallback must refuse rather than empty `A/F` and then remove it.
    #[cfg(unix)]
    #[test]
    fn move_of_a_folder_onto_a_link_to_itself_keeps_it() {
        let t = TempDir::new("gate5");
        t.mkdir("A/F");
        t.mkdir("B");
        t.write("A/F/a.txt", "hello");
        std::os::unix::fs::symlink(t.path("A/F"), t.path("B/F")).unwrap();
        let r = move_entry(&t.s("A/F"), &t.s("B"));
        let link = fs::symlink_metadata(t.path("B/F"))
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        assert_eq!(
            (t.err(&r), t.read("A/F/a.txt"), t.path("A/F").is_dir(), link),
            (some("'F' already exists in <tmp>/B"), "hello".to_string(), true, true)
        );
    }

    /// Gate 6.
    #[test]
    fn move_into_its_own_folder_is_a_no_op() {
        let t = TempDir::new("gate6");
        t.mkdir("d");
        t.write("d/x.txt", "hello");
        let r = move_entry(&t.s("d/x.txt"), &t.s("d"));
        let name = r
            .as_ref()
            .ok()
            .and_then(|p| Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()));
        assert_eq!(
            (t.err(&r), name, t.read("d/x.txt")),
            (None, some("x.txt"), "hello".to_string())
        );
    }

    /// Gate 7: an own-folder check that matches too much fails this.
    #[test]
    fn move_into_another_folder_moves() {
        let t = TempDir::new("gate7");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        let r = move_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.path("s/x.txt").exists(), t.read("d/x.txt")),
            (None, false, "hello".to_string())
        );
    }

    /// Gate 8.
    #[test]
    fn copy_into_another_folder_copies() {
        let t = TempDir::new("gate8");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        let r = copy_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.read("d/x.txt"), t.read("s/x.txt")),
            (None, "hello".to_string(), "hello".to_string())
        );
    }

    /// Gate 9: the comparison non-Unix `same_entry` uses. It follows links,
    /// says no on any error, and does not see a hard link, which is the
    /// Windows gap of px-001's OQ-4, recorded here as behaviour.
    #[cfg(unix)]
    #[test]
    fn same_entry_by_path_follows_links_not_hard_links() {
        let t = TempDir::new("gate9");
        t.mkdir("d");
        t.write("d/x.txt", "hello");
        std::os::unix::fs::symlink(t.path("d"), t.path("alias")).unwrap();
        std::os::unix::fs::symlink(t.path("nowhere"), t.path("dangling")).unwrap();
        fs::hard_link(t.path("d/x.txt"), t.path("hard.txt")).unwrap();
        let same = |a: &str, b: &str| same_entry_by_path(&t.path(a), &t.path(b));
        assert_eq!(
            (
                same("d/x.txt", "alias/x.txt"),
                same("dangling", "dangling"),
                same("dangling", "d/x.txt"),
                same("d/x.txt", "hard.txt"),
            ),
            (true, false, false, false)
        );
    }

    // px-001 Phase 2, gate 11: the cases of gates 3 and 5 that use only
    // `copy_entry` and `move_entry`, written before the fix.

    /// `F` holding `a.txt` and `sub/b.txt`.
    fn folder_f(t: &TempDir) {
        t.mkdir("F/sub");
        t.write("F/a.txt", "hello");
        t.write("F/sub/b.txt", "world");
    }

    /// Gate 3: `(error, tree unchanged, entries in the tree)`. A count, not
    /// the tree, so that a failure that nests hundreds of levels stays short.
    fn inside_itself_outcome(
        t: &TempDir,
        dest: &str,
        op: fn(&str, &str) -> Result<String, String>,
    ) -> (Option<String>, bool, usize) {
        folder_f(t);
        let before = t.tree("F");
        let r = op(&t.s("F"), &t.s(dest));
        let after = t.tree("F");
        (t.err(&r), after == before, after.len())
    }

    /// Runs a gate-3 case on a thread with a 64 MiB stack. Unguarded, a copy
    /// into itself nests about 470 levels before a filesystem call fails, and
    /// the recursions that make, list and remove that tree overflow a test
    /// thread's default stack in a debug build, which aborts every test.
    fn on_a_big_stack(
        tag: &'static str,
        dest: &'static str,
        op: fn(&str, &str) -> Result<String, String>,
    ) -> (Option<String>, bool, usize) {
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || {
                let t = TempDir::new(tag);
                inside_itself_outcome(&t, dest, op)
            })
            .unwrap()
            .join()
            .unwrap()
    }

    /// Gate 3.
    #[test]
    fn copy_refuses_a_folder_into_itself() {
        assert_eq!(
            on_a_big_stack("p2-copy-into-itself", "F", copy_entry),
            (some("Cannot paste 'F' inside itself"), true, 3)
        );
    }

    /// Gate 3.
    #[test]
    fn copy_refuses_a_folder_into_a_folder_inside_it() {
        assert_eq!(
            on_a_big_stack("p2-copy-into-sub", "F/sub", copy_entry),
            (some("Cannot paste 'F' inside itself"), true, 3)
        );
    }

    /// Gate 3.
    #[test]
    fn move_refuses_a_folder_into_itself() {
        assert_eq!(
            on_a_big_stack("p2-move-into-itself", "F", move_entry),
            (some("Cannot paste 'F' inside itself"), true, 3)
        );
    }

    /// Gate 3.
    #[test]
    fn move_refuses_a_folder_into_a_folder_inside_it() {
        assert_eq!(
            on_a_big_stack("p2-move-into-sub", "F/sub", move_entry),
            (some("Cannot paste 'F' inside itself"), true, 3)
        );
    }

    /// Gate 5.
    #[test]
    fn copy_refuses_a_file_clash_in_another_folder() {
        let t = TempDir::new("p2-copy-file-clash");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "new");
        t.write("d/x.txt", "old");
        let r = copy_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.read("s/x.txt"), t.read("d/x.txt")),
            (clash("x.txt", "d"), "new".to_string(), "old".to_string())
        );
    }

    /// `s/F` and `d/F`, each with a file of its own and one shared name.
    fn two_folders_f(t: &TempDir) {
        t.mkdir("s/F");
        t.mkdir("d/F");
        t.write("s/F/a.txt", "new");
        t.write("s/F/only_src.txt", "src");
        t.write("d/F/a.txt", "old");
        t.write("d/F/only_dest.txt", "dest");
    }

    /// Gate 5: no merge.
    #[test]
    fn copy_refuses_a_folder_clash_in_another_folder() {
        let t = TempDir::new("p2-copy-dir-clash");
        two_folders_f(&t);
        let r = copy_entry(&t.s("s/F"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.tree("d/F"), t.read("d/F/a.txt"), t.tree("s/F")),
            (
                clash("F", "d"),
                vec!["a.txt".to_string(), "only_dest.txt".to_string()],
                "old".to_string(),
                vec!["a.txt".to_string(), "only_src.txt".to_string()]
            )
        );
    }

    /// Gate 5.
    #[test]
    fn move_refuses_a_file_clash_in_another_folder() {
        let t = TempDir::new("p2-move-file-clash");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "new");
        t.write("d/x.txt", "old");
        let r = move_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.read("s/x.txt"), t.read("d/x.txt")),
            (clash("x.txt", "d"), "new".to_string(), "old".to_string())
        );
    }

    /// Gate 5: the destination folder is not empty, so a rename fails and
    /// today's fallback merges.
    #[test]
    fn move_refuses_a_folder_clash_in_another_folder() {
        let t = TempDir::new("p2-move-dir-clash");
        two_folders_f(&t);
        let r = move_entry(&t.s("s/F"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.tree("d/F"), t.read("d/F/a.txt"), t.tree("s/F")),
            (
                clash("F", "d"),
                vec!["a.txt".to_string(), "only_dest.txt".to_string()],
                "old".to_string(),
                vec!["a.txt".to_string(), "only_src.txt".to_string()]
            )
        );
    }

    /// Gate 5: a hard link of the source takes the name; every platform.
    #[test]
    fn move_refuses_a_hard_link_of_the_source_in_another_folder() {
        let t = TempDir::new("p2-move-hard-link");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        fs::hard_link(t.path("s/x.txt"), t.path("d/x.txt")).unwrap();
        let r = move_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.read("s/x.txt")),
            (clash("x.txt", "d"), "hello".to_string())
        );
    }

    /// Gate 5: a dangling link takes the name, and is never written through.
    #[cfg(unix)]
    #[test]
    fn copy_refuses_a_dangling_link_at_the_name() {
        let t = TempDir::new("p2-copy-dangling");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        std::os::unix::fs::symlink(t.path("outside"), t.path("d/x.txt")).unwrap();
        let r = copy_entry(&t.s("s/x.txt"), &t.s("d"));
        assert_eq!(
            (t.err(&r), t.path("outside").exists()),
            (clash("x.txt", "d"), false)
        );
    }

    // px-001 Phase 2: `paste_entry`, and gate 5's copy onto a hard link.

    impl TempDir {
        /// A paste's result with no absolute path: paths relative to the
        /// temp folder, joined with `/`, errors as `err` gives them.
        fn show(&self, r: &Result<Pasted, String>) -> String {
            let rel = |p: &str| {
                Path::new(p)
                    .strip_prefix(&self.0)
                    .map(|r| {
                        r.components()
                            .map(|c| c.as_os_str().to_string_lossy().to_string())
                            .collect::<Vec<_>>()
                            .join("/")
                    })
                    .unwrap_or_else(|_| "<outside the temp folder>".to_string())
            };
            match r {
                Ok(Pasted::Placed(p)) => format!("Placed({})", rel(p)),
                Ok(Pasted::Renamed(p)) => format!("Renamed({})", rel(p)),
                Ok(Pasted::AlreadyHere) => "AlreadyHere".to_string(),
                Ok(Pasted::Clash(p)) => format!("Clash({})", rel(p)),
                Err(_) => format!("Err({})", self.err(r).unwrap_or_default()),
            }
        }
    }

    fn copy_in_place(t: &TempDir, rel: &str, dir: &str) -> Result<Pasted, String> {
        paste_entry(&t.s(rel), &t.s(dir), PasteKind::Copy, OnClash::Refuse)
    }

    /// Gate 1: a copy of `name` into its own folder `d`, beside `others`.
    /// The source is a folder if `is_dir`. Returns what the paste reported.
    fn renamed_as(tag: &str, name: &str, is_dir: bool, others: &[&str]) -> String {
        let t = TempDir::new(tag);
        t.mkdir("d");
        let rel = format!("d/{}", name);
        if is_dir {
            t.mkdir(&rel);
        } else {
            t.write(&rel, "hello");
        }
        for other in others {
            t.write(&format!("d/{}", other), "other");
        }
        t.show(&copy_in_place(&t, &rel, "d"))
    }

    /// Gate 1.
    #[test]
    fn names_a_file_with_no_extension() {
        assert_eq!(renamed_as("p2-name-notes", "notes", false, &[]), "Renamed(d/notes (2))");
    }

    /// Gate 1.
    #[test]
    fn names_a_file_before_its_extension() {
        assert_eq!(
            renamed_as("p2-name-report", "report.txt", false, &[]),
            "Renamed(d/report (2).txt)"
        );
    }

    /// Gate 1.
    #[test]
    fn names_before_the_last_extension_only() {
        assert_eq!(
            renamed_as("p2-name-archive", "archive.tar.gz", false, &[]),
            "Renamed(d/archive.tar (2).gz)"
        );
    }

    /// Gate 1.
    #[test]
    fn a_leading_dot_is_not_an_extension() {
        assert_eq!(renamed_as("p2-name-zshrc", ".zshrc", false, &[]), "Renamed(d/.zshrc (2))");
    }

    /// Gate 1.
    #[test]
    fn names_a_dotfile_with_an_extension() {
        assert_eq!(
            renamed_as("p2-name-config", ".config.json", false, &[]),
            "Renamed(d/.config (2).json)"
        );
    }

    /// Gate 1.
    #[test]
    fn names_a_folder() {
        assert_eq!(renamed_as("p2-name-drafts", "drafts", true, &[]), "Renamed(d/drafts (2))");
    }

    /// Gate 1.
    #[test]
    fn never_splits_a_folder_name() {
        assert_eq!(renamed_as("p2-name-v12", "v1.2", true, &[]), "Renamed(d/v1.2 (2))");
    }

    /// Gate 1.
    #[test]
    fn does_not_parse_an_existing_number() {
        assert_eq!(
            renamed_as("p2-name-numbered", "report (2).txt", false, &[]),
            "Renamed(d/report (2) (2).txt)"
        );
    }

    /// Gate 1.
    #[test]
    fn a_taken_2_gives_3() {
        assert_eq!(
            renamed_as("p2-name-taken", "report.txt", false, &["report (2).txt"]),
            "Renamed(d/report (3).txt)"
        );
    }

    /// Gate 1: on a case-insensitive volume, detected here, a name that
    /// differs only in case is taken.
    #[test]
    fn a_name_differing_in_case_is_taken_where_the_volume_ignores_case() {
        let probe = TempDir::new("p2-name-case-probe");
        probe.write("probe", "");
        let ignores_case = fs::symlink_metadata(probe.path("PROBE")).is_ok();
        let expected = if ignores_case {
            "Renamed(d/report (3).txt)"
        } else {
            "Renamed(d/report (2).txt)"
        };
        assert_eq!(
            renamed_as("p2-name-case", "report.txt", false, &["REPORT (2).TXT"]),
            expected
        );
    }

    /// Gate 1: a dangling link takes a name.
    #[cfg(unix)]
    #[test]
    fn a_dangling_link_takes_a_name() {
        let t = TempDir::new("p2-name-dangling");
        t.mkdir("d");
        t.write("d/report.txt", "hello");
        std::os::unix::fs::symlink(t.path("nowhere"), t.path("d/report (2).txt")).unwrap();
        assert_eq!(
            t.show(&copy_in_place(&t, "d/report.txt", "d")),
            "Renamed(d/report (3).txt)"
        );
    }

    /// Gate 2.
    #[test]
    fn a_file_copied_into_its_own_folder_is_renamed() {
        let t = TempDir::new("p2-own-file");
        t.mkdir("d");
        t.write("d/x.txt", "hello");
        let r = copy_in_place(&t, "d/x.txt", "d");
        assert_eq!(
            (t.show(&r), t.read("d/x (2).txt"), t.read("d/x.txt")),
            ("Renamed(d/x (2).txt)".to_string(), "hello".to_string(), "hello".to_string())
        );
    }

    /// Gate 2.
    #[test]
    fn a_folder_copied_into_its_own_folder_is_renamed() {
        let t = TempDir::new("p2-own-folder");
        folder_f(&t);
        let before = t.tree("F");
        let r = paste_entry(&t.s("F"), &t.0.to_string_lossy(), PasteKind::Copy, OnClash::Refuse);
        assert_eq!(
            (
                t.show(&r),
                t.tree("F (2)") == before,
                t.read("F (2)/a.txt"),
                t.read("F (2)/sub/b.txt"),
                t.tree("F") == before
            ),
            (
                "Renamed(F (2))".to_string(),
                true,
                "hello".to_string(),
                "world".to_string(),
                true
            )
        );
    }

    /// Gate 2.
    #[test]
    fn a_cut_into_its_own_folder_is_already_here() {
        let t = TempDir::new("p2-own-cut");
        t.mkdir("d");
        t.write("d/x.txt", "hello");
        let before = t.tree("d");
        let r = paste_entry(&t.s("d/x.txt"), &t.s("d"), PasteKind::Cut, OnClash::Refuse);
        assert_eq!(
            (t.show(&r), t.tree("d") == before, t.read("d/x.txt")),
            ("AlreadyHere".to_string(), true, "hello".to_string())
        );
    }

    /// Gate 3: copy and cut, into `F` and into `F/sub`.
    #[test]
    fn paste_refuses_a_folder_inside_itself() {
        let t = TempDir::new("p2-paste-inside");
        folder_f(&t);
        let before = t.tree("F");
        let mut shown = Vec::new();
        for kind in [PasteKind::Copy, PasteKind::Cut] {
            for dest in ["F", "F/sub"] {
                let r = paste_entry(&t.s("F"), &t.s(dest), kind, OnClash::Refuse);
                shown.push(t.show(&r));
            }
        }
        let refused = "Err(Cannot paste 'F' inside itself)".to_string();
        assert_eq!((shown, t.tree("F") == before), (vec![refused; 4], true));
    }

    /// Gate 3: a link to `F`, pasted into `F/sub`. A copy follows the link
    /// and is refused; a cut moves the link, which nests nothing.
    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_pasted_inside_its_target() {
        let t = TempDir::new("p2-paste-link-inside");
        folder_f(&t);
        std::os::unix::fs::symlink(t.path("F"), t.path("L")).unwrap();
        let before = t.tree("F");
        let copy = paste_entry(&t.s("L"), &t.s("F/sub"), PasteKind::Copy, OnClash::Refuse);
        let unchanged = t.tree("F") == before;
        let cut = paste_entry(&t.s("L"), &t.s("F/sub"), PasteKind::Cut, OnClash::Refuse);
        let moved = fs::symlink_metadata(t.path("F/sub/L"))
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        assert_eq!(
            (t.show(&copy), unchanged, t.show(&cut), moved, t.path("L").exists()),
            (
                "Err(Cannot paste 'L' inside itself)".to_string(),
                true,
                "Placed(F/sub/L)".to_string(),
                true,
                false
            )
        );
    }

    /// Gate 3: `P/L` a link to `P`, copied into `P`. Inside itself is
    /// checked before own folder, so it is refused, not renamed and nested.
    #[cfg(unix)]
    #[test]
    fn a_link_to_its_own_folder_copied_there_is_refused() {
        let t = TempDir::new("p2-paste-link-own");
        t.mkdir("P");
        t.write("P/a.txt", "hello");
        std::os::unix::fs::symlink(t.path("P"), t.path("P/L")).unwrap();
        let before = t.tree("P");
        let r = copy_in_place(&t, "P/L", "P");
        assert_eq!(
            (t.show(&r), t.tree("P") == before),
            ("Err(Cannot paste 'L' inside itself)".to_string(), true)
        );
    }

    /// Gate 4: a file, by copy and by cut.
    #[test]
    fn paste_skips_a_file_clash() {
        let t = TempDir::new("p2-paste-file-clash");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "new");
        t.write("d/x.txt", "old");
        let mut shown = Vec::new();
        for kind in [PasteKind::Copy, PasteKind::Cut] {
            let r = paste_entry(&t.s("s/x.txt"), &t.s("d"), kind, OnClash::Refuse);
            shown.push(t.show(&r));
        }
        assert_eq!(
            (shown, t.read("s/x.txt"), t.read("d/x.txt")),
            (
                vec!["Clash(d/x.txt)".to_string(); 2],
                "new".to_string(),
                "old".to_string()
            )
        );
    }

    /// Gate 4: a folder, by copy and by cut. No merge.
    #[test]
    fn paste_skips_a_folder_clash() {
        let t = TempDir::new("p2-paste-dir-clash");
        two_folders_f(&t);
        let mut shown = Vec::new();
        for kind in [PasteKind::Copy, PasteKind::Cut] {
            let r = paste_entry(&t.s("s/F"), &t.s("d"), kind, OnClash::Refuse);
            shown.push(t.show(&r));
        }
        assert_eq!(
            (shown, t.tree("d/F"), t.read("d/F/a.txt"), t.tree("s/F")),
            (
                vec!["Clash(d/F)".to_string(); 2],
                vec!["a.txt".to_string(), "only_dest.txt".to_string()],
                "old".to_string(),
                vec!["a.txt".to_string(), "only_src.txt".to_string()]
            )
        );
    }

    /// Gate 4: a dangling link at the name is a clash, never written through.
    #[cfg(unix)]
    #[test]
    fn paste_skips_a_dangling_link_at_the_name() {
        let t = TempDir::new("p2-paste-dangling");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        std::os::unix::fs::symlink(t.path("outside"), t.path("d/x.txt")).unwrap();
        let r = paste_entry(&t.s("s/x.txt"), &t.s("d"), PasteKind::Copy, OnClash::Refuse);
        assert_eq!(
            (t.show(&r), t.path("outside").exists()),
            ("Clash(d/x.txt)".to_string(), false)
        );
    }

    /// Gate 5: a copy onto a hard link of the source in another folder. On
    /// Unix it is the same entry; elsewhere `same_entry` does not see hard
    /// links, and the clash refusal catches it.
    #[test]
    fn copy_refuses_a_hard_link_of_the_source_in_another_folder() {
        let t = TempDir::new("p2-copy-hard-link");
        t.mkdir("s");
        t.mkdir("d");
        t.write("s/x.txt", "hello");
        fs::hard_link(t.path("s/x.txt"), t.path("d/x.txt")).unwrap();
        let r = copy_entry(&t.s("s/x.txt"), &t.s("d"));
        let expected = if cfg!(unix) {
            some("Cannot copy 'x.txt' onto itself")
        } else {
            clash("x.txt", "d")
        };
        assert_eq!((t.err(&r), t.read("s/x.txt")), (expected, "hello".to_string()));
    }
}
