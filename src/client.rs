use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_ATTEMPTS: u32 = 3;
const RETRY_SLEEP: Duration = Duration::from_millis(300);

/// Blocking HTTP client for a Gen 2 PowerView hub.
///
/// Wraps a `reqwest::blocking::Client` with the hub base URL, a 5s timeout, and
/// a small retry loop (3 attempts) on connection-level errors since the hub is
/// flaky under load. HTTP status errors (4xx/5xx) are NOT retried — they are
/// returned immediately with context.
pub struct HubClient {
    base_url: String,
    client: Client,
}

impl HubClient {
    /// Build a client for the given hub address (host or host:port, no scheme).
    pub fn new(hub: &str) -> Result<Self> {
        let client = Client::builder()
            .timeout(TIMEOUT)
            .build()
            .context("failed to build HTTP client")?;
        let base_url = format!("http://{}", hub.trim_end_matches('/'));
        Ok(Self { base_url, client })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    /// GET a path under the hub and parse the JSON body.
    pub fn get_json(&self, path: &str) -> Result<Value> {
        let url = self.url(path);
        let resp = self.send_with_retry(|| self.client.get(&url).send())?;
        let resp = resp
            .error_for_status()
            .with_context(|| format!("GET {url} returned an error status"))?;
        resp.json()
            .with_context(|| format!("failed to parse JSON from GET {url}"))
    }

    /// PUT a JSON body to a path under the hub and parse the JSON response.
    pub fn put_json(&self, path: &str, body: &Value) -> Result<Value> {
        let url = self.url(path);
        let resp = self.send_with_retry(|| self.client.put(&url).json(body).send())?;
        let resp = resp
            .error_for_status()
            .with_context(|| format!("PUT {url} returned an error status"))?;
        resp.json()
            .with_context(|| format!("failed to parse JSON from PUT {url}"))
    }

    /// Run a request closure, retrying on connection errors (not HTTP statuses).
    fn send_with_retry<F>(&self, mut send: F) -> Result<reqwest::blocking::Response>
    where
        F: FnMut() -> reqwest::Result<reqwest::blocking::Response>,
    {
        let mut last_err = None;
        for attempt in 1..=MAX_ATTEMPTS {
            match send() {
                Ok(resp) => return Ok(resp),
                Err(e) => {
                    last_err = Some(e);
                    if attempt < MAX_ATTEMPTS {
                        sleep(RETRY_SLEEP);
                    }
                }
            }
        }
        Err(last_err.expect("at least one attempt was made")).with_context(|| {
            format!(
                "request to {} failed after {MAX_ATTEMPTS} attempts",
                self.base_url
            )
        })
    }
}
