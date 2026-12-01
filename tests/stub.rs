//! The preprocessor on a stub API on 127.0.0.1: what each directive asks, the book it gives back to each mdBook, the
//! waits and the failures.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::write::GzEncoder;
use mdbook_datacircle::Preprocessor;
use serde_json::{Value, json};

/// Each request's target, its headers in lowercase, and when it came.
type Seen = Arc<Mutex<Vec<(String, String, Instant)>>>;

/// A stub of the API: answers each request with the next of `answers`, gzipped when the request asks for it.
fn stub(answers: Vec<(u16, &'static str, String)>) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    std::thread::spawn(move || {
        for (status, headers, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let target = line.split_whitespace().nth(1).unwrap_or_default().to_owned();
            let mut sent = String::new();
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                    break;
                }
                sent.push_str(&header.to_lowercase());
            }
            let gzip = sent.contains("accept-encoding: gzip");
            kept.lock().unwrap().push((target, sent, Instant::now()));
            let body = if gzip {
                let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(body.as_bytes()).unwrap();
                encoder.finish().unwrap()
            } else {
                body.into_bytes()
            };
            let reply = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{}{headers}\r\n",
                body.len(),
                if gzip { "Content-Encoding: gzip\r\n" } else { "" },
            );
            stream.write_all(reply.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    (base, seen)
}

fn targets(seen: &Seen) -> Vec<String> {
    seen.lock()
        .unwrap()
        .iter()
        .map(|(target, _, _)| target.clone())
        .collect()
}

/// mdBook's input: its context, with `config` as `[preprocessor.datacircle]`, and a book of one chapter in mdBook
/// 0.4's shape (`sections`) or 0.5's (`items`).
fn input(content: &str, config: Value, items: &str) -> String {
    let chapter = json!({"Chapter": {"name": "One", "content": content, "number": [1], "sub_items": [
        {"Chapter": {"name": "Two", "content": "{{#datacircle apis}}", "number": [1, 1], "sub_items": [],
                     "path": "two.md", "source_path": "two.md", "parent_names": ["One"]}}
    ], "path": "one.md", "source_path": "one.md", "parent_names": []}});
    let mut book = json!({items: [{"PartTitle": "Part"}, chapter, "Separator"]});
    if items == "sections" {
        book["__non_exhaustive"] = Value::Null;
    }
    let context = json!({"root": "/book", "renderer": "html", "mdbook_version": "0.5.4",
                         "config": {"book": {"title": "T"}, "preprocessor": {"datacircle": config}}});
    serde_json::to_string(&json!([context, book])).unwrap()
}

fn chapters(output: &str, items: &str) -> (String, String) {
    let book: Value = serde_json::from_str(output).unwrap();
    let one = &book[items][1]["Chapter"];
    (
        one["content"].as_str().unwrap().to_owned(),
        one["sub_items"][0]["Chapter"]["content"].as_str().unwrap().to_owned(),
    )
}

const APIS: &str = r#"[
  {"api": "Employee email", "slug": "email-finder", "plans": 5455, "providers": 300,
   "sheetPage": "https://datacircle.dev/email-finder-api-pricing", "bestPage": "https://datacircle.dev/best-email-finder-api",
   "best": {"provider": "GetProspect", "plan": "Growth 50k", "score": 84.1, "perThousand": 7.98}},
  {"api": "Tech stack", "slug": "tech-stack", "plans": 12, "providers": 3,
   "sheetPage": "https://datacircle.dev/tech-stack-api-pricing", "bestPage": null, "best": null}
]"#;

fn best() -> String {
    json!({"api": "Employee email", "slug": "email-finder", "total": 5455,
           "sheetPage": "https://datacircle.dev/email-finder-api-pricing",
           "bestPage": "https://datacircle.dev/best-email-finder-api",
           "plans": [{"rank": 1, "provider": "GetProspect", "plan": "Growth 50k", "call": "Email Finder", "score": 84.1,
                      "perThousand": 7.98, "notFoundPerThousand": 0, "billing": "monthly", "latencyMs": 81,
                      "page": "https://datacircle.dev/find-email-apis/getprospect/x"}]})
    .to_string()
}

#[test]
fn every_directive_in_both_shapes() {
    for items in ["sections", "items"] {
        let provider = json!({"provider": "Bright Data", "slug": "bright-data", "website": "https://brightdata.com",
            "apis": [{"api": "Employee profile", "slug": "linkedin-profile", "rank": 87,
                      "sheetPage": "https://datacircle.dev/linkedin-profile-api-pricing", "bestPage": null,
                      "plans": [{"plan": "Pay as you go", "rank": 300, "score": 40, "perThousand": 1.5, "page": "https://datacircle.dev/p/2"},
                                {"plan": "Scale", "rank": 120, "score": 55.5, "perThousand": 0.98, "page": "https://datacircle.dev/p/3"}]}]});
        let plans = json!({"total": 0, "offset": 10, "sheetPage": null, "bestPage": null, "plans": []});
        let (base, seen) = stub(vec![
            (200, "", best()),
            (200, "", APIS.to_owned()),
            (200, "", plans.to_string()),
            (200, "", provider.to_string()),
        ]);
        let content = "# One\n\
            {{#datacircle best Employee email limit=1 columns=provider,plan,latencyMs}}\n\
            \n- item\n\n  {{#datacircle apis email}}\n\n\
            Text {{#datacircle plans \"a b\" api= sort=price offset=10}} after.\n\
            {{#datacircle provider Bright Data}}\n\
            {{#datacircle best Employee email limit=1 columns=provider,plan,latencyMs}}\n\
            \\{{#datacircle best x}} {{#datacircled}} {{#include x.md}}\n";
        let output = Preprocessor::run(&input(content, json!({}), items), &base).unwrap();
        let (one, two) = chapters(&output, items);
        assert_eq!(
            targets(&seen),
            [
                "/v1/apis/Employee%20email/best?limit=1",
                "/v1/apis",
                "/v1/plans?query=a%20b&sort=price&offset=10",
                "/v1/providers/Bright%20Data",
            ],
            "a call the book makes twice is made once"
        );
        for (_, headers, _) in seen.lock().unwrap().iter() {
            assert!(headers.contains("accept-encoding: gzip"), "{headers}");
            assert!(headers.contains("user-agent: mdbook-datacircle/"), "{headers}");
        }
        let best_table = "| Provider | Plan | latencyMs |\n\
             | --- | --- | --- |\n\
             | GetProspect | [Growth 50k](https://datacircle.dev/find-email-apis/getprospect/x) | 81 |\n\
             \nSource: [Datacircle](https://datacircle.dev/best-email-finder-api)\n";
        let expected = format!(
            "# One\n\n{best_table}\n- item\n\n  \
             | API | Plans | Providers | Best plan | Score | $ per 1,000 |\n  \
             | --- | --- | --- | --- | --- | --- |\n  \
             | [Employee email](https://datacircle.dev/email-finder-api-pricing) | 5,455 | 300 | \
             [GetProspect, Growth 50k](https://datacircle.dev/best-email-finder-api) | 84.1 | $7.98 |\n\n  \
             Source: [Datacircle](https://datacircle.dev)\n\n\
             Text\n\nNo plan found.\n\nSource: [Datacircle](https://datacircle.dev)\n\n after.\n\n\
             | API | Rank | Plans | Best plan | Score | $ per 1,000 |\n\
             | --- | --- | --- | --- | --- | --- |\n\
             | [Employee profile](https://datacircle.dev/linkedin-profile-api-pricing) | 87 | 2 | \
             [Scale](https://datacircle.dev/p/3) | 55.5 | $0.98 |\n\
             \nSource: [Datacircle](https://datacircle.dev)\n\n{best_table}\n\
             {{{{#datacircle best x}}}} {{{{#datacircled}}}} {{{{#include x.md}}}}\n"
        );
        assert_eq!(one, expected);
        assert!(two.starts_with("| API | Plans |"), "{two}");
        assert!(two.contains("| [Tech stack](https://datacircle.dev/tech-stack-api-pricing) | 12 | 3 |  | N/A |  |"));
        let book: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(book[items][0], json!({"PartTitle": "Part"}));
        assert_eq!(book[items][2], json!("Separator"));
        assert_eq!(book.get("__non_exhaustive").is_some(), items == "sections");
    }
}

#[test]
fn a_refusal_stops_the_build_in_the_apis_words() {
    let (base, _) = stub(vec![(
        404,
        "",
        r#"{"error": "no API has the slug nope", "slugs": []}"#.into(),
    )]);
    let error = Preprocessor::run(
        &input("{{#datacircle best nope}}", json!({"on-error": "warn"}), "items"),
        &base,
    )
    .unwrap_err();
    assert_eq!(error, "one.md: {{#datacircle best nope}}: no API has the slug nope");
}

#[test]
fn a_wrong_directive_stops_the_build() {
    let error = Preprocessor::run(
        &input("{{#datacircle cheapest}}", json!({}), "items"),
        "http://127.0.0.1:9",
    )
    .unwrap_err();
    assert!(
        error.starts_with("one.md: {{#datacircle cheapest}}: cheapest is no command"),
        "{error}"
    );
    let error = Preprocessor::run(&input("", json!({"on-error": "skip"}), "items"), "http://127.0.0.1:9").unwrap_err();
    assert!(error.contains("on-error is \"fail\" or \"warn\""), "{error}");
}

#[test]
fn an_api_down_stops_the_build_or_warns() {
    let (base, _) = stub(vec![(503, "", "{}".into())]);
    let error = Preprocessor::run(&input("{{#datacircle apis}}", json!({}), "items"), &base).unwrap_err();
    assert_eq!(error, "one.md: {{#datacircle apis}}: Datacircle's API answered 503");
    let (base, _) = stub(vec![(503, "", "{}".into())]);
    let output = Preprocessor::run(
        &input("{{#datacircle apis}}", json!({"on-error": "warn"}), "items"),
        &base,
    )
    .unwrap();
    let (one, two) = chapters(&output, "items");
    assert_eq!(one, "This table is on [Datacircle](https://datacircle.dev).\n");
    assert_eq!(two, one, "the failed call is not made again");
    let output = Preprocessor::run(
        &input("{{#datacircle apis}}", json!({"on-error": "warn"}), "items"),
        "http://127.0.0.1:9",
    )
    .unwrap();
    assert_eq!(
        chapters(&output, "items").0,
        "This table is on [Datacircle](https://datacircle.dev).\n"
    );
}

#[test]
fn a_429_is_waited_once() {
    let (base, seen) = stub(vec![
        (429, "Retry-After: 1\r\n", r#"{"error": "60 calls a minute"}"#.into()),
        (200, "", APIS.to_owned()),
    ]);
    Preprocessor::run(&input("{{#datacircle apis}}", json!({}), "items"), &base).unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen[1].2.duration_since(seen[0].2) >= Duration::from_millis(950));

    let (base, _) = stub(vec![
        (429, "Retry-After: 1\r\n", r#"{"error": "60 calls a minute"}"#.into()),
        (429, "Retry-After: 1\r\n", r#"{"error": "60 calls a minute"}"#.into()),
    ]);
    let error = Preprocessor::run(&input("{{#datacircle apis}}", json!({}), "items"), &base).unwrap_err();
    assert_eq!(error, "one.md: {{#datacircle apis}}: 60 calls a minute");
}
