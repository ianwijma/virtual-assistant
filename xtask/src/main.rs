//! Build steps of the repository. Run with `cargo run -p heem-xtask -- <command>`.

mod tokens;

const USAGE: &str = "usage: cargo run -p heem-xtask -- tokens [--check]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("tokens") => tokens::run(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
