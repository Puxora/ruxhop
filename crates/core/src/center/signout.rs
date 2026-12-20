use crate::{Engine, directory::Directory, now, state};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{sync::Notify, time};

pub(super) const REMOVAL_REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
pub(super) const REMOVAL_CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const CHECK_DELAY: Duration = Duration::from_secs(2);
const REMOVAL_WINDOW: Duration = Duration::from_secs(9);

enum Confirmation {
    Removed(Value),
    Active,
    Unknown,
}

impl Confirmation {
    async fn or_check(self, other: impl Future<Output = Self>) -> Self {
        if matches!(self, Self::Removed(_)) {
            return self;
        }
        match (self, other.await) {
            (_, removed @ Self::Removed(_)) => removed,
            (Self::Active, _) | (_, Self::Active) => Self::Active,
            _ => Self::Unknown,
        }
    }
}

fn ambiguous(result: &Result<Value>) -> bool {
    result.as_ref().map_or(true, |reply| {
        reply["code"].as_u64().is_none_or(|code| code >= 500)
    })
}

impl Engine {
    async fn submit_removal(&self, url: &str, directory: &Directory) -> Result<Value> {
        self.center_request(
            "signout",
            url,
            "/v1/device/remove",
            json!({
                "nonce":state::token(),"time":now(),"registration":directory.registration,
                "target":self.id()
            }),
        )
        .await
    }

    async fn confirm_removal(&self, url: &str, directory: &Directory) -> Confirmation {
        let check = |op, path, watch: bool| async move {
            let mut payload = json!({
                "nonce":state::token(),"time":now(),"registration":directory.registration
            });
            if watch {
                payload["cursor"] = json!(state::token());
            }
            match self.center_request(op, url, path, payload).await {
                Ok(reply) if reply["code"] == 403 => Confirmation::Removed(reply),
                Ok(reply)
                    if reply["code"] == 0 && watch && reply["data"]["changed"].is_boolean() =>
                {
                    Confirmation::Active
                }
                Ok(reply)
                    if reply["code"] == 0
                        && reply["data"]["registration"] == directory.registration =>
                {
                    Confirmation::Active
                }
                _ => Confirmation::Unknown,
            }
        };
        let list = check("verify", "/v1/device/list", false);
        if directory.presence.is_none() {
            return list.await;
        }
        // A fresh watch cursor checks the same enrollment without building a roster.
        let watch = check("verifyWatch", "/v1/device/watch", true);
        tokio::pin!(list, watch);
        tokio::select! {
            status = &mut list => status.or_check(watch).await,
            status = &mut watch => status.or_check(list).await,
        }
    }

    pub(super) async fn remove_registration(
        &self,
        url: &str,
        directory: &Directory,
    ) -> Result<Value> {
        time::timeout(REMOVAL_WINDOW, async {
            let check_now = Notify::new();
            let request = self.submit_removal(url, directory);
            let verification = async {
                tokio::select! {
                    _ = time::sleep(CHECK_DELAY) => {},
                    _ = check_now.notified() => {},
                }
                self.confirm_removal(url, directory).await
            };
            tokio::pin!(request, verification);
            let (result, confirmation) = tokio::select! {
                result = &mut request => {
                    if !ambiguous(&result) {
                        return result;
                    }
                    check_now.notify_one();
                    (result, verification.await)
                }
                confirmation = &mut verification => {
                    if let Confirmation::Removed(reply) = confirmation {
                        return Ok(reply);
                    }
                    (request.await, confirmation)
                }
            };
            match confirmation {
                Confirmation::Removed(reply) => Ok(reply),
                Confirmation::Active if ambiguous(&result) => {
                    // Both attempts carry the old registration. A fresh nonce lets
                    // the center retry a self-removal without affecting a later login.
                    self.submit_removal(url, directory).await
                }
                _ => result,
            }
        })
        .await
        .context("centerTimeout")?
    }
}
