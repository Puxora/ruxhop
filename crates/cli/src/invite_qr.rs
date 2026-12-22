use base64::{Engine, engine::general_purpose::STANDARD};
use qrcode::{EcLevel, QrCode, render::unicode::Dense1x2};
use ruxhop_wire::CONNECTION_PREFIX;
use serde_json::Value;

pub fn payload(invite: &Value, account_url: Option<&str>, code: &str) -> Option<String> {
    if let Some(url) = invite["url"].as_str().or(account_url) {
        let data = serde_json::to_vec(&(url, code)).ok()?;
        return Some(format!("{CONNECTION_PREFIX}{}", STANDARD.encode(data)));
    }
    invite["ticket"]
        .as_str()
        .filter(|ticket| !ticket.is_empty())
        .map(str::to_owned)
}

pub fn render(payload: &str, columns: usize) -> Option<String> {
    let qr = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M).ok()?;
    let drawing = qr.render::<Dense1x2>().build();
    drawing
        .lines()
        .all(|row| row.chars().count() <= columns)
        .then_some(drawing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruxhop_wire::decode_connection_code;
    use serde_json::json;

    #[test]
    fn self_hosted_invites_keep_the_center_origin_and_leading_zero() {
        let origin = "https://center.example:8443";
        let code = "012345678";
        let peer = (json!({"url": origin}), Some("https://different.example"));
        let account = (json!({"code": code}), Some(origin));
        for (invite, account_url) in [peer, account] {
            let value = payload(&invite, account_url, code).unwrap();
            assert_eq!(
                decode_connection_code(&value),
                Some((origin.into(), code.into()))
            );
        }
    }

    #[test]
    fn lan_invites_keep_the_complete_ticket() {
        let value = payload(&json!({"ticket":"ruxhop:1:example"}), None, "012345678");
        assert_eq!(value.as_deref(), Some("ruxhop:1:example"));
        assert!(payload(&json!({}), None, "012345678").is_none());
    }

    #[test]
    fn narrow_terminals_keep_the_text_fallback() {
        let value = "ruxhop:1:example";
        assert!(render(value, 12).is_none());
        let drawing = render(value, 80).unwrap();
        assert!(drawing.lines().count() > 1);
        assert!(drawing.contains('█'));
    }
}
