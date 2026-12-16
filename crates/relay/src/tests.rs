use super::*;
use axum::{Json, routing::post};
use futures_util::{SinkExt, StreamExt};
use iroh_base::{RelayUrl, SecretKey};
use iroh_dns::dns::DnsResolver;
use iroh_relay::{
    client::{Client, ClientBuilder},
    protos::relay::{ClientToRelayMsg, RelayToClientMsg},
    tls::{CaTlsConfig, default_provider},
};
use serde_json::{Value, json};

async fn client(url: RelayUrl, secret: SecretKey) -> Result<Client> {
    let tls = CaTlsConfig::default().client_config(default_provider())?;
    Ok(ClientBuilder::new(url, secret, DnsResolver::new())
        .tls_client_config(tls)
        .min_protocol_version(ProtocolVersion::V3)
        .connect()
        .await?)
}

#[tokio::test]
async fn authenticated_accounts_are_isolated() -> Result<()> {
    let _ = (*default_provider()).clone().install_default();
    let [a, b, c, d] = [1, 2, 3, 4].map(|i| SecretKey::from_bytes(&[i; 32]));
    let keys = [&a, &b, &c].map(|k| k.public().to_string());
    let center = TcpListener::bind("127.0.0.1:0").await?;
    let center_url = format!("http://{}/", center.local_addr()?);
    let api = Router::new().route("/v1/pool/node/authorize", post(move |Json(value): Json<Value>| async move {
        let id = value["endpoint"].as_str().unwrap();
        let Some(index) = keys.iter().position(|k| k == id) else {
            return StatusCode::FORBIDDEN.into_response();
        };
        Json(json!({"code":0,"data":{"account": if index < 2 {"first"} else {"second"}, "mbps":4}})).into_response()
    }));
    let control = tokio::spawn(async move { axum::serve(center, api).await.unwrap() });
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let public = format!("http://{addr}/");
    let path = std::env::temp_dir().join(format!("ruxhop-relay-test-{}.json", std::process::id()));
    let live = std::env::var("RUXHOP_TEST_CONFIG")
        .ok()
        .map(|raw| serde_json::from_str::<Value>(&raw))
        .transpose()?;
    let node = if let Some(test) = &live {
        let config = Config {
            address: addr,
            center: test["center"].as_str().unwrap().parse()?,
            public: test["relay"].as_str().unwrap().parse()?,
            token: test["token"].as_str().unwrap().to_string(),
            invitation: Some(test["invitation"].as_str().unwrap().to_string()),
            capacity: 4,
            mbps: 20,
            quota: 1000000,
            ledger: test["ledger"].as_str().unwrap().into(),
        };
        assert_eq!(config.center.host_str(), Some("127.0.0.1"));
        let mut node = Node::new(config).await?;
        // The test substitutes a loopback listener for the owner's TLS proxy.
        node.urls = RelayUrls::new([public.parse()?])?;
        node.center.enroll().await?;
        node.report(true).await?;
        Arc::new(node)
    } else {
        Arc::new(
            Node::new(Config {
                address: addr,
                center: center_url.parse()?,
                public: public.parse()?,
                token: "test".into(),
                invitation: None,
                capacity: 4,
                mbps: 20,
                quota: 0,
                ledger: path.clone(),
            })
            .await?,
        )
    };
    let app = router(node.clone());
    let relay = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let url: RelayUrl = public.parse()?;
    let id = b.public();
    let mut sender = client(url.clone(), a).await?;
    let mut receiver = client(url.clone(), b).await?;
    let mut outsider = client(url.clone(), c).await?;
    assert!(client(url, d).await.is_err());
    let message = |body: &'static str| ClientToRelayMsg::Datagrams {
        dst_endpoint_id: id,
        datagrams: body.into(),
    };
    outsider.send(message("cross-account")).await?;
    assert!(
        timeout(Duration::from_millis(250), receiver.next())
            .await
            .is_err()
    );
    sender.send(message("private")).await?;
    let received = timeout(Duration::from_secs(3), receiver.next())
        .await?
        .unwrap()?;
    assert!(
        matches!(received, RelayToClientMsg::Datagrams { datagrams, .. }
        if datagrams.contents.as_ref() == b"private")
    );
    assert!(node.quota.usage().await > 0);
    if let Some(test) = live {
        node.report(true).await?;
        reqwest::Client::new()
            .post(node.center.config.center.join("v1/pool/node/update")?)
            .bearer_auth(test["admin"].as_str().unwrap())
            .json(&json!({"id":test["id"], "action":"revoke"}))
            .send()
            .await?
            .error_for_status()?;
        assert!(node.report(true).await.is_err());
        timeout(Duration::from_secs(4), async {
            // The sender may disconnect first and produce an EndpointGone frame.
            while let Some(Ok(frame)) = receiver.next().await {
                assert!(!matches!(frame, RelayToClientMsg::Datagrams { .. }));
            }
        })
        .await?;
        timeout(Duration::from_secs(2), async {
            while node.slots.available_permits() < node.center.config.capacity {
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await?;
    } else {
        tokio::fs::remove_file(path).await?;
    }
    relay.abort();
    control.abort();
    Ok(())
}
