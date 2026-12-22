use super::connect_failed;
use crate::{Engine, now, state};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    time::{Duration, Instant},
};

const REDEEM: &str = "/v1/auth/redeem";
const STATUS: &str = "/v1/auth/registration/get";
const RECOVERY_WINDOW: Duration = Duration::from_secs(120);

#[derive(Debug)]
pub(crate) enum RegistrationConflict {
    DeviceBound,
    DeviceLimit,
}

impl RegistrationConflict {
    pub(super) fn from_response(reply: &Value) -> Option<Self> {
        if reply["code"] != 409 {
            return None;
        }
        match (reply["data"]["reason"].as_str(), reply["message"].as_str()) {
            (Some("deviceBound"), _) | (None, Some("设备已绑定其他账号")) => {
                Some(Self::DeviceBound)
            }
            (Some("deviceLimit"), _) | (None, Some("设备数已达上限")) => {
                Some(Self::DeviceLimit)
            }
            _ => None,
        }
    }

    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::DeviceBound => "deviceBound",
            Self::DeviceLimit => "deviceLimit",
        }
    }
}

impl fmt::Display for RegistrationConflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("conflict")
    }
}

impl std::error::Error for RegistrationConflict {}

#[cfg(test)]
#[test]
fn registration_conflicts_support_existing_and_updated_centers() {
    for reply in [
        json!({"code":409, "message":"设备已绑定其他账号"}),
        json!({"code":409, "data":{"reason":"deviceBound"}}),
    ] {
        let error = RegistrationConflict::from_response(&reply).unwrap().into();
        assert_eq!(Engine::registration_error(&error), Some("deviceBound"));
        assert_eq!(Engine::public_error(&error), "conflict");
    }
    assert_eq!(
        RegistrationConflict::from_response(&json!({"code":409, "data":{"reason":"deviceLimit"}}))
            .unwrap()
            .code(),
        "deviceLimit"
    );
    assert!(RegistrationConflict::from_response(&json!({"code":409})).is_none());
}

pub(super) struct PendingRegistration {
    url: String,
    grant: [u8; 32],
    since: Instant,
}

enum RegistrationStatus {
    Registered(Value),
    Unused,
    Expired,
    Unsupported,
    Unavailable,
}

impl Engine {
    async fn registration_status(&self, url: &str, token: &str) -> RegistrationStatus {
        let Ok(reply) = self
            .center_request(
                "registrationStatus",
                url,
                STATUS,
                json!({"nonce":state::token(),"time":now(),"token":token}),
            )
            .await
        else {
            return RegistrationStatus::Unavailable;
        };
        match reply["code"].as_u64() {
            Some(0) if reply["data"]["pending"] == true => RegistrationStatus::Unused,
            Some(0) if reply["data"]["registration"].is_string() => {
                RegistrationStatus::Registered(reply)
            }
            Some(401 | 403) => RegistrationStatus::Expired,
            Some(404 | 405) => RegistrationStatus::Unsupported,
            _ => RegistrationStatus::Unavailable,
        }
    }

    // Called under the directory management lock, for browser grants and device codes.
    pub(super) async fn redeem_registration(&self, url: &str, payload: Value) -> Result<Value> {
        let token = payload["token"].as_str().context("credentials")?;
        let grant = Sha256::digest(token.as_bytes()).into();
        let pending = || {
            self.http
                .pending_registration
                .lock()
                .unwrap_or_else(|e| e.into_inner())
        };
        let recovering = pending().as_ref().is_some_and(|previous| {
            previous.url == url
                && previous.grant == grant
                && previous.since.elapsed() < RECOVERY_WINDOW
        });
        if recovering {
            match self.registration_status(url, token).await {
                RegistrationStatus::Registered(reply) => {
                    *pending() = None;
                    return Ok(reply);
                }
                RegistrationStatus::Expired => {
                    *pending() = None;
                    bail!("credentials");
                }
                RegistrationStatus::Unsupported => bail!("centerTimeout"),
                RegistrationStatus::Unavailable => bail!("registrationPending"),
                RegistrationStatus::Unused => {}
            }
        }

        let result = self
            .center_request("redeem", url, REDEEM, payload.clone())
            .await;
        let uncertain = match &result {
            Ok(reply) => reply["code"].as_u64().is_some_and(|code| code >= 500),
            Err(error) => !connect_failed(error),
        };
        let used_or_expired = result.as_ref().is_ok_and(|reply| reply["code"] == 401);
        if uncertain || used_or_expired {
            match self.registration_status(url, token).await {
                RegistrationStatus::Registered(reply) => {
                    *pending() = None;
                    return Ok(reply);
                }
                RegistrationStatus::Expired if uncertain => bail!("credentials"),
                RegistrationStatus::Unused | RegistrationStatus::Unavailable
                    if uncertain || recovering =>
                {
                    *pending() = Some(PendingRegistration {
                        url: url.to_owned(),
                        grant,
                        since: Instant::now(),
                    });
                    bail!("registrationPending");
                }
                _ => {}
            }
        }
        if result.as_ref().is_ok_and(|reply| reply["code"] == 0) {
            *pending() = None;
        }
        result
    }
}
