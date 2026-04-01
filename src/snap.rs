use std::io::Write;
use std::fs;
use rayon::prelude::*;
use std::path::{Path,PathBuf};
use std::collections::HashMap;
use blake3;
use crate::objects;
use crate::utils;
use crate::timestamp;
use std::io::{BufRead, BufReader};

pub fn new(variant : &str)-> std::io::Result<String>{
    let cwd = std::env::current_dir()?;
    let rino_dir = cwd.join(".rino");
    let version = timestamp::new();

    // Check if Rino is not initialized
    if !rino_dir.exists() || !rino_dir.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Rino is not initialized !"));
    }

    let dot_rinoignore = cwd.join(".rinoignore");
    let objects_dir = rino_dir.join("objects");
    let snapshot_container = rino_dir.join("snaps").join(variant);
    let snapshot_file = snapshot_container.join(&version);
    let snap_hashes = rino_dir.join("snap-hashes");

    fs::create_dir_all(&objects_dir)?;
    fs::create_dir_all(snapshot_file.parent().unwrap())?;

    // Collect files
    let mut tracked_files = Vec::new();
    utils::collect_files(cwd.as_ref(), cwd.as_ref(),&dot_rinoignore, &mut tracked_files)?;
    tracked_files.sort();

    // Create objects (parallel)
    let mut objs = objects::create(&tracked_files, &objects_dir)?;
    objs.sort_by(|a, b| a.0.cmp(&b.0));

    // Create mappings for file to object
    let mut file2obj = String::new();
    for (path, hash_path) in objs {
       file2obj.push_str(&format!("{path}\0{hash_path}\n"));
    }

    // Hash file to object mappings and check if the hash already exists for some other snapshot to prevent duplication
    let hash_str = blake3::hash(file2obj.as_bytes()).to_hex().to_string();
    let all_hashes = load_snap_hashes(&snap_hashes)?;
    match all_hashes.get(&hash_str){
        Some(snap_id)=> {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("Existing Snapshot with same hash found : {snap_id}\nPreventing new snapshot")));
        }
        None =>{
            let mut file = fs::OpenOptions::new().append(true).create(false).open(snap_hashes)?;
            writeln!(file,"{}",format!("{hash_str}\0{variant}#{version}"))?;
        }
    }

    // Write the snapshot file
    let mut file = fs::File::create(snapshot_file)?;
    writeln!(file, "@")?;
    writeln!(file, "{}", file2obj)?;

    // Update the latest for the variant
    fs::write(snapshot_container.join("latest"), &version).unwrap();
    println!("Snapshot created : {variant}#{version}");

    // Return recently created version
    Ok(version)
}

pub fn load_snap_hashes(path: &Path) -> std::io::Result<HashMap<String, String>> {
    let content = fs::read_to_string(path)?;
    let mut map = HashMap::new();

    for line in content.lines() {
        if let Some((key, hash)) = line.split_once('\0') {
            map.insert(key.to_string(), hash.to_string());
        }
    }

    Ok(map)
}

pub fn load_snap(path: &Path) -> std::io::Result<HashMap<String, String>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);

    let mut map = HashMap::new();

    for line in reader.lines().skip(1) {
        let line = line?;

        if let Some((key, value)) = line.split_once('\0') {
            map.insert(key.to_string(), value.to_string());
        }
    }

    Ok(map)
}

pub fn current_state_map(entries: &Vec<(PathBuf, PathBuf)>) -> std::io::Result<HashMap<String, String>> {

    let results: Vec<_> = entries.par_iter().map(|(path, relative)| -> std::io::Result<(String, String)> {
        let bytes = fs::read(path)?;

        // Hash
        let hash = blake3::hash(&bytes);
        let hash_str = hash.to_hex().to_string();

        let dir = &hash_str[0..2];
        let file = &hash_str[2..];

        Ok((
            relative.to_string_lossy().to_string(),
            format!("{}/{}", dir, file),
        ))
    }).collect();

    // Convert Vec<Result<...>> → Result<Vec<...>>
    let vec: Vec<(String, String)> = results.into_iter().collect::<Result<_, _>>()?;

    // Convert to HashMap
    Ok(vec.into_iter().collect())
}

pub fn select(cwd: &Path, snapshot: &Path) -> std::io::Result<()>{
    let rino_dir = cwd.join(".rino");
    let dot_rinoignore = cwd.join(".rinoignore");

    // Check if Rino is not initialized
    if !rino_dir.exists() || !rino_dir.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Rino is not initialized !"));
    }

    // Load Snapshot state as a Hashmap filename -> object hash
    let snapshot_state = load_snap(snapshot)?;

    // Load Current state as a Hashmap filename -> object hash
    let mut tracked_files = Vec::new();
    utils::collect_files(cwd.as_ref(), cwd.as_ref(),&dot_rinoignore, &mut tracked_files)?;
    let current_state = current_state_map(&tracked_files)?;

    apply_snapshot(cwd, &rino_dir, &current_state, &snapshot_state)?;
    
    Ok(())
}

pub fn apply_snapshot(cwd: &Path, rino_dir: &Path, current: &HashMap<String, String>, snapshot: &HashMap<String, String>) -> std::io::Result<()> {
    let objects_dir = rino_dir.join("objects");

    // Reverse map (hash → path) for rename detection
    let current_hash_to_path: HashMap<&String, &String> = current.iter().map(|(p, h)| (h, p)).collect();

    // Create / Update / Rename (parallel)
    snapshot.par_iter().try_for_each(|(snapshot_path, snapshot_hash)| -> std::io::Result<()> {
        
        let full_path = cwd.join(snapshot_path);

        match current.get(snapshot_path) {

            // unchanged -> skip
            Some(current_hash) if current_hash == snapshot_hash => Ok(()),

            // update
            Some(_) => {

                if let Some(parent) = full_path.parent() {
                    fs::create_dir_all(parent)?;
                }

                let object_path = objects_dir.join(snapshot_hash);
                let bytes = fs::read(object_path)?;
                fs::write(full_path, bytes)?;
                Ok(())
            }

            // create or rename
            None => {
                if let Some(old_path) = current_hash_to_path.get(snapshot_hash) {
                    let from = cwd.join(old_path);
                    let to = &full_path;

                    if let Some(parent) = to.parent() {
                        fs::create_dir_all(parent)?;
                    }

                    // try rename, fallback to copy
                    if fs::rename(&from, &to).is_err() {
                        let object_path = objects_dir.join(snapshot_hash);
                        let bytes = fs::read(object_path)?;
                        fs::write(to, bytes)?;
                    }
                } else {
                    let object_path = objects_dir.join(snapshot_hash);

                    if let Some(parent) = full_path.parent() {
                        fs::create_dir_all(parent)?;
                    }

                    let bytes = fs::read(object_path)?;
                    fs::write(full_path, bytes)?;
                }

                Ok(())
            }
        }
    })?;

    // Delete files
    current.par_iter().try_for_each(|(current_path, _)| -> std::io::Result<()> {
        if !snapshot.contains_key(current_path) {
            let full_path = cwd.join(current_path);
            let _ = fs::remove_file(full_path); // ignore errors
        }
        Ok(())
    })?;

    // Delete empty directories
    utils::cleanup_empty_dirs(cwd)?;

    Ok(())
}
