use super::{CENTER_REQUEST_TIMEOUT, client_builder, discover, read_payload, valid_reply};
use anyhow::{Result, anyhow};
use reqwest::Client;
use ruxhop_core::Engine;
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::time::{Instant as Deadline, timeout_at};

#[cfg(test)]
mod tests;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const REUSE_FOR: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy)]
enum CollectError {
    Connect,
    Timeout,
    RequestTimeout,
    GatewayTimeout,
    Incomplete,
    Expired,
    Rate,
}

impl CollectError {
    // Only the first label reaches the UI. The second is for the timing log.
    fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Connect => ("oauthConnect", "connectFailed"),
            Self::Timeout => ("oauthCollectTimeout", "timeout"),
            Self::RequestTimeout => ("oauthCollectTimeout", "408"),
            Self::GatewayTimeout => ("oauthGatewayTimeout", "504"),
            Self::Incomplete => ("oauthIncomplete", "incomplete"),
            Self::Expired => ("expired", "401"),
            Self::Rate => ("rate", "429"),
        }
    }
}

struct WarmClient {
    origin: String,
    verified: Instant,
    client: Client,
}

pub(super) struct DesktopHttp {
    dir: PathBuf,
    warm: Mutex<Option<WarmClient>>,
}

fn fresh_client(origin: &str) -> Result<Client> {
    // Only this module may decide to retry the single-use exchange.
    Ok(client_builder(origin)
        .retry(reqwest::retry::never())
        .connect_timeout(CONNECT_TIMEOUT)
        .pool_idle_timeout(REUSE_FOR)
        .build()?)
}

impl DesktopHttp {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            warm: Mutex::new(None),
        }
    }

    fn client(&self, origin: &str) -> Result<Client> {
        let ready = self.warm.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(ready) = ready
            && ready.origin == origin
            && ready.verified.elapsed() < REUSE_FOR
        {
            return Ok(ready.client);
        }
        fresh_client(origin)
    }

    pub(super) async fn options(&self, origin: &str) -> Result<Value> {
        let started = Instant::now();
        let client = self.client(origin)?;
        let result = discover(&client, origin).await;
        if result.is_ok() {
            *self.warm.lock().unwrap_or_else(|e| e.into_inner()) = Some(WarmClient {
                origin: origin.to_owned(),
                verified: Instant::now(),
                client,
            });
        }
        let status = match &result {
            Ok(_) => "0",
            Err(error) if error.to_string() == "centerTimeout" => "timeout",
            Err(error) if error.to_string() == "rate" => "429",
            Err(_) => "failed",
        };
        Engine::record_login_timing(&self.dir, "oauthoptions", started, status);
        result
    }

    pub(super) async fn collect(
        &self,
        origin: &str,
        body: &Value,
        provider: &str,
        field: &str,
    ) -> Result<Value> {
        let url = &format!("{origin}/v1/oauth/desktop/collect");
        let deadline = Deadline::now() + CENTER_REQUEST_TIMEOUT;
        let attempt = |client: Client, op: &'static str| async move {
            let started = Instant::now();
            let result = timeout_at(deadline, exchange(&client, url, body, provider, field))
                .await
                .unwrap_or(Err(CollectError::Timeout));
            let status = result.as_ref().err().map_or("0", |error| error.labels().1);
            Engine::record_login_timing(&self.dir, op, started, status);
            result
        };
        // Once a POST could have reached the center, the ticket may be spent.
        let result = match attempt(self.client(origin)?, "oauthcollect").await {
            Err(CollectError::Connect) => attempt(fresh_client(origin)?, "oauthretry").await,
            other => other,
        };
        result.map_err(|error| anyhow!(error.labels().0))
    }
}

async fn exchange(
    client: &Client,
    url: &str,
    body: &Value,
    provider: &str,
    field: &str,
) -> Result<Value, CollectError> {
    let response = client
        .post(url)
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .map_err(|error| {
            if error.is_connect() {
                CollectError::Connect
            } else if error.is_timeout() {
                CollectError::Timeout
            } else {
                CollectError::Incomplete
            }
        })?;
    match response.status().as_u16() {
        408 => return Err(CollectError::RequestTimeout),
        504 => return Err(CollectError::GatewayTimeout),
        401 => return Err(CollectError::Expired),
        429 => return Err(CollectError::Rate),
        200 => (),
        _ => return Err(CollectError::Incomplete),
    }
    let data = read_payload(response).await.map_err(|error| {
        if error
            .downcast_ref::<reqwest::Error>()
            .is_some_and(reqwest::Error::is_timeout)
        {
            CollectError::Timeout
        } else {
            CollectError::Incomplete
        }
    })?;
    // Do not redirect the browser to the success screen for a bad reply.
    if !valid_reply(&data, provider, field) {
        return Err(CollectError::Incomplete);
    }
    Ok(data)
}
