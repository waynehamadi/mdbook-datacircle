//! An mdBook preprocessor on Datacircle's open API, https://api.datacircle.dev/v1: a `{{#datacircle ...}}` in a
//! chapter becomes a table of the best GTM APIs, their plans, prices and providers when the book builds. No key.
//!
//! mdBook hands a preprocessor the book as JSON: its `sections` up to 0.4, its `items` from 0.5. The preprocessor
//! walks that JSON as it is and changes only each chapter's `content`, so the same binary works with both.

mod client;
mod directive;
mod table;

use serde_json::Value;

pub use client::{BASE_URL, CallError, Client};
pub use directive::Directive;

/// Where the directives are expanded, and what a failed call does.
pub struct Preprocessor {
    client: Client,
    warn: bool,
}

impl Preprocessor {
    /// The preprocessor on the API at `base`, with the book's `[preprocessor.datacircle]` table: its `on-error`,
    /// "fail" (the default) or "warn".
    pub fn new(base: &str, config: Option<&Value>) -> Result<Self, String> {
        let warn = match config.and_then(|config| config.get("on-error")) {
            None => false,
            Some(Value::String(on_error)) if on_error == "fail" => false,
            Some(Value::String(on_error)) if on_error == "warn" => true,
            Some(other) => return Err(format!("on-error is \"fail\" or \"warn\", not {other}")),
        };
        Ok(Self {
            client: Client::new(base),
            warn,
        })
    }

    /// mdBook's input, `[context, book]`, to the book with every directive expanded, as JSON.
    pub fn run(input: &str, base: &str) -> Result<String, String> {
        let (context, mut book): (Value, Value) =
            serde_json::from_str(input).map_err(|error| format!("mdBook's input is not [context, book]: {error}"))?;
        let config = context.pointer("/config/preprocessor/datacircle");
        let mut preprocessor = Self::new(base, config)?;
        preprocessor.book(&mut book)?;
        serde_json::to_string(&book).map_err(|error| error.to_string())
    }

    /// Expands the directives of every chapter of the book, at any depth.
    pub fn book(&mut self, book: &mut Value) -> Result<(), String> {
        match book {
            Value::Object(item) => {
                if let Some(Value::Object(chapter)) = item.get_mut("Chapter") {
                    let name = ["source_path", "path", "name"]
                        .iter()
                        .find_map(|key| chapter.get(*key)?.as_str())
                        .unwrap_or("a chapter")
                        .to_owned();
                    if let Some(Value::String(content)) = chapter.get_mut("content") {
                        *content = self.chapter(content, &name)?;
                    }
                }
                for value in item.values_mut() {
                    self.book(value)?;
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.book(item)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// One chapter's Markdown, each `{{#datacircle ...}}` in it replaced by its table, and each one escaped with a
    /// backslash, `\{{#datacircle ...}}`, left as text without it.
    pub fn chapter(&mut self, text: &str, chapter: &str) -> Result<String, String> {
        const OPEN: &str = "{{#datacircle";
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(OPEN) {
            let after = &rest[at + OPEN.len()..];
            let named = after.starts_with(char::is_whitespace) || after.starts_with("}}");
            let Some(end) = after.find("}}").filter(|_| named) else {
                out.push_str(&rest[..at + OPEN.len()]);
                rest = after;
                continue;
            };
            let whole = &rest[at..at + OPEN.len() + end + 2];
            if rest[..at].ends_with('\\') {
                out.push_str(&rest[..at - 1]);
                out.push_str(whole);
                rest = &after[end + 2..];
                continue;
            }
            out.push_str(&rest[..at]);
            rest = &after[end + 2..];
            let block = Directive::parse(&after[..end])
                .map_err(|why| format!("{chapter}: {whole}: {why}"))
                .and_then(|directive| match directive.table(&mut self.client) {
                    Ok(block) => Ok(block),
                    Err(CallError::Down(why)) if self.warn => {
                        eprintln!("mdbook-datacircle: warning: {chapter}: {whole}: {why}");
                        Ok(table::unavailable())
                    }
                    Err(why) => Err(format!("{chapter}: {whole}: {why}")),
                })?;
            place(&mut out, &block, rest);
        }
        out.push_str(rest);
        Ok(out)
    }
}

/// Puts a block of Markdown where its directive was: a blank line before and after it, each of its lines indented as
/// the directive was, so that it stays in its list item. `rest` is the chapter after the directive.
fn place(out: &mut String, block: &str, rest: &str) {
    let line = out[out.rfind('\n').map_or(0, |at| at + 1)..].to_owned();
    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
    if line.trim().is_empty() {
        out.truncate(out.len() - line.len());
    } else {
        out.truncate(out.trim_end_matches([' ', '\t']).len());
        out.push('\n');
    }
    if !out.is_empty() && !out.ends_with("\n\n") {
        out.push('\n');
    }
    for (index, line) in block.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if !line.is_empty() {
            out.push_str(&indent);
            out.push_str(line);
        }
    }
    match rest.strip_prefix('\n').or_else(|| rest.strip_prefix("\r\n")) {
        _ if rest.is_empty() => out.push('\n'),
        Some(after) => {
            if !after.lines().next().unwrap_or_default().trim().is_empty() {
                out.push('\n');
            }
        }
        None => {
            out.push_str("\n\n");
            out.push_str(&indent);
        }
    }
}
