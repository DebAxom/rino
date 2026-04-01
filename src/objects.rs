use std::path::{Path, PathBuf};
use rayon::prelude::*;
use blake3;
use std::fs;

// Create objects
pub fn create(entries: &Vec<(PathBuf, PathBuf)>, objects_dir: &Path) -> std::io::Result<Vec<(String, String)>> {
    let results: Vec<_> = entries.par_iter().map(|(path, relative)| -> std::io::Result<(String, String)> {
        let bytes = fs::read(path)?;

        // Hash
        let hash = blake3::hash(&bytes);
        let hash_str = hash.to_hex().to_string();

        let dir = &hash_str[0..2];
        let file = &hash_str[2..];

        let object_path = objects_dir.join(dir).join(file);

        // Store object if not exists
        if !object_path.exists() {
            fs::create_dir_all(objects_dir.join(dir))?;
            fs::write(&object_path, &bytes)?;
        }

        Ok((
            relative.to_string_lossy().to_string(),
            format!("{}/{}", dir, file),
        ))
    })
    .collect();

    results.into_iter().collect()
}
