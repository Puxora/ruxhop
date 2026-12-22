use std::{env, net::SocketAddr, path::PathBuf, time::Duration};

use anyhow::{Context, Result, ensure};
use reqwest::{Client, Url, redirect::Policy};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::limits::Quota;

const OFFICIAL_CENTER: &str = "https://app.ruxhop.com/";

pub struct Config {
    pub address: SocketAddr,
    pub public: Url,
    pub center: Url,
    pub token: String,
    pub invitation: Option<String>,
    pub capacity: usize,
    pub mbps: u32,
    pub quota: u64,
    pub ledger: PathBuf,
}

fn origin(key: &str, value: &str) -> Result<Url> {
    let url = Url::parse(value).with_context(|| format!("invalid {key}"))?;
    ensure!(
        url.scheme() == "https"
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none(),
        "{key} must be an HTTPS origin"
    );
    Ok(url)
}

fn center_origin(value: Option<&str>) -> Result<Url> {
    let center = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(OFFICIAL_CENTER);
    origin("NODE_CENTER", center)
}

impl Config {
    pub fn load() -> Result<Self> {
        let token = env::var("NODE_TOKEN").context("missing NODE_TOKEN")?;
        ensure!(
            token.len() == 64
                && token
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "invalid NODE_TOKEN"
        );
        let capacity = env::var("NODE_CONNECTIONS")
            .unwrap_or("64".into())
            .parse()?;
        let mbps = env::var("NODE_MBPS").unwrap_or("20".into()).parse()?;
        let quota: u64 = env::var("NODE_MONTHLY_GIB").unwrap_or("0".into()).parse()?;
        ensure!(
            (2..=100000).contains(&capacity)
                && (1..=100000).contains(&mbps)
                && quota <= (i64::MAX as u64 >> 30),
            "invalid resource limits"
        );
        let center = match env::var("NODE_CENTER") {
            Ok(value) => Some(value),
            Err(env::VarError::NotPresent) => None,
            Err(err) => return Err(err).context("NODE_CENTER"),
        };

        Ok(Self {
            address: env::var("NODE_LISTEN")
                .unwrap_or("127.0.0.1:3340".into())
                .parse()?,
            public: origin("NODE_URL", &env::var("NODE_URL").context("NODE_URL")?)?,
            center: center_origin(center.as_deref())?,
            token,
            invitation: env::var("NODE_INVITATION").ok().filter(|s| !s.is_empty()),
            capacity,
            mbps,
            quota: quota << 30,
            ledger: env::var("NODE_LEDGER")
                .unwrap_or("usage.json".into())
                .into(),
        })
    }
}

#[derive(Deserialize, PartialEq)]
pub struct Ticket {
    pub account: String,
    pub mbps: u32,
}

#[derive(Deserialize)]
struct Response<T> {
    code: u16,
    data: T,
}

pub struct Center {
    client: Client,
    pub config: Config,
}

impl Center {
    pub fn new(config: Config) -> Result<Self> {
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(5))
            .build()?;
        Ok(Self { client, config })
    }

    async fn post<T: DeserializeOwned>(&self, action: &str, data: Value) -> Result<T> {
        let url = self.config.center.join(&format!("v1/pool/node/{action}"))?;
        let response: Response<T> = self
            .client
            .post(url)
            .bearer_auth(&self.config.token)
            .json(&data)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        ensure!(response.code == 0, "request rejected");
        Ok(response.data)
    }

    pub async fn enroll(&self) -> Result<()> {
        if let Some(invitation) = &self.config.invitation {
            self.post::<Value>(
                "enroll",
                json!({
                    "url": self.config.public.as_str(),
                    "credential": self.config.token,
                    "invitation": invitation,
                }),
            )
            .await?;
        }
        Ok(())
    }

    pub async fn heartbeat(
        &self,
        connections: usize,
        quota: &Quota,
        accepting: bool,
    ) -> Result<()> {
        let used = quota.usage().await;
        self.post::<Value>(
            "heartbeat",
            json!({
                "capacity": self.config.capacity, "connections": connections,
                "mbps": self.config.mbps, "quota_bytes": self.config.quota,
                "used_bytes": used, "accepting": accepting && !quota.exhausted(used),
            }),
        )
        .await?;
        Ok(())
    }

    pub async fn authorize(&self, endpoint: &str) -> Result<Ticket> {
        let ticket: Ticket = self
            .post("authorize", json!({"endpoint": endpoint}))
            .await?;
        ensure!(
            !ticket.account.is_empty() && (1..=10000).contains(&ticket.mbps),
            "bad ticket"
        );
        Ok(ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_center_uses_official_pool() -> Result<()> {
        for value in [None, Some(""), Some(" \t")] {
            assert_eq!(center_origin(value)?.as_str(), "https://app.ruxhop.com/");
        }
        Ok(())
    }

    #[test]
    fn configured_center_must_be_an_https_origin() -> Result<()> {
        let custom = "https://center.example.com:8443/";
        assert_eq!(center_origin(Some(custom))?.as_str(), custom);
        assert!(center_origin(Some("http://center.example.com/")).is_err());
        assert!(center_origin(Some("https://center.example.com/api")).is_err());
        Ok(())
    }
}
