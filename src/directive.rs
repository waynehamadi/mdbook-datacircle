use crate::client::{CallError, Client, segment};
use crate::table;

/// One `{{#datacircle ...}}`: what it asks the API for.
#[derive(Debug, Clone, PartialEq)]
pub enum Directive {
    /// `apis [words]`: every API, or those whose name or slug holds every word.
    Apis { words: String },
    /// `best <api> [limit=N] [columns=...]`: the API's plans, best first.
    Best {
        api: String,
        limit: Option<String>,
        columns: Option<Vec<String>>,
    },
    /// `plans [words] [api=...] [sort=...] [limit=N] [offset=N] [columns=...]`: the plans whose provider or plan
    /// name holds every word.
    Plans {
        query: String,
        api: Option<String>,
        sort: Option<String>,
        limit: Option<String>,
        offset: Option<String>,
        columns: Option<Vec<String>>,
    },
    /// `provider <provider>`: the provider's rank and plans on each API it sells.
    Provider { provider: String },
}

const USAGE: &str = "write apis, best <api>, plans [words] or provider <provider> after #datacircle";

impl Directive {
    /// What follows `{{#datacircle`, up to its `}}`. A value with spaces goes in double quotes: `api="Employee email"`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let tokens = tokens(text)?;
        let Some((command, tokens)) = tokens.split_first() else {
            return Err(USAGE.into());
        };
        let mut words = Vec::new();
        let mut options = Vec::new();
        for token in tokens {
            match token.split_once('=') {
                Some((key, value)) if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphabetic()) => {
                    options.push((key.to_owned(), value.to_owned()))
                }
                _ => words.push(token.as_str()),
            }
        }
        let words = words.join(" ");
        let takes: &[&str] = match command.as_str() {
            "apis" | "provider" => &[],
            "best" => &["limit", "columns"],
            "plans" => &["api", "sort", "limit", "offset", "columns"],
            other => return Err(format!("{other} is no command: {USAGE}")),
        };
        let option = |name: &str| {
            options
                .iter()
                .rev()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        if let Some((key, _)) = options.iter().find(|(key, _)| !takes.contains(&key.as_str())) {
            return Err(if takes.is_empty() {
                format!("{command} takes no option, not {key}=")
            } else {
                format!("{command} takes {}=, not {key}=", takes.join("=, "))
            });
        }
        let columns = option("columns").map(|columns| {
            columns
                .split(',')
                .map(|column| column.trim().to_owned())
                .filter(|column| !column.is_empty())
                .collect::<Vec<_>>()
        });
        if columns.as_ref().is_some_and(Vec::is_empty) {
            return Err("columns= names the plan's keys to show, like columns=provider,plan,score".into());
        }
        Ok(match command.as_str() {
            "apis" => Directive::Apis { words },
            "best" if words.is_empty() => {
                return Err("give the API's slug or name after best, like best email-finder".into());
            }
            "best" => Directive::Best {
                api: words,
                limit: option("limit"),
                columns,
            },
            "plans" => Directive::Plans {
                query: words,
                api: option("api"),
                sort: option("sort"),
                limit: option("limit"),
                offset: option("offset"),
                columns,
            },
            _ if words.is_empty() => {
                return Err("give the provider's slug or name after provider, like provider bright-data".into());
            }
            _ => Directive::Provider { provider: words },
        })
    }

    /// The directive's table, from its call to the API.
    pub fn table(&self, client: &mut Client) -> Result<String, CallError> {
        match self {
            Directive::Apis { words } => {
                let answer = client.get("/apis", &[])?;
                Ok(table::apis(&answer, words))
            }
            Directive::Best { api, limit, columns } => {
                let mut query = Vec::new();
                if let Some(limit) = limit {
                    query.push(("limit", limit.clone()));
                }
                let answer = client.get(&format!("/apis/{}/best", segment(api)), &query)?;
                Ok(table::plans(&answer, columns.as_deref(), false))
            }
            Directive::Plans {
                query: words,
                api,
                sort,
                limit,
                offset,
                columns,
            } => {
                let mut query = Vec::new();
                for (key, value) in [("query", Some(words)), ("api", api.as_ref()), ("sort", sort.as_ref())] {
                    if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
                        query.push((key, value.trim().to_owned()));
                    }
                }
                for (key, value) in [("limit", limit), ("offset", offset)] {
                    if let Some(value) = value {
                        query.push((key, value.clone()));
                    }
                }
                let answer = client.get("/plans", &query)?;
                let one_api = api.as_ref().is_some_and(|api| !api.trim().is_empty());
                Ok(table::plans(&answer, columns.as_deref(), !one_api))
            }
            Directive::Provider { provider } => {
                let answer = client.get(&format!("/providers/{}", segment(provider)), &[])?;
                Ok(table::provider(&answer))
            }
        }
    }
}

/// The directive's words, split on spaces, a double-quoted run kept whole.
fn tokens(text: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    tokens.push(std::mem::take(&mut token));
                    started = false;
                }
            }
            c => {
                token.push(c);
                started = true;
            }
        }
    }
    if quoted {
        return Err("a double quote is left open".into());
    }
    if started {
        tokens.push(token);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_command() {
        assert_eq!(
            Directive::parse(" apis  email ").unwrap(),
            Directive::Apis { words: "email".into() }
        );
        assert_eq!(
            Directive::parse("best Employee email limit=3").unwrap(),
            Directive::Best {
                api: "Employee email".into(),
                limit: Some("3".into()),
                columns: None
            }
        );
        assert_eq!(
            Directive::parse(r#"plans bright data api="Employee profile" sort=price columns=provider,plan,score"#)
                .unwrap(),
            Directive::Plans {
                query: "bright data".into(),
                api: Some("Employee profile".into()),
                sort: Some("price".into()),
                limit: None,
                offset: None,
                columns: Some(vec!["provider".into(), "plan".into(), "score".into()]),
            }
        );
        assert_eq!(
            Directive::parse(r#"provider "Bright Data""#).unwrap(),
            Directive::Provider {
                provider: "Bright Data".into()
            }
        );
    }

    #[test]
    fn refuses_what_it_cannot_ask() {
        assert!(Directive::parse("").unwrap_err().contains("apis, best"));
        assert!(
            Directive::parse("cheapest email")
                .unwrap_err()
                .contains("cheapest is no command")
        );
        assert!(Directive::parse("best").unwrap_err().contains("after best"));
        assert!(Directive::parse("provider").unwrap_err().contains("after provider"));
        assert!(
            Directive::parse("best email-finder sort=price")
                .unwrap_err()
                .contains("not sort=")
        );
        assert!(
            Directive::parse("apis limit=3")
                .unwrap_err()
                .contains("takes no option")
        );
        assert!(
            Directive::parse("plans api=\"Employee email")
                .unwrap_err()
                .contains("double quote")
        );
        assert!(Directive::parse("best x columns=,").unwrap_err().contains("columns="));
    }
}
