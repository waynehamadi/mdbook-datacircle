use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;

/// The API's address.
pub const BASE_URL: &str = "https://api.datacircle.dev/v1";

const AGENT: &str = concat!("mdbook-datacircle/", env!("CARGO_PKG_VERSION"));

/// The longest a 429 is waited for, and the wait when its Retry-After says none.
const LONGEST_WAIT: u64 = 60;

/// Why a call gave no table.
#[derive(Debug, Clone, PartialEq)]
pub enum CallError {
    /// The API refused the call, in its own words: a slug it doesn't know, a limit out of its bounds. The book's
    /// directive is wrong, so the build stops whatever `on-error` says.
    Refused(String),
    /// The API couldn't be reached or failed, or asked to wait twice: the build stops, or warns with `on-error = "warn"`.
    Down(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::Refused(words) | CallError::Down(words) => f.write_str(words),
        }
    }
}

/// The preprocessor's calls to the API. A call the book makes twice is made once.
pub struct Client {
    base: String,
    agent: ureq::Agent,
    answers: HashMap<String, Result<Value, CallError>>,
}

impl Client {
    pub fn new(base: impl Into<String>) -> Self {
        // ureq's gzip feature asks for gzip and unpacks it: some answers pass 10 MB whole.
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent(AGENT)
            .build()
            .into();
        Self {
            base: base.into().trim_end_matches('/').to_owned(),
            agent,
            answers: HashMap::new(),
        }
    }

    /// One GET of the API, its JSON decoded, a 429 waited for once as its Retry-After says.
    pub fn get(&mut self, path: &str, query: &[(&str, String)]) -> Result<Value, CallError> {
        let key = format!("{path}?{query:?}");
        if let Some(answer) = self.answers.get(&key) {
            return answer.clone();
        }
        let answer = self.call(path, query);
        self.answers.insert(key, answer.clone());
        answer
    }

    fn call(&self, path: &str, query: &[(&str, String)]) -> Result<Value, CallError> {
        let mut waited = false;
        loop {
            let mut response = self
                .agent
                .get(format!("{}{path}", self.base))
                .query_pairs(query.iter().map(|(key, value)| (*key, value.as_str())))
                .header("Accept", "application/json")
                .call()
                .map_err(|error| CallError::Down(format!("can't reach Datacircle's API: {error}")))?;
            let status = response.status().as_u16();
            if status == 429 && !waited {
                waited = true;
                let seconds = response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.trim().parse::<u64>().ok())
                    .filter(|seconds| (1..=LONGEST_WAIT).contains(seconds))
                    .unwrap_or(LONGEST_WAIT);
                eprintln!("mdbook-datacircle: Datacircle's API asks to wait, waiting {seconds} s");
                std::thread::sleep(Duration::from_secs(seconds));
                continue;
            }
            let body = response
                .body_mut()
                .with_config()
                .limit(256 * 1024 * 1024)
                .read_to_vec()
                .map_err(|error| CallError::Down(format!("Datacircle's API answer was cut: {error}")))?;
            let words = || {
                serde_json::from_slice::<Value>(&body)
                    .ok()
                    .and_then(|answer| answer.get("error")?.as_str().map(str::to_owned))
                    .filter(|words| !words.is_empty())
                    .unwrap_or_else(|| format!("Datacircle's API answered {status}"))
            };
            if status == 429 {
                return Err(CallError::Down(words()));
            }
            if (400..500).contains(&status) {
                return Err(CallError::Refused(words()));
            }
            if status != 200 {
                return Err(CallError::Down(format!("Datacircle's API answered {status}")));
            }
            return serde_json::from_slice(&body)
                .map_err(|error| CallError::Down(format!("Datacircle's API answer is not JSON: {error}")));
        }
    }
}

/// A path segment of a URL: an API's or a provider's slug or name, like `Bright Data`.
pub(crate) fn segment(text: &str) -> String {
    let mut out = String::new();
    for byte in text.trim().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
