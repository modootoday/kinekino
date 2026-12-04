//! cargo xtask entry: dispatches developer automation subcommands.
mod clean_cache;
mod demo;
mod demo_engine;
mod deny_terms;
mod install;
mod package_check;
mod package_deb;
mod package_win;
mod repo_hygiene;
mod settings_drift;
mod spec_check;
mod structure;
mod workspace;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("lint-structure") => structure::run(&args[1..]),
        Some("install") => install::run(&args[1..]),
        Some("spec-check") => spec_check::run(&args[1..]),
        Some("demo-browser") => demo::browser(&args[1..]),
        Some("demo-engine") => demo_engine::run(&args[1..]),
        Some("clean-cache") => clean_cache::run(&args[1..]),
        Some("deny-terms") => deny_terms::run(&args[1..]),
        Some("package-check") => package_check::run(&args[1..]),
        Some("package-deb") => package_deb::run(&args[1..]),
        Some("package-win") => package_win::run(&args[1..]),
        Some("repo-hygiene") => repo_hygiene::run(&args[1..]),
        Some("settings-drift") => settings_drift::run(&args[1..]),
        Some("print-root") => match workspace::root() {
            Ok(root) => {
                println!("{}", root.display());
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!(
                "usage: cargo xtask <lint-structure [--write-allowlist] | install [--from BINARY] [--bin-dir DIR] | spec-check [SPEC CHECK ARGS] | demo-browser [URL] | demo-engine <cef|chrome> [--hold] | clean-cache [--max-size 8G] [--target-dir DIR] [--dry-run] | deny-terms --range BASE..HEAD [--terms-file PATH] | package-check --target TRIPLE --archive PATH | package-deb --target TRIPLE --bin-dir DIR --out-dir DIR [--check] | package-win [--target TRIPLE] --bin-dir DIR --out-dir DIR [--check] | repo-hygiene --repo OWNER/NAME [--days N] [--issue] | settings-drift --repo OWNER/NAME [--issue]>"
            );
            std::process::ExitCode::from(2)
        }
    }
}
