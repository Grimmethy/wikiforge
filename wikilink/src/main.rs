//! `wikilink`: the shared resolver's command line (see `wikilink::cli`).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (code, answer) = wikilink::cli::run(&args);
    println!("{answer}");
    std::process::exit(code);
}
