//! HTTP behind a small trait so the agent loop can be tested without a network.

use std::future::Future;
use std::time::Duration;

use serde_json::Value;

pub struct HttpRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

#[derive(Debug)]
pub enum HttpError {
    /// The server answered with an error status. `message` is the body (cut).
    Status {
        code: u16,
        message: String,
        retry_after: Option<u64>,
    },
    /// Could not reach the server at all.
    Connect(String),
    /// Anything else (stream cut, timeout, bad body).
    Other(String),
}

pub trait Body: Send {
    /// The next piece of the body, `None` at the end.
    fn chunk(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, HttpError>> + Send;
}

pub trait Transport: Send + Sync {
    type Body: Body;
    /// POSTs JSON and returns the streaming body of a successful answer.
    fn post(&self, req: HttpRequest) -> impl Future<Output = Result<Self::Body, HttpError>> + Send;
    fn get(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> impl Future<Output = Result<Value, HttpError>> + Send;
}

pub struct Http(reqwest::Client);

impl Http {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            // Long gaps are normal while a model thinks; providers send pings.
            .read_timeout(Duration::from_secs(180))
            .user_agent(concat!("Worket/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        Http(client)
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

fn classify(e: reqwest::Error) -> HttpError {
    if e.is_connect() {
        HttpError::Connect(e.to_string())
    } else {
        HttpError::Other(e.to_string())
    }
}

async fn check(resp: reqwest::Response) -> Result<reqwest::Response, HttpError> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .map(|s| s.ceil().max(0.0) as u64);
    let mut message = resp.text().await.unwrap_or_default();
    if message.len() > 2000 {
        let mut cut = 2000;
        while !message.is_char_boundary(cut) {
            cut -= 1;
        }
        message.truncate(cut);
    }
    Err(HttpError::Status {
        code: status.as_u16(),
        message,
        retry_after,
    })
}

pub struct HttpBody(reqwest::Response);

impl Body for HttpBody {
    async fn chunk(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        self.0
            .chunk()
            .await
            .map(|c| c.map(|b| b.to_vec()))
            .map_err(classify)
    }
}

impl Transport for Http {
    type Body = HttpBody;

    async fn post(&self, req: HttpRequest) -> Result<HttpBody, HttpError> {
        let mut rb = self.0.post(&req.url).json(&req.body);
        for (k, v) in &req.headers {
            rb = rb.header(k, v);
        }
        let resp = rb.send().await.map_err(classify)?;
        Ok(HttpBody(check(resp).await?))
    }

    async fn get(&self, url: &str, headers: &[(String, String)]) -> Result<Value, HttpError> {
        let mut rb = self.0.get(url).timeout(Duration::from_secs(30));
        for (k, v) in headers {
            if k != "content-type" {
                rb = rb.header(k, v);
            }
        }
        let resp = check(rb.send().await.map_err(classify)?).await?;
        resp.json::<Value>().await.map_err(classify)
    }
}
