use std::env;
mod utils;
mod cmds;
mod snap;
mod objects;
mod ignore;
mod timestamp;

fn main() {
    let raw_args : Vec<String> = env::args().collect();
    if raw_args.len() == 1{
        println!("Rino v0");
        return;
    }

    let cmd: &String = &raw_args[1];
    let args: Vec<String> = raw_args[2..].to_vec();
    
    match cmd.as_str() {
        "init" => cmds::init(),
        "snap" => cmds::snap(args),
        "use" => cmds::use_snap(args),
        "delete" => cmds::delete(args),
        "list" => cmds::list_snapshots(),
        "current" => cmds::current_snapshot(),
        "-v" => println!("v0") ,
        _ => println!("{cmd} is not a command in Rino.")
    }
}
