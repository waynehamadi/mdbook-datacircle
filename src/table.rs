//! The API's answers as Markdown tables, each with a line under it that credits Datacircle and links its page.

use serde_json::Value;

const HOME: &str = "https://datacircle.dev";

/// A plan's columns when the directive names none.
const PLAN_COLUMNS: [&str; 8] = [
    "rank",
    "provider",
    "plan",
    "call",
    "score",
    "perThousand",
    "notFoundPerThousand",
    "billing",
];

/// What stands in a table's place when the API can't answer and the book says `on-error = "warn"`.
pub fn unavailable() -> String {
    format!("This table is on [Datacircle]({HOME}).")
}

/// `GET /apis`: each API whose name or slug holds every word.
pub fn apis(answer: &Value, words: &str) -> String {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let rows: Vec<Vec<String>> = list(answer)
        .iter()
        .filter(|api| {
            let names = format!("{} {}", text(&api["api"]), text(&api["slug"])).to_lowercase();
            words.iter().all(|word| names.contains(word.as_str()))
        })
        .map(|api| {
            let best = &api["best"];
            let best_plan = if best.is_object() {
                let name = format!("{}, {}", text(&best["provider"]), text(&best["plan"]));
                link(&name, page(&api["bestPage"]).or(page(&api["sheetPage"])))
            } else {
                String::new()
            };
            vec![
                link(text(&api["api"]), page(&api["sheetPage"])),
                cell("plans", &api["plans"]),
                cell("providers", &api["providers"]),
                best_plan,
                cell("score", &best["score"]),
                cell("perThousand", &best["perThousand"]),
            ]
        })
        .collect();
    let header = ["API", "Plans", "Providers", "Best plan", "Score", "$ per 1,000"];
    block(&header.map(String::from), &rows, "No API found.", HOME)
}

/// `GET /apis/{slug}/best` and `GET /plans`: their plans, in `columns` or the default ones, with the API's column
/// when the plans may be of many APIs.
pub fn plans(answer: &Value, columns: Option<&[String]>, many_apis: bool) -> String {
    let columns: Vec<&str> = match columns {
        Some(columns) => columns.iter().map(String::as_str).collect(),
        None if many_apis => {
            let mut columns = PLAN_COLUMNS.to_vec();
            columns.insert(1, "api");
            columns
        }
        None => PLAN_COLUMNS.to_vec(),
    };
    let rows: Vec<Vec<String>> = list(&answer["plans"])
        .iter()
        .map(|plan| {
            columns
                .iter()
                .map(|column| match *column {
                    "plan" => link(text(&plan["plan"]), page(&plan["page"])),
                    column => cell(column, &plan[column]),
                })
                .collect()
        })
        .collect();
    let header: Vec<String> = columns.iter().map(|column| label(column)).collect();
    let source = page(&answer["bestPage"]).or(page(&answer["sheetPage"])).unwrap_or(HOME);
    block(&header, &rows, "No plan found.", source)
}

/// `GET /providers/{slug}`: each API the provider sells, its rank there and its best plan.
pub fn provider(answer: &Value) -> String {
    let rows: Vec<Vec<String>> = list(&answer["apis"])
        .iter()
        .map(|api| {
            let plans = list(&api["plans"]);
            let best = plans
                .iter()
                .min_by_key(|plan| plan["rank"].as_u64().unwrap_or(u64::MAX))
                .copied()
                .unwrap_or(&Value::Null);
            vec![
                link(text(&api["api"]), page(&api["bestPage"]).or(page(&api["sheetPage"]))),
                cell("rank", &api["rank"]),
                group(&plans.len().to_string()),
                if best.is_object() {
                    link(text(&best["plan"]), page(&best["page"]))
                } else {
                    String::new()
                },
                cell("score", &best["score"]),
                cell("perThousand", &best["perThousand"]),
            ]
        })
        .collect();
    let header = ["API", "Rank", "Plans", "Best plan", "Score", "$ per 1,000"];
    block(&header.map(String::from), &rows, "No API found.", HOME)
}

/// A table, or `empty` when it has no row, then the line that credits Datacircle.
fn block(header: &[String], rows: &[Vec<String>], empty: &str, source: &str) -> String {
    let mut out = String::new();
    if rows.is_empty() {
        out.push_str(empty);
        out.push('\n');
    } else {
        out.push_str(&format!("| {} |\n", header.join(" | ")));
        out.push_str(&format!("|{}\n", header.iter().map(|_| " --- |").collect::<String>()));
        for row in rows {
            out.push_str(&format!("| {} |\n", row.join(" | ")));
        }
    }
    out.push_str(&format!("\nSource: [Datacircle]({})", url(source)));
    out
}

fn list(value: &Value) -> Vec<&Value> {
    value.as_array().map(|items| items.iter().collect()).unwrap_or_default()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// A page's address from the answer, where it has one.
fn page(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|page| page.starts_with("https://") || page.starts_with("http://"))
}

/// A column's header: the default columns' in words, any other the plan's own key.
fn label(column: &str) -> String {
    match column {
        "rank" => "Rank",
        "api" => "API",
        "provider" => "Provider",
        "plan" => "Plan",
        "call" => "Call",
        "score" => "Score",
        "perThousand" => "$ per 1,000",
        "notFoundPerThousand" => "Not found, $ per 1,000",
        "billing" => "Billing",
        other => other,
    }
    .to_owned()
}

/// One value as a table cell: a price in dollars, a score of none as N/A, a list joined, an address linked.
fn cell(column: &str, value: &Value) -> String {
    match value {
        Value::Null if column == "score" => "N/A".into(),
        Value::Null => String::new(),
        Value::Bool(yes) => (if *yes { "yes" } else { "no" }).into(),
        Value::Number(number) if column.ends_with("PerThousand") || column == "perThousand" => {
            format!("${}", group(&number.to_string()))
        }
        Value::Number(number) => group(&number.to_string()),
        Value::String(text) if page(value).is_some() => format!("<{}>", url(text)),
        Value::String(text) => escape(text),
        Value::Array(items) => items
            .iter()
            .map(|item| cell(column, item))
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(_) => escape(&value.to_string()),
    }
}

/// Text as a link to `page`, or as text where there is none.
fn link(text: &str, page: Option<&str>) -> String {
    match page {
        Some(page) => format!("[{}]({})", escape(text), url(page)),
        None => escape(text),
    }
}

/// Text that Markdown and a table's cells show as it is.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' | '#' | '!' => {
                out.push('\\');
                out.push(c);
            }
            '\r' | '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// An address that a Markdown link takes as it is.
fn url(page: &str) -> String {
    page.replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
        .replace('|', "%7C")
        .replace('>', "%3E")
}

/// A number with its thousands apart: 4554 as 4,554.
fn group(number: &str) -> String {
    let (sign, number) = number.strip_prefix('-').map_or(("", number), |rest| ("-", rest));
    let (whole, fraction) = number
        .split_once('.')
        .map_or((number, None), |(whole, fraction)| (whole, Some(fraction)));
    if !whole.bytes().all(|b| b.is_ascii_digit()) {
        return format!("{sign}{number}");
    }
    let mut out = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    match fraction {
        Some(fraction) => format!("{sign}{out}.{fraction}"),
        None => format!("{sign}{out}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cells() {
        assert_eq!(group("4554"), "4,554");
        assert_eq!(group("1234567.5"), "1,234,567.5");
        assert_eq!(group("12"), "12");
        assert_eq!(cell("perThousand", &json!(0.1497)), "$0.1497");
        assert_eq!(cell("notFoundPerThousand", &json!(0)), "$0");
        assert_eq!(cell("score", &Value::Null), "N/A");
        assert_eq!(cell("rank", &Value::Null), "");
        assert_eq!(cell("checks", &json!(["mailbox", "catch-all"])), "mailbox, catch-all");
        assert_eq!(cell("docs", &json!("https://x.dev/a b")), "<https://x.dev/a%20b>");
        assert_eq!(cell("plan", &json!("Pro | 5k [beta]")), r"Pro \| 5k \[beta\]");
        assert_eq!(cell("noRateLimit", &json!(false)), "no");
    }

    #[test]
    fn plans_table() {
        let answer = json!({
            "bestPage": "https://datacircle.dev/best-email-finder-api",
            "plans": [{"rank": 1, "api": "Employee email", "provider": "GetProspect", "plan": "Growth 50k",
                       "page": "https://datacircle.dev/p/1", "call": "Email Finder", "score": 84.1, "perThousand": 7.98,
                       "notFoundPerThousand": 0, "billing": "monthly"}]
        });
        assert_eq!(
            plans(&answer, None, false),
            "| Rank | Provider | Plan | Call | Score | $ per 1,000 | Not found, $ per 1,000 | Billing |\n\
             | --- | --- | --- | --- | --- | --- | --- | --- |\n\
             | 1 | GetProspect | [Growth 50k](https://datacircle.dev/p/1) | Email Finder | 84.1 | $7.98 | $0 | monthly |\n\
             \nSource: [Datacircle](https://datacircle.dev/best-email-finder-api)"
        );
        let columns = ["provider".to_owned(), "latencyMs".to_owned()];
        assert!(plans(&answer, Some(&columns), true).starts_with("| Provider | latencyMs |\n| --- | --- |\n"));
        assert_eq!(
            plans(&json!({"plans": []}), None, true),
            "No plan found.\n\nSource: [Datacircle](https://datacircle.dev)"
        );
    }
}
