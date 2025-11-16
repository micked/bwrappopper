use clap::Parser;
use inotify::{Inotify, WatchMask};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::io::Read;
use std::{thread, time::Duration};
use walkdir::WalkDir;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to source file to mirror
    source: String,
    /// Root directory to scan for target files
    root: String,
    /// Target file name to watch and replace
    #[arg(short, long, default_value = "srt-bwrap")]
    target: String,
    /// Cooldown in seconds to wait after an event before syncing
    #[arg(short, long, default_value_t = 15)]
    cooldown: u64,
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    let source = args.source;
    let source_hash = hash_file(&source)?;
    println!("Source: {} -- {}\n", source_hash, source);
    let mut paths = HashMap::new();
    let mut inotify = Inotify::init().expect("Error while initializing inotify instance");

    let root = args.root;
    for entry in WalkDir::new(&root).into_iter().filter_map(|e| e.ok()) {
        if entry.file_name().to_str() == Some(&args.target) {
            let target_path = entry.path().to_str().expect("TODO");
            let target_pretty = target_path.replace(&root, "");

            if hash_file(target_path)? != source_hash {
                println!("Hash mismatch, replacing: {}", target_pretty);
                let mut source = File::open(&source)?;
                match File::create(&target_path) {
                    Ok(mut dest) => {
                        io::copy(&mut source, &mut dest)?;
                    }
                    Err(err) => println!("ERROR: {:?}", err),
                }
            }

            println!("Watching: {}", target_pretty);
            let watch = inotify
                .watches()
                .add(
                    entry.path(),
                    WatchMask::MODIFY
                        | WatchMask::DELETE_SELF
                        | WatchMask::DELETE
                        | WatchMask::CREATE
                        | WatchMask::MOVE_SELF
                        | WatchMask::MOVED_FROM,
                )
                .expect("Failed to add file watch");
            paths.insert(watch, entry.into_path());
        }
    }
    println!();

    loop {
        println!("-> Waiting..");

        let mut buffer1 = [0; 1024];
        let initial_events = inotify
            .read_events_blocking(&mut buffer1)
            .expect("Error while reading events");

        println!("-> Found event, waiting for cooldown..");
        thread::sleep(Duration::from_secs(args.cooldown));

        let mut buffer2 = [0; 1024];
        let events = match inotify.read_events(&mut buffer2) {
            Ok(events) => events,
            _ => continue,
        };

        for event in initial_events.chain(events) {
            let path = match paths.get(&event.wd) {
                Some(path) => path.clone(),
                None => continue,
            };
            println!("Replacing: {:}", path.display());
            paths.remove(&event.wd);
            let _rm = inotify.watches().remove(event.wd);
            let mut source = File::open(&source)?;
            match File::create(&path) {
                Ok(mut dest) => {
                    io::copy(&mut source, &mut dest)?;
                    let watch = inotify
                        .watches()
                        .add(
                            &path,
                            WatchMask::MODIFY
                                | WatchMask::DELETE_SELF
                                | WatchMask::DELETE
                                | WatchMask::CREATE
                                | WatchMask::MOVE_SELF
                                | WatchMask::MOVED_FROM,
                        )
                        .expect("Failed to add file watch");
                    paths.insert(watch, path);
                }
                Err(err) => println!("ERROR: {:?}", err),
            }
        }
    }
}

fn hash_file(path: &str) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 8192]; // 8KB buffer

    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}
