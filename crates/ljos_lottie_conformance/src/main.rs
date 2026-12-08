//! `ljos-lottie-conformance`: see the library.

fn main() {
    let cwd = std::env::current_dir().unwrap_or_default();
    let (status, text) = ljos_lottie_conformance::cli::run(std::env::args_os(), &cwd);
    print!("{text}");
    std::process::exit(status);
}
