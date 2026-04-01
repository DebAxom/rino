use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub fn is_ignored<P: AsRef<Path>>(file_path: P, rino_ignore: &Path) -> bool {
    let file_path = file_path.as_ref();

    let file_path_str = file_path.to_str().unwrap_or_default();

    let file = match fs::File::open(rino_ignore) {
        Ok(f) => f,
        Err(_) => return false, // If .rinofile doesn't exist, nothing is ignored
    };

    let reader = BufReader::new(file);

    let mut ignored = false;

    for line in reader.lines().flatten() {
        let line = line.trim();

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let is_negation = line.starts_with('!');
        let pattern = if is_negation { &line[1..] } else { line };

        if glob_match(pattern, file_path_str) {
            ignored = !is_negation;
        }
    }

    ignored
}

fn glob_match(pattern: &str, text: &str) -> bool {
    glob_match_helper(pattern.chars().collect(), text.chars().collect())
}

fn glob_match_helper(pattern: Vec<char>, text: Vec<char>) -> bool {
    let mut pi = 0;
    let mut ti = 0;
    let mut star_idx = None;
    let mut match_idx = 0;

    while ti < text.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == text[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(star) = star_idx {
            pi = star + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }

    pi == pattern.len()
}
