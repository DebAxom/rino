use std::path::{Path,PathBuf};
use std::fs;
use std::io::Write;
use std::io::{BufRead, BufReader};
use crate::ignore;

// Collect all files to be tracked
pub fn collect_files(base: &Path, current: &Path, rino_ignore: &Path, out: &mut Vec<(std::path::PathBuf, std::path::PathBuf)>) -> std::io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();

        if path.components().any(|c| c.as_os_str() == ".rino") {
            continue;
        }

        if ignore::is_ignored(path.clone(), rino_ignore) {
            continue;
        }

        if path.is_dir() {
            collect_files(base, &path, rino_ignore, out)?;
        } else {
            let relative = path.strip_prefix(base).unwrap().to_path_buf();
            out.push((path, relative));
        }
    }

    Ok(())
}

// Delete empty folders
pub fn cleanup_empty_dirs(root: &Path) -> std::io::Result<()> {
    let mut dirs: Vec<PathBuf> = Vec::new();

    collect_dirs(root, &mut dirs)?;

    // delete deepest first
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));

    for dir in dirs {
        if dir.ends_with(".rino") {
            continue; // never touch rino
        }

        if fs::read_dir(&dir)?.next().is_none() {
            let _ = fs::remove_dir(&dir);
        }
    }

    Ok(())
}

fn collect_dirs(path: &Path, dirs: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let p = entry.path();

        if p.is_dir() {
            dirs.push(p.clone());
            collect_dirs(&p, dirs)?;
        }
    }

    Ok(())
}

// Delete the line in snap-hashes which corresponds to snapshot_id
pub fn delete_hash(file_path: PathBuf, snapshot_id: &str) -> std::io::Result<()> {
    
    let content = fs::read(&file_path)?;

    let mut result = Vec::new();

    for line in content.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }

        // Split by null byte
        if let Some(pos) = line.iter().position(|&b| b == b'\0') {
            let value = &line[pos + 1..];

            if value != snapshot_id.as_bytes() {
                result.extend_from_slice(line);
                result.push(b'\n');
            }
        }
    }

    // Write back filtered content
    let mut file = fs::File::create(file_path)?;
    file.write_all(&result)?;

    Ok(())
}

pub fn get_refernced_objs(root: PathBuf, objects: &mut Vec<String>) -> std::io::Result<()> {
    let mut seen = std::collections::HashSet::new();

    for variant in fs::read_dir(&root)? {
        let variant = variant?;
        let variant_path = variant.path();

        if !variant_path.is_dir() {
            continue;
        }

        for snapshot in fs::read_dir(&variant_path)? {
            let snapshot = snapshot?;
            let file_path = snapshot.path();

            if !file_path.is_file() {
                continue;
            }

            let file = fs::File::open(file_path)?;
            let reader = BufReader::new(file);

            for line in reader.lines().skip(1) {
                let line = line?;

                if let Some((_, value)) = line.split_once('\0') {
                    seen.insert(value.to_string());
                }
            }
        }
    }

    // extend result vector
    objects.extend(seen);

    Ok(())
}

pub fn delete_orphaned_objects( rino_dir: PathBuf, all_objects: Vec<String>, referenced: std::collections::HashSet<String>) -> std::io::Result<()> {
    let objects_dir = rino_dir.join("objects");

    for obj in all_objects {
        if !referenced.contains(&obj) {
            let path = objects_dir.join(&obj);

            // delete file (ignore errors: already deleted, race, etc.)
            let _ = fs::remove_file(&path);

            // try removing parent dir (only succeeds if empty)
            if let Some(parent) = path.parent() {
                let _ = fs::remove_dir(parent);
            }
        }
    }

    Ok(())
}

pub fn get_latest_version(dir_path: PathBuf) -> std::io::Result<Option<PathBuf>> {
    let entries = fs::read_dir(dir_path)?;

    let mut latest_file: Option<(String, PathBuf)> = None;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        // 1. Ensure it's a file
        if path.is_file() {
            if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                
                // 2. Ignore the metadata file and hidden files
                if file_name == "metadata" || file_name.starts_with('.') {
                    continue;
                }

                // 3. Compare strings to find the lexicographically "greatest"
                match &latest_file {
                    None => {
                        latest_file = Some((file_name.to_string(), path.clone()));
                    }
                    Some((current_latest_name, _)) => {
                        if &file_name.to_string() > current_latest_name {
                            latest_file = Some((file_name.to_string(), path.clone()));
                        }
                    }
                }
            }
        }
    }

    // Return just the PathBuf
    Ok(latest_file.map(|(_, path)| path))
}

pub fn get_all_objects(root: &Path) -> std::io::Result<Vec<String>> {
    let mut objects = Vec::new();

    for dir in fs::read_dir(root)? {
        let dir = dir?;
        let dir_path = dir.path();

        if !dir_path.is_dir() {
            continue;
        }

        let prefix = dir_path.file_name().unwrap().to_string_lossy();

        for file in fs::read_dir(&dir_path)? {
            let file = file?;
            let file_path = file.path();

            if file_path.is_file() {
                let name = file_path.file_name().unwrap().to_string_lossy();
                objects.push(format!("{}/{}", prefix, name));
            }
        }
    }

    Ok(objects)
}
