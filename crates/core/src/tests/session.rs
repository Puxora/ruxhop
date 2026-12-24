use super::*;
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
};

async fn registered() -> (TempDir, Arc<Engine>, TcpListener) {
    let root = TempDir::new().unwrap();
    let engine = app(root.path(), new_secret()).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    // Start the background loops in local mode before installing the fixture.
    tokio::task::yield_now().await;
    engine
        .update_directory(
            serde_json::from_value(json!({
                "url":format!("http://{}",listener.local_addr().unwrap()),
                "account":"fixture-user", "registration":"fixture-registration",
                "expires":now()+600,
                "members":[{"id":engine.id(),"kind":"desktop","name":"Test","last":now(),"until":0}]
            }))
            .unwrap(),
        )
        .unwrap();
    (root, engine, listener)
}

async fn receive_signed(listener: &TcpListener) -> (TcpStream, String, Value) {
    let (mut stream, _) = timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let (line, packet) = read_center_request(&mut stream).await;
    let path = line
        .strip_prefix("POST /v1/")
        .unwrap()
        .strip_suffix(" HTTP/1.1\r\n")
        .unwrap();
    let body: Value = serde_json::from_str(packet["body"].as_str().unwrap()).unwrap();
    (stream, path.to_owned(), body)
}

async fn receive(listener: &TcpListener, path: &str) -> (TcpStream, Value) {
    let (stream, actual, body) = receive_signed(listener).await;
    assert_eq!(actual, path);
    assert_eq!(body["registration"], "fixture-registration");
    (stream, body)
}

async fn reject(stream: &mut TcpStream, status: u16) {
    let body = json!({"code":status}).to_string();
    stream
        .write_all(
            format!(
                "HTTP/1.1 {status} Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .await
        .unwrap();
}

async fn remove_self(engine: &Engine) -> Result<Value> {
    engine
        .directory_action(json!({"op":"remove", "target":engine.id()}))
        .await
}

#[tokio::test]
async fn lost_removal_response_checks_registration_without_repeating_remove() {
    let (_root, engine, listener) = registered().await;
    engine.enable_center_diagnostics();
    let service = async {
        let (mut s, remove) = receive(&listener, "device/remove").await;
        assert_eq!(remove["target"], engine.id());
        reject(&mut s, 504).await;
        let (mut s, verify) = receive(&listener, "device/list").await;
        assert_ne!(remove["nonce"], verify["nonce"]);
        assert_eq!(engine.view()["center"]["blocked"], false);
        reject(&mut s, 403).await;
    };
    let (result, ()) = tokio::join!(remove_self(&engine), service);
    result.unwrap();
    assert!(engine.view()["center"].is_null());
    assert!(Disk::load(&engine.dir).unwrap().center.is_none());
    let log = timeout(Duration::from_secs(2), async {
        loop {
            let log = fs::read_to_string(engine.dir.join("center-timing.log")).unwrap_or_default();
            if log.contains("op=verify") && log.contains("op=signout") {
                break log;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(log.contains("result=504") && log.contains("result=403"));
    assert!(!log.contains("fixture") && !log.contains("127.0.0.1") && !log.contains(&engine.id()));
    engine.close().await;
}

#[tokio::test]
async fn silent_center_still_allows_a_fresh_read_to_confirm_signout() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (_stalled, _) = receive(&listener, "device/remove").await;
        // Verification can finish while the removal response is still open.
        let (mut check, _) = receive(&listener, "device/list").await;
        reject(&mut check, 403).await;
    };
    let (result, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(remove_self(&engine), service)
    })
    .await
    .expect("verification should finish before the removal request times out");
    result.unwrap();
    assert!(engine.view()["center"].is_null());
    engine.close().await;
}

#[tokio::test]
async fn signout_can_confirm_removal_while_the_roster_check_is_stalled() {
    let (_root, engine, listener) = registered().await;
    tokio::task::yield_now().await;
    let cursor = state::token();
    engine.lock().disk.center.as_mut().unwrap().presence = Some(cursor.clone());
    let service = async {
        let (mut removal, request) = receive(&listener, "device/remove").await;
        reject(&mut removal, 504).await;
        let first = receive_signed(&listener).await;
        let second = receive_signed(&listener).await;
        let ((mut watch, watch_path, check), (_stalled, roster_path, _)) =
            if first.1 == "device/watch" {
                (first, second)
            } else {
                (second, first)
            };
        assert_eq!(roster_path, "device/list");
        assert_eq!(watch_path, "device/watch");
        assert_eq!(check["registration"], request["registration"]);
        assert_ne!(check["nonce"], request["nonce"]);
        assert_ne!(check["cursor"], cursor);
        reject(&mut watch, 403).await;
    };
    let (result, ()) = timeout(Duration::from_secs(2), async {
        tokio::join!(remove_self(&engine), service)
    })
    .await
    .expect("the stalled roster must not hold up sign-out");
    result.unwrap();
    assert!(Disk::load(&engine.dir).unwrap().center.is_none());
    engine.close().await;
}

#[tokio::test]
async fn unconfirmed_signout_keeps_the_session_and_can_retry() {
    let (_root, engine, listener) = registered().await;
    for status in [504, 401] {
        let service = async {
            let (mut s, _) = receive(&listener, "device/remove").await;
            reject(&mut s, 504).await;
            let (mut s, _) = receive(&listener, "device/list").await;
            reject(&mut s, status).await;
        };
        let (result, ()) = tokio::join!(remove_self(&engine), service);
        assert_eq!(Engine::public_error(&result.unwrap_err()), "centerTimeout");
        assert_eq!(engine.view()["center"]["blocked"], false);
        assert!(Disk::load(&engine.dir).unwrap().center.is_some());
    }
    let service = async {
        let (mut s, _) = receive(&listener, "device/remove").await;
        reject(&mut s, 403).await;
    };
    let (result, ()) = tokio::join!(remove_self(&engine), service);
    result.unwrap();
    assert!(engine.view()["center"].is_null());
    engine.close().await;
}

#[tokio::test]
async fn a_successful_slow_removal_can_finish_after_verification_starts() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (mut remove, _) = receive(&listener, "device/remove").await;
        let (mut check, _) = receive(&listener, "device/list").await;
        reply_with_roster(&mut check, json!({"registration":"fixture-registration"})).await;
        sleep(Duration::from_millis(4200)).await;
        reply_with_roster(&mut remove, json!({})).await;
    };
    let (result, ()) = timeout(Duration::from_secs(8), async {
        tokio::join!(remove_self(&engine), service)
    })
    .await
    .expect("the original removal should still be running at six seconds");
    result.unwrap();
    assert!(Disk::load(&engine.dir).unwrap().center.is_none());
    engine.close().await;
}

#[tokio::test]
async fn still_active_registration_can_retry_a_failed_self_removal_once() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (mut first, first_request) = receive(&listener, "device/remove").await;
        reject(&mut first, 504).await;
        let (mut check, _) = receive(&listener, "device/list").await;
        reply_with_roster(&mut check, json!({"registration":"fixture-registration"})).await;
        let (mut retry, retry_request) = receive(&listener, "device/remove").await;
        assert_eq!(retry_request["target"], first_request["target"]);
        assert_eq!(retry_request["registration"], first_request["registration"]);
        assert_ne!(retry_request["nonce"], first_request["nonce"]);
        assert!(Disk::load(&engine.dir).unwrap().center.is_some());
        reply_with_roster(&mut retry, json!({})).await;
    };
    let (result, ()) = tokio::join!(remove_self(&engine), service);
    result.unwrap();
    assert!(Disk::load(&engine.dir).unwrap().center.is_none());
    engine.close().await;
}

#[tokio::test]
async fn signout_keeps_the_session_when_the_center_never_answers() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (_remove, _) = receive(&listener, "device/remove").await;
        let (_verify, _) = receive(&listener, "device/list").await;
        std::future::pending::<()>().await;
    };
    let result = timeout(Duration::from_secs(10), async {
        tokio::select! {
            result = remove_self(&engine) => result,
            _ = service => unreachable!(),
        }
    })
    .await
    .expect("the shared sign-out deadline should bound both requests");
    assert_eq!(Engine::public_error(&result.unwrap_err()), "centerTimeout");
    assert!(Disk::load(&engine.dir).unwrap().center.is_some());
    engine.close().await;
}

#[tokio::test]
async fn remote_revocation_still_blocks_until_local_leave() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (mut s, _) = receive(&listener, "device/list").await;
        reject(&mut s, 403).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(json!({"op":"list"})), service);
    assert_eq!(Engine::public_error(&result.unwrap_err()), "removed");
    assert_eq!(engine.view()["center"]["blocked"], true);
    engine
        .directory_action(json!({"op":"leave"}))
        .await
        .unwrap();
    assert!(engine.view()["center"].is_null());
    engine.close().await;
}

#[tokio::test]
async fn authorization_can_outlast_the_default_center_timeout() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (mut stream, _) = receive(&listener, "grant/create").await;
        tokio::time::sleep(Duration::from_secs(12)).await;
        reply_with_roster(&mut stream, json!({"expires":now()+120})).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(json!({"op":"grant"})), service);
    assert!(result.unwrap()["expires"].as_u64().unwrap() > now());
    engine.close().await;
}

#[tokio::test]
async fn manual_roster_refresh_supersedes_a_stalled_heartbeat_while_issuing_a_code() {
    let (_root, engine, listener) = registered().await;
    engine.directory_wake.notify_one();
    let (_stalled, _) = receive(&listener, "device/list").await;
    let (ready, started) = tokio::sync::oneshot::channel();
    let service = async {
        let (mut code, _) = receive(&listener, "connection/create").await;
        ready.send(()).unwrap();
        let mut roster = engine.lock().disk.center.clone().unwrap();
        roster.expires = now() + 750;
        let (mut list, _) = receive(&listener, "device/list").await;
        reply_with_roster(&mut list, json!(roster)).await;
        reply_with_roster(&mut code, json!({"code":"012345678","expires":now()+90})).await;
    };
    let user = async {
        let refresh = async {
            started.await.unwrap();
            engine.directory_action(json!({"op":"list"})).await.unwrap();
        };
        let (code, ()) = tokio::join!(
            engine.connection_action(json!({"op":"connection"})),
            refresh
        );
        assert_eq!(code.unwrap()["code"], "012345678");
        assert!(engine.view()["center"]["expires"].as_u64().unwrap() > now() + 700);
    };
    timeout(Duration::from_secs(3), async {
        tokio::join!(user, service);
    })
    .await
    .unwrap();
    engine.close().await;
}

#[tokio::test]
async fn unanswered_heartbeat_still_times_out() {
    let root = TempDir::new().unwrap();
    let engine = app(root.path(), new_secret()).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let service = async {
        let (_stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "device/list");
        tokio::time::sleep(Duration::from_secs(11)).await;
    };
    let (result, ()) = tokio::join!(
        engine.center_request("heartbeat", &url, "/v1/device/list", json!({})),
        service
    );
    assert_eq!(Engine::public_error(&result.unwrap_err()), "centerTimeout");
    engine.close().await;
}

#[tokio::test]
async fn slow_connection_poll_expires_at_the_authorization_deadline() {
    let root = TempDir::new().unwrap();
    let engine = app(root.path(), new_secret()).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let service = async {
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "connection/request");
        reply_with_roster(
            &mut stream,
            json!({"request":"fixture-request","verify":"123456","expires":now()+1}),
        )
        .await;
        let (_stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "connection/get");
        timeout(Duration::from_secs(6), async {
            while !engine.view()["joining"].is_null() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("a stalled poll must respect the authorization deadline");
        assert_eq!(engine.view()["error"], "expired");
    };
    let args = json!({
        "op":"connect", "url":format!("http://{}", listener.local_addr().unwrap()),
        "code":"123456789", "name":"Test", "centerOnly":true,
    });
    let (result, ()) = tokio::join!(engine.connection_action(args), service);
    result.unwrap();
    engine.close().await;
}

#[tokio::test]
async fn pending_grant_does_not_hold_up_roster_or_logout_and_cannot_cross_sessions() {
    let (_root, engine, listener) = registered().await;
    let service = async {
        let (mut slow, _) = receive(&listener, "grant/create").await;
        engine.directory_wake.notify_one();
        let (mut list, _) = receive(&listener, "device/list").await;
        let directory = engine.lock().disk.center.clone().unwrap();
        reply_with_roster(&mut list, json!(directory)).await;
        let finish = async {
            let (mut s, _) = receive(&listener, "device/remove").await;
            reply_with_roster(&mut s, json!({})).await;
        };
        let (result, ()) = tokio::join!(remove_self(&engine), finish);
        result.unwrap();
        reply_with_roster(&mut slow, json!({"expires":now()+120})).await;
    };
    let (result, ()) = timeout(Duration::from_secs(2), async {
        tokio::join!(engine.directory_action(json!({"op":"grant"})), service)
    })
    .await
    .expect("a pending grant must not serialize the roster or removal");
    assert_eq!(Engine::public_error(&result.unwrap_err()), "removed");
    assert!(engine.view()["center"].is_null());
    engine.close().await;
}

fn registration_request(listener: &TcpListener) -> Value {
    json!({
        "op":"redeem", "url":format!("http://{}", listener.local_addr().unwrap()),
        "token":"a".repeat(64), "name":"Test", "remember":true
    })
}

fn new_registration(engine: &Engine) -> Value {
    json!({
        "account":"new-account", "registration":"new-registration", "login_provider":"github",
        "expires":now()+600,
        "members":[{"id":engine.id(),"kind":"desktop","name":"Test","last":now(),"until":0}]
    })
}

#[tokio::test]
async fn signout_reuses_the_connection_opened_by_registration() {
    let (_root, engine, listener) = registered().await;
    engine.block_directory();
    let request = registration_request(&listener);
    let service = async {
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/redeem");
        let response = json!({"code":0,"data":new_registration(&engine)}).to_string();
        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{response}",
                    response.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();

        let (line, packet) = read_center_request(&mut stream).await;
        assert_eq!(line, "POST /v1/device/remove HTTP/1.1\r\n");
        let request: Value = serde_json::from_str(packet["body"].as_str().unwrap()).unwrap();
        assert_eq!(request["registration"], "new-registration");
        reply_with_roster(&mut stream, json!({})).await;
    };
    let user = async {
        engine.directory_action(request).await.unwrap();
        remove_self(&engine).await.unwrap();
    };
    timeout(Duration::from_secs(4), async {
        tokio::join!(user, service)
    })
    .await
    .expect("both session changes should use the same connection");
    assert!(Disk::load(&engine.dir).unwrap().center.is_none());
    engine.close().await;
}

#[tokio::test]
async fn registration_recovers_a_lost_reply_with_a_status_check() {
    let (_root, engine, listener) = registered().await;
    engine.block_directory();
    let request = registration_request(&listener);
    let service = async {
        let (stream, path, redeem) = receive_signed(&listener).await;
        assert_eq!(path, "auth/redeem");
        drop(stream);
        let (mut check, path, status) = receive_signed(&listener).await;
        assert_eq!(path, "auth/registration/get");
        assert_eq!(status["token"], redeem["token"]);
        assert_ne!(status["nonce"], redeem["nonce"]);
        reply_with_roster(&mut check, new_registration(&engine)).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(request), service);
    result.unwrap();
    let center = Disk::load(&engine.dir).unwrap().center.unwrap();
    assert_eq!(center.registration, "new-registration");
    assert!(!center.blocked);
    engine.close().await;
}

#[tokio::test]
async fn retry_checks_an_uncertain_registration_before_using_the_grant_again() {
    let (_root, engine, listener) = registered().await;
    engine.block_directory();
    let request = registration_request(&listener);
    let first = async {
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/redeem");
        reject(&mut stream, 504).await;
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/registration/get");
        reply_with_roster(&mut stream, json!({"pending":true})).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(request.clone()), first);
    assert_eq!(
        Engine::public_error(&result.unwrap_err()),
        "registrationPending"
    );
    assert_eq!(engine.view()["center"]["blocked"], true);

    let retry = async {
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/registration/get");
        reply_with_roster(&mut stream, new_registration(&engine)).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(request), retry);
    result.unwrap();
    assert_eq!(engine.view()["center"]["account"], "new-account");
    engine.close().await;
}

#[tokio::test]
async fn a_slow_successful_registration_uses_one_request() {
    let (_root, engine, listener) = registered().await;
    engine.block_directory();
    let request = registration_request(&listener);
    let service = async {
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/redeem");
        sleep(Duration::from_millis(3500)).await;
        reply_with_roster(&mut stream, new_registration(&engine)).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(request), service);
    result.unwrap();
    assert_eq!(engine.view()["center"]["account"], "new-account");
    engine.close().await;
}

#[tokio::test]
async fn registration_on_an_older_center_does_not_repeat_an_ambiguous_redemption() {
    let (_root, engine, listener) = registered().await;
    engine.block_directory();
    let request = registration_request(&listener);
    let service = async {
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/redeem");
        reject(&mut stream, 504).await;
        let (mut stream, path, _) = receive_signed(&listener).await;
        assert_eq!(path, "auth/registration/get");
        reject(&mut stream, 404).await;
    };
    let (result, ()) = tokio::join!(engine.directory_action(request), service);
    assert_eq!(Engine::public_error(&result.unwrap_err()), "centerTimeout");
    assert_eq!(engine.view()["center"]["blocked"], true);
    engine.close().await;
}
