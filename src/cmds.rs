use std::fs;
use crate::snap;
use crate::utils;
use crate::timestamp;

pub fn init(){
    let cwd = std::env::current_dir().unwrap();
    let rino_dir = cwd.join(".rino");

    if rino_dir.exists() && rino_dir.is_dir() {
        println!("Rino is already initialized !");
        println!("If you want to reinitialize, type 'rm -rf .rino' and try again.");
        return;
    }

    match fs::create_dir(".rino") {
        Err(_) => println!("Error : Couldn't initialize project"),
        Ok(_) => {
            fs::write(rino_dir.join("current"), "").unwrap();
            fs::write(rino_dir.join("snap-hashes"), "").unwrap();
            fs::create_dir(rino_dir.join("objects")).unwrap();
            fs::create_dir(rino_dir.join("snaps")).unwrap();
            fs::create_dir(rino_dir.join("stacks")).unwrap();
            println!("Rino initialized !");
        }
    }
}

pub fn snap(args : Vec<String>){
    if args.len() == 0 {
        println!("usage : rino snap variant");
        return;
    }

    let variant = &args[0].to_lowercase();

    match snap::new(variant){
        Ok(version) =>{
            let cwd = std::env::current_dir().unwrap();
            let current = cwd.join(".rino").join("current");
            fs::write(current, format!("{variant}#{version}")).unwrap();
        },
        Err(e)=> println!("{e}")
    };
}

pub fn use_snap(args : Vec<String>){
    let cwd = std::env::current_dir().unwrap();
    let rino_dir = cwd.join(".rino");

    let parts: Vec<&str>= args[0].split('#').collect();
    if parts.len() !=2 {
        println!("Snapshot doesn't exists !");
        return;
    }

    let variant = parts[0].to_string().to_lowercase();
    let mut version = parts[1].to_string();

    let variant_dir = rino_dir.join("snaps").join(&variant);
    if !variant_dir.exists() || !variant_dir.is_dir(){
        println!("Snapshot doesn't exists !");
        return;
    }
    
    if version=="latest"{
        version = fs::read_to_string(variant_dir.join("latest")).unwrap().trim_end().to_string();
    }
    
    let snapshot_path = rino_dir.join("snaps").join(&variant).join(&version);
    
    if !snapshot_path.exists() || !snapshot_path.is_file(){
        println!("Snapshot doesn't exists !");
        return;
    }

    match snap::select(&cwd, &snapshot_path) {
        Ok(_) =>{
            let current = cwd.join(".rino").join("current");
            fs::write(current, format!("{variant}#{version}")).unwrap();
        }

        Err(e)=> println!("{e}")
    }

    println!("Snapshot {variant}#{version} restored");
}

pub fn delete(args : Vec<String>){
    let cwd = std::env::current_dir().unwrap();
    let rino_dir = cwd.join(".rino");
    
    let parts: Vec<&str>= args[0].split('#').collect();
    if parts.len() !=2 {
        println!("Snapshot doesn't exists !");
        return;
    }

    let variant = parts[0].to_string().to_lowercase();
    let mut version = parts[1].to_string();

    let variant_dir = rino_dir.join("snaps").join(&variant);
    if !variant_dir.exists() || !variant_dir.is_dir(){
        println!("Snapshot doesn't exists !");
        return;
    }

    let latest_version_of_variant = fs::read_to_string(variant_dir.join("latest")).unwrap().trim_end().to_string();
    
    if version=="latest"{
        version = latest_version_of_variant.clone();
    }
    
    if format!("{variant}#{version}") == fs::read_to_string(rino_dir.join("current")).unwrap().trim_end().to_string(){
        println!("Can't delete the current snapshot !");
        return;
    }
    
    let snapshot_path = rino_dir.join("snaps").join(&variant).join(&version);
    if !snapshot_path.exists() || !snapshot_path.is_file(){
        println!("Snapshot doesn't exists !");
        return;
    }
    
    let was_latest_version = if latest_version_of_variant==version {true} else {false};

    match fs::remove_file(snapshot_path) {
        Ok(()) => {
            // Delete Snapshot content hash from .rino/snap-hashes
            utils::delete_hash(rino_dir.join("snap-hashes"), &format!("{variant}#{version}")).unwrap();
            
            // Delete orphaned objects
            let all_objects = utils::get_all_objects(&rino_dir.join("objects")).unwrap();
            let mut referenced_vec = Vec::new();

            utils::get_refernced_objs(rino_dir.join("snaps"), &mut referenced_vec).unwrap();
            let referenced: std::collections::HashSet<_> = referenced_vec.into_iter().collect();

            utils::delete_orphaned_objects(rino_dir, all_objects, referenced).unwrap();

            // If the deleted snapshot was latest version of the variant, update the .rino/snaps/<variant>/latest file
            if was_latest_version {
                match utils::get_latest_version(variant_dir.clone()).unwrap(){
                    Some(latest_snapshot) => {
                        let new_version= latest_snapshot.file_name().unwrap().to_string_lossy();
                        fs::write(variant_dir.join("latest"), new_version.as_bytes()).unwrap();
                    },
                    None => {}
                }

            }

        },
        Err(e) => println!("{e}")
    }

    utils::cleanup_empty_dirs(&cwd).unwrap_or_else(|_|{});
    println!("Deleted snapshot {variant}#{version}");
}

pub fn list_snapshots() {
    let cwd = std::env::current_dir().unwrap();
    let rino_dir = cwd.join(".rino");
    let snaps_dir = rino_dir.join("snaps");

    for variant in fs::read_dir(&snaps_dir).unwrap() {
        let variant = variant.unwrap();
        let variant_path = variant.path();

        if !variant_path.is_dir() {
            continue;
        }

        let variant_name = variant_path
            .file_name()
            .unwrap()
            .to_string_lossy();

        let mut snapshots = Vec::new();

        for entry in fs::read_dir(&variant_path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();

            if !path.is_file() {
                continue;
            }

            if path.file_name().map(|n| n == "latest").unwrap_or(false) {
                continue;
            }

            let metadata = fs::metadata(&path).unwrap();
            let time = metadata
                .created()
                .or_else(|_| metadata.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);

            let name = path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string();

            snapshots.push((time, name));
        }

        // sort oldest → newest
        snapshots.sort_by_key(|(t, _)| *t);

        for (time, snap_name) in snapshots {
            println!("[ {} ] : {}#{}", timestamp::format_time(time), variant_name, snap_name);
        }
    }

}

pub fn current_snapshot() {
    let cwd = std::env::current_dir().unwrap();
    let rino_dir = cwd.join(".rino");
    let current = fs::read_to_string(rino_dir.join("current")).unwrap();
    println!("{current}");
}