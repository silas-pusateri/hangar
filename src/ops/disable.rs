//! Disable and enable installed mods. Disable moves a mod's files out of the game folder into
//! `<game>/CKAN/disabled/<identifier>/` (same relative paths); enable moves them back.
//!
//! registry.json does not change, so CKAN still lists the mod as installed. The stash folder is
//! the only record of the state: a mod is disabled while its stash folder exists. A disable or
//! enable that stopped half way (power loss) leaves files in both places; running the same
//! action again finishes it.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::registry::Registry;

/// Folder in `<game>/CKAN/` that holds the files of disabled mods.
pub const DISABLED_DIR: &str = "disabled";

pub fn stash_root(game_dir: &Path) -> PathBuf {
    game_dir.join("CKAN").join(DISABLED_DIR)
}

pub fn stash_dir(game_dir: &Path, id: &str) -> PathBuf {
    stash_root(game_dir).join(id)
}

/// Identifiers that have a stash folder.
pub fn stashed_ids(game_dir: &Path) -> BTreeSet<String> {
    let Ok(rd) = fs::read_dir(stash_root(game_dir)) else { return BTreeSet::new() };
    rd.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| safe_id(n).is_ok())
        .collect()
}

/// An identifier must be one folder name.
fn safe_id(id: &str) -> Result<()> {
    if id.is_empty() || id == "." || id == ".." || id.contains(['/', '\\', '\0']) {
        return Err(Error::Conflict(format!("\"{id}\" cannot be used as a folder name")));
    }
    Ok(())
}

/// A relative path that stays inside its root.
fn safe_rel(rel: &str) -> bool {
    !rel.is_empty() && !rel.starts_with('/') && !rel.contains('\0') && rel.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

fn parent_rel(rel: &str) -> &str {
    rel.rfind('/').map_or("", |i| rel.get(..i).unwrap_or(""))
}

/// Move one file or symlink. A rename is used; across volumes, copy and delete.
fn move_path(from: &Path, to: &Path) -> std::io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {
            let md = fs::symlink_metadata(from)?;
            if md.file_type().is_symlink() {
                std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
            } else {
                fs::copy(from, to)?;
            }
            fs::remove_file(from)
        }
        r => r,
    }
}

/// Move each (from, to) pair; parents of `to` are made. On the first error the pairs already
/// moved go back, and the error names files that could not go back.
fn move_all(pairs: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (i, (from, to)) in pairs.iter().enumerate() {
        let r = match to.parent() {
            Some(p) => fs::create_dir_all(p).and_then(|()| move_path(from, to)),
            None => move_path(from, to),
        };
        let Err(e) = r else { continue };
        let mut stuck = Vec::new();
        for (f, t) in pairs.get(..i).unwrap_or(&[]).iter().rev() {
            if move_path(t, f).is_err() {
                stuck.push(t.display().to_string());
            }
        }
        let mut msg = format!("{}: {e}", from.display());
        if !stuck.is_empty() {
            msg.push_str(&format!("\nThese files could not be moved back: {}", stuck.join(", ")));
        }
        return Err(Error::Io(msg));
    }
    Ok(())
}

/// Remove empty folders below `dir` and then `dir` itself if it is empty. Files are never
/// removed. Returns true if `dir` is gone.
fn prune_empty(dir: &Path) -> bool {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                prune_empty(&e.path());
            }
        }
    }
    fs::remove_dir(dir).is_ok() || fs::symlink_metadata(dir).is_err()
}

/// Files (and folders) below `root`, relative to it. Symlinks are not followed.
fn walk(root: &Path, rel: &str, files: &mut Vec<String>, dirs: &mut Vec<String>) -> Result<()> {
    let dir = if rel.is_empty() { root.to_path_buf() } else { root.join(rel) };
    let rd = fs::read_dir(&dir).map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
    for e in rd {
        let e = e.map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
        let Ok(name) = e.file_name().into_string() else {
            return Err(Error::Io(format!("{}: a file name is not UTF-8", dir.display())));
        };
        let child = if rel.is_empty() { name } else { format!("{rel}/{name}") };
        let ft = e.file_type().map_err(|e| Error::Io(format!("{child}: {e}")))?;
        if ft.is_dir() {
            dirs.push(child.clone());
            walk(root, &child, files, dirs)?;
        } else {
            files.push(child);
        }
    }
    Ok(())
}

/// Move the files of installed mod `id` into its stash folder. Returns the number of files
/// moved (0 when the mod was already disabled).
pub fn disable(game_dir: &Path, reg: &Registry, id: &str) -> Result<usize> {
    safe_id(id)?;
    let im = reg.installed(id).ok_or_else(|| Error::NotFound(format!("{id} is not installed")))?;
    if im.source_module.is_dlc() {
        return Err(Error::Conflict(format!("{id} is a DLC; it cannot be disabled here")));
    }
    let stash = stash_dir(game_dir, id);
    let mut pairs = Vec::new();
    // Folders the mod lists (copied to the stash so empty ones come back) and all folders it
    // used (removed from the game folder when empty).
    let mut listed_dirs = Vec::new();
    let mut used_dirs = BTreeSet::new();
    let mut in_both = Vec::new();
    for rel in im.installed_files.keys() {
        if !safe_rel(rel) {
            return Err(Error::Conflict(format!("{id}: the registry lists a path outside the game folder: {rel}")));
        }
        let abs = game_dir.join(rel);
        match fs::symlink_metadata(&abs) {
            Ok(md) if md.is_dir() => {
                listed_dirs.push(rel.clone());
                used_dirs.insert(rel.clone());
            }
            Ok(_) => {
                // A file is owned by one mod only; never move the file of another mod.
                if reg.owner_of(rel).is_some_and(|o| o != id) {
                    continue;
                }
                let to = stash.join(rel);
                if fs::symlink_metadata(&to).is_ok() {
                    in_both.push(rel.clone());
                    continue;
                }
                used_dirs.insert(parent_rel(rel).to_string());
                pairs.push((abs, to));
            }
            Err(_) => {}
        }
    }
    if !in_both.is_empty() {
        return Err(Error::Conflict(format!(
            "{id}: these files are in the game folder and also in {}. Move one copy to the Trash and try again:\n  {}",
            stash.display(),
            in_both.join("\n  ")
        )));
    }
    let existed = stash.is_dir();
    if existed && pairs.is_empty() {
        return Ok(0);
    }
    fs::create_dir_all(&stash).map_err(|e| Error::Io(format!("{}: {e}", stash.display())))?;
    if let Err(e) = move_all(&pairs) {
        if !existed {
            prune_empty(&stash);
            let _ = fs::remove_dir(stash_root(game_dir));
        }
        return Err(e);
    }
    for d in &listed_dirs {
        let _ = fs::create_dir_all(stash.join(d));
    }
    // Empty folders of this mod go; reserved, stock and other mods' folders stay.
    let used: Vec<String> = used_dirs.into_iter().filter(|d| !d.is_empty()).collect();
    for d in crate::install::with_parents(&used) {
        if reg.owner_of(&d).is_some_and(|o| o != id) {
            continue;
        }
        let _ = fs::remove_dir(game_dir.join(&d));
    }
    Ok(pairs.len())
}

/// Move the files in the stash folder of `id` back into the game folder. Nothing moves when a
/// file is in the way. Returns the number of files moved.
pub fn enable(game_dir: &Path, id: &str) -> Result<usize> {
    safe_id(id)?;
    let stash = stash_dir(game_dir, id);
    if !stash.is_dir() {
        return Err(Error::NotFound(format!("{id} is not disabled")));
    }
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    walk(&stash, "", &mut files, &mut dirs)?;
    let mut in_way = Vec::new();
    let mut pairs = Vec::new();
    for rel in files {
        let to = game_dir.join(&rel);
        if fs::symlink_metadata(&to).is_ok() {
            in_way.push(rel);
        } else {
            pairs.push((stash.join(&rel), to));
        }
    }
    if !in_way.is_empty() {
        in_way.sort();
        return Err(Error::Conflict(format!(
            "Cannot enable {id}: these files are already in the game folder. Move them to the Trash (or remove the copy in {}) and try again:\n  {}",
            stash.display(),
            in_way.join("\n  ")
        )));
    }
    move_all(&pairs)?;
    for d in &dirs {
        let _ = fs::create_dir_all(game_dir.join(d));
    }
    if !prune_empty(&stash) {
        return Err(Error::Io(format!("{} is not empty after the files were moved back", stash.display())));
    }
    let _ = fs::remove_dir(stash_root(game_dir));
    Ok(pairs.len())
}
