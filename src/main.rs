use std::io::{Read, Write};
use std::process::ExitCode;

use mdbook_datacircle::{BASE_URL, Preprocessor};

const HELP: &str = "\
mdbook-datacircle: an mdBook preprocessor on Datacircle's open API, https://datacircle.dev

Add it to book.toml:

    [preprocessor.datacircle]

then put a table in any chapter:

    {{#datacircle apis [words]}}
    {{#datacircle best <api> [limit=N] [columns=...]}}
    {{#datacircle plans [words] [api=...] [sort=score|provider|price] [limit=N] [offset=N] [columns=...]}}
    {{#datacircle provider <provider>}}

mdBook runs it: `mdbook build`, `mdbook serve`.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Markdown tables are fine for every renderer.
        Some("supports") => return ExitCode::SUCCESS,
        Some("-V" | "--version") => {
            println!("mdbook-datacircle {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("-h" | "--help") => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Some(other) => {
            eprintln!("mdbook-datacircle: {other} is no command\n\n{HELP}");
            return ExitCode::from(2);
        }
        None => {}
    }
    let mut input = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("mdbook-datacircle: can't read mdBook's input: {error}");
        return ExitCode::FAILURE;
    }
    let base = std::env::var("DATACIRCLE_API_URL").unwrap_or_else(|_| BASE_URL.to_owned());
    match Preprocessor::run(&input, &base) {
        Ok(book) => {
            let mut stdout = std::io::stdout().lock();
            match stdout.write_all(book.as_bytes()).and_then(|()| stdout.flush()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("mdbook-datacircle: can't give mdBook the book: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(why) => {
            eprintln!("mdbook-datacircle: {why}");
            ExitCode::FAILURE
        }
    }
}
