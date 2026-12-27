//! Stands in for `mqttd probe` and `mqttd service`. It is copied into a directory of its own, where
//! the file `mode` says how to behave and `seen-…` files record what it was
//! given.

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::time::Duration;
use std::{env, fs, process, thread};

const VERSION: &str = r#"{"probe_version":1}"#;

fn main() {
    let program = env::current_exe().unwrap();
    let directory = program.parent().unwrap();
    let mode = fs::read_to_string(directory.join("mode")).unwrap();
    let arguments: Vec<String> = env::args().skip(1).collect();
    append(directory, "seen-arguments", &format!("{arguments:?}\n"));
    append(directory, "seen-environment", &format!("{:?}\n", env::vars_os().collect::<Vec<_>>()));

    if arguments == ["probe", "--version"] {
        match mode.trim() {
            "other-version" => print!(r#"{{"probe_version":2}}"#),
            "other-program" => print!("mqttd 0.0.1"),
            "refuses-version" => process::exit(2),
            _ => print!("{VERSION}"),
        }
        return;
    }
    if arguments[0] == "service" {
        print!("{}", reply(directory));
        process::exit(i32::from(mode.trim() == "fails"));
    }
    assert_eq!(arguments, ["probe"]);
    fs::write(directory.join("started"), process::id().to_string()).unwrap();
    match mode.trim() {
        "hangs" => thread::sleep(Duration::from_secs(60)),
        // More than any pipe holds, before anything is read.
        "floods" => {
            let block = [b' '; 64 * 1024];
            while std::io::stdout().write_all(&block).is_ok() {}
        }
        "talks-first" => {
            std::io::stdout().write_all(&[b' '; 512 * 1024]).unwrap();
            std::io::stdout().flush().unwrap();
            answer(directory);
        }
        "fails" => {
            answer(directory);
            eprintln!("panic: password");
            process::exit(101);
        }
        "ignores-input" => print!("{}", reply(directory)),
        _ => answer(directory),
    }
}

fn answer(directory: &Path) {
    let mut request = Vec::new();
    std::io::stdin().read_to_end(&mut request).unwrap();
    fs::write(directory.join("seen-request"), &request).unwrap();
    print!("{}", reply(directory));
}

fn reply(directory: &Path) -> String {
    fs::read_to_string(directory.join("reply")).unwrap()
}

fn append(directory: &Path, name: &str, text: &str) {
    let file = fs::OpenOptions::new().create(true).append(true).open(directory.join(name));
    file.unwrap().write_all(text.as_bytes()).unwrap();
}
