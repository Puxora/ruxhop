//! One framed control stream per authenticated QUIC connection, followed by the declared file bytes.
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use iroh::{
    EndpointId, SecretKey, Signature,
    endpoint::{Connection, RecvStream, SendStream},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeSet, net::SocketAddr};

pub mod filename;
pub mod routes;
pub mod transport;

pub const ALPN: &[u8] = b"ruxhop/v1";
pub const MAX_HEADER: usize = 64 * 1024;
pub const MAX_FILE: u64 = 128 * 1024 * 1024 * 1024;
pub const WEB_LIMIT: u64 = MAX_FILE;
pub const MAX_CLIPBOARD_TEXT: u64 = 64 * 1024;
pub const MAX_CLIPBOARD_IMAGE: u64 = 10 * 1024 * 1024;
const DOMAIN: &[u8] = b"RuxHop/roster/1\0";
pub const PREFIX: &str = "ruxhop:1:";
pub const CONNECTION_PREFIX: &str = "ruxhop:connect:1:";
pub const CONNECTION_CODE_LENGTH: usize = 9;

pub fn connection_code(value: &str) -> Option<String> {
    let digits: String = value
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .collect();
    (matches!(digits.len(), 6 | CONNECTION_CODE_LENGTH)
        && digits.bytes().all(|b| b.is_ascii_digit()))
    .then_some(digits)
}

pub fn decode_connection_code(value: &str) -> Option<(String, String)> {
    use base64::engine::general_purpose::STANDARD;
    let payload = value.trim().strip_prefix(CONNECTION_PREFIX)?;
    if payload.len() > 1024 {
        return None;
    }
    let (url, code): (String, String) =
        serde_json::from_slice(&STANDARD.decode(payload).ok()?).ok()?;
    let code = connection_code(&code).filter(|code| code.len() == CONNECTION_CODE_LENGTH)?;
    Some((url, code))
}

/// The device center verifies these exact UTF-8 bytes on every signed API request.
pub fn center_message(path: &str, body: &str) -> String {
    format!("RuxHop/center/1\0{path}\0{body}")
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub hints: Vec<SocketAddr>,
}
pub fn local(addr: &SocketAddr) -> bool {
    addr.port() > 1023 && private_ip(addr.ip())
}
pub fn private_ip(ip: std::net::IpAddr) -> bool {
    match ip.to_canonical() {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_link_local(),
        std::net::IpAddr::V6(ip) => ip.is_unique_local(),
    }
}
pub fn valid_name(n: &str) -> bool {
    !n.trim().is_empty()
        && n.len() <= 96
        && !n
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
impl Member {
    pub fn check(&self) -> Result<()> {
        let id: EndpointId = self.id.parse()?;
        ensure!(self.id == id.to_string() && valid_name(&self.name), "name");
        ensure!(
            matches!(self.kind.as_str(), "desktop" | "phone" | "web" | "laptop"),
            "device"
        );
        ensure!(
            self.hints.len() <= 8 && self.hints.iter().all(local),
            "address"
        );
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Group {
    pub owner: String,
    pub version: u64,
    pub members: Vec<Member>,
    pub signature: String,
}
impl Group {
    fn body(&self) -> Result<Vec<u8>> {
        let mut data = DOMAIN.to_vec();
        serde_json::to_writer(&mut data, &(&self.owner, self.version, &self.members))?;
        Ok(data)
    }
    pub fn sign(&mut self, key: &SecretKey) -> Result<()> {
        ensure!(key.public().to_string() == self.owner, "owner");
        self.version = self.version.checked_add(1).context("version")?;
        self.signature = hex::encode(key.sign(&self.body()?).to_bytes());
        self.check(&self.owner)
    }
    pub fn check(&self, owner: &str) -> Result<()> {
        ensure!(
            owner == self.owner && self.version > 0 && self.members.len() <= 48,
            "owner"
        );
        let mut seen = BTreeSet::new();
        for member in &self.members {
            member.check()?;
            ensure!(member.kind != "web" && seen.insert(&member.id), "duplicate");
        }
        ensure!(self.member(owner).is_some(), "owner");
        let mut b = [0u8; 64];
        hex::decode_to_slice(&self.signature, &mut b)?;
        owner
            .parse::<EndpointId>()?
            .verify(&self.body()?, &Signature::from_bytes(&b))?;
        Ok(())
    }
    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.id == id)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub owner: String,
    pub nonce: String,
    pub hints: Vec<SocketAddr>,
}
impl Ticket {
    pub fn encode(&self) -> Result<String> {
        Ok(format!("{PREFIX}{}", B64.encode(serde_json::to_vec(self)?)))
    }
    pub fn decode(input: &str) -> Result<Self> {
        ensure!(input.len() <= 2048, "invite");
        let value = input.trim().strip_prefix(PREFIX).context("invite")?;
        let t: Self = serde_json::from_slice(&B64.decode(value)?)?;
        let _: EndpointId = t.owner.parse()?;
        ensure!(
            t.nonce.len() == 48
                && t.nonce.bytes().all(|c| c.is_ascii_hexdigit())
                && t.hints.len() <= 8
                && t.hints.iter().all(local),
            "invite"
        );
        Ok(t)
    }
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchFile {
    pub name: String,
    pub size: u64,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchInfo {
    pub id: String,
    pub index: u32,
    pub count: u32,
    pub total_bytes: u64,
    pub offset_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}
impl BatchInfo {
    pub fn check(&self) -> Result<()> {
        ensure!(!self.id.is_empty() && self.id.len() <= 64, "invalid");
        ensure!(
            self.count >= 1 && self.count <= 500 && self.index >= 1 && self.index <= self.count,
            "limit"
        );
        ensure!(self.offset_bytes <= self.total_bytes, "file");
        ensure!(
            self.kind
                .as_deref()
                .is_none_or(|k| matches!(k, "image" | "file")),
            "invalid"
        );
        Ok(())
    }
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<BatchInfo>,
}
impl FileInfo {
    pub fn check(&self) -> Result<()> {
        ensure!(filename::portable_name(&self.name) == self.name, "filename");
        ensure!(
            self.size <= MAX_FILE
                && self.hash.len() == 64
                && self.hash.bytes().all(|c| c.is_ascii_hexdigit()),
            "file"
        );
        if let Some(batch) = &self.batch {
            batch.check()?;
        }
        Ok(())
    }
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClipboardInfo {
    pub id: String,
    pub kind: String,
    pub size: u64,
    pub hash: String,
    pub time: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}
impl ClipboardInfo {
    pub fn check(&self) -> Result<()> {
        ensure!(!self.id.is_empty() && self.id.len() <= 64, "invalid");
        let max = match self.kind.as_str() {
            "text/plain" => MAX_CLIPBOARD_TEXT,
            "image/png" => MAX_CLIPBOARD_IMAGE,
            _ => anyhow::bail!("invalid"),
        };
        ensure!(
            self.size > 0
                && self.size <= max
                && self.hash.len() == 64
                && self.hash.bytes().all(|c| c.is_ascii_hexdigit()),
            "limit"
        );
        Ok(())
    }
}
/// Only send a finite reason, never a path, peer list or raw OS error.
/// Older peers ignore additional fields on the internally tagged "denied" reply.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    NotAllowed,
    ReceiveOff,
    ManualOnly,
    Declined,
    NoResponse,
    TooLarge,
    NoSpace,
    #[default]
    #[serde(other)]
    Unknown,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotAllowed => "notAllowed",
            Self::ReceiveOff => "receiveOff",
            Self::ManualOnly => "manualOnly",
            Self::Declined => "declined",
            Self::NoResponse => "noResponse",
            Self::TooLarge => "tooLarge",
            Self::NoSpace => "noSpace",
            Self::Unknown => "denied",
        }
    }
    fn unknown(&self) -> bool {
        *self == Self::Unknown
    }
}

// Keep the stable status for callers that only distinguish refusal from failure.
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("denied")
    }
}
impl std::error::Error for Refusal {}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Join {
        nonce: String,
        member: Member,
    },
    Sync {
        group: Option<Group>,
    },
    Offer {
        file: FileInfo,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preferred_name: Option<String>,
        #[serde(default)]
        progress: bool,
        #[serde(default)]
        listing: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direct_offer: Option<String>,
    },
    Clipboard {
        item: ClipboardInfo,
    },
    ClipboardOffer {
        item: ClipboardInfo,
    },
    ClipboardFetch {
        id: String,
    },
    ClipboardPull {
        #[serde(default)]
        since: u64,
        #[serde(default)]
        known_hashes: Vec<String>,
    },
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    Group {
        group: Group,
    },
    Guest {
        owner: Member,
    },
    Pong,
    Denied {
        #[serde(default, skip_serializing_if = "Refusal::unknown")]
        reason: Refusal,
    },
    Ready {
        offset: u64,
        #[serde(default)]
        progress: bool,
        #[serde(default)]
        listing: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direct_answer: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direct_receive_window: Option<u32>,
    },
    Progress {
        done: u64,
    },
    ClipboardData {
        size: u64,
    },
    ClipboardBatch {
        items: Vec<ClipboardInfo>,
    },
    Saved,
}
impl Reply {
    pub const DENIED: Self = Self::Denied {
        reason: Refusal::Unknown,
    };
}
pub fn match_code(c: &Connection) -> Result<String> {
    let mut b = [0; 8];
    c.export_keying_material(&mut b, b"EXPORTER-RuxHop-pair-v1", ALPN)
        .map_err(|_| anyhow::anyhow!("channel"))?;
    Ok(format!("{:06}", u64::from_be_bytes(b) % 1_000_000))
}
pub async fn write<T: Serialize>(s: &mut SendStream, value: &T) -> Result<()> {
    let b = serde_json::to_vec(value)?;
    ensure!(b.len() <= MAX_HEADER, "header");
    s.write_all(&(b.len() as u32).to_be_bytes()).await?;
    s.write_all(&b).await?;
    Ok(())
}
pub async fn read<T: DeserializeOwned>(r: &mut RecvStream) -> Result<T> {
    let mut len = [0; 4];
    r.read_exact(&mut len).await?;
    let n = u32::from_be_bytes(len) as usize;
    ensure!(n > 0 && n <= MAX_HEADER, "header");
    let mut b = vec![0; n];
    r.read_exact(&mut b).await?;
    Ok(serde_json::from_slice(&b)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denied_is_compatible_in_both_directions() {
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        enum Legacy {
            Denied,
        }
        let simple = serde_json::json!({"type":"denied"});
        assert_eq!(serde_json::to_value(Reply::DENIED).unwrap(), simple);
        for data in [
            simple,
            serde_json::json!({"type":"denied","reason":"future"}),
        ] {
            assert!(matches!(
                serde_json::from_value::<Reply>(data).unwrap(),
                Reply::Denied {
                    reason: Refusal::Unknown
                }
            ));
        }
        for reason in [
            Refusal::NotAllowed,
            Refusal::ReceiveOff,
            Refusal::ManualOnly,
            Refusal::Declined,
            Refusal::NoResponse,
            Refusal::TooLarge,
            Refusal::NoSpace,
        ] {
            let msg = serde_json::to_value(Reply::Denied { reason }).unwrap();
            assert_eq!(msg["reason"], reason.code());
            assert!(serde_json::from_value::<Legacy>(msg.clone()).is_ok());
            assert!(matches!(serde_json::from_value::<Reply>(msg).unwrap(),
                Reply::Denied { reason: decoded } if decoded == reason));
        }
    }

    #[test]
    fn rejects_unsafe_names() {
        for n in [
            "../x",
            "CON.log",
            "a:b",
            "foo\\bar",
            "..hidden",
            "file.",
            "COM1",
            "nul .jpg",
            "c\u{202e}p",
        ] {
            assert!(
                FileInfo {
                    name: n.into(),
                    size: 8,
                    hash: "a".repeat(64),
                    batch: None,
                }
                .check()
                .is_err()
            );
        }
    }

    #[test]
    fn validates_optional_batch_metadata() {
        let legacy = serde_json::json!({
            "name": "photo.jpg",
            "size": 1024,
            "hash": "a".repeat(64)
        });
        let parsed: FileInfo = serde_json::from_value(legacy).unwrap();
        assert!(parsed.batch.is_none());
        assert!(parsed.check().is_ok());

        let batched = FileInfo {
            name: "photo.jpg".into(),
            size: 1024,
            hash: "a".repeat(64),
            batch: Some(BatchInfo {
                id: "b1".into(),
                index: 2,
                count: 3,
                total_bytes: 3072,
                offset_bytes: 1024,
                kind: Some("image".into()),
            }),
        };
        assert!(batched.check().is_ok());

        let invalid = FileInfo {
            batch: Some(BatchInfo {
                id: "b1".into(),
                index: 4,
                count: 3,
                total_bytes: 3072,
                offset_bytes: 1024,
                kind: None,
            }),
            ..batched
        };
        assert!(invalid.check().is_err());
    }
}
