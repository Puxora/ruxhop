use super::*;
use ruxhop_wire::{CONNECTION_CODE_LENGTH, connection_code};

const TICK: Duration = Duration::from_secs(1);

impl Engine {
    pub async fn connection_action(self: &Arc<Self>, args: Value) -> Result<Value> {
        match args["op"].as_str() {
            Some("connection") => self.issue_connection().await,
            Some("connectionPeer") => self.issue_peer_connection(args).await,
            Some("connect") => self.connect_short(args).await,
            _ => anyhow::bail!("invalid"),
        }
    }

    async fn connection_packet(&self, url: &str, path: &str, mut body: Value) -> Result<Value> {
        body["time"] = json!(now());
        body["nonce"] = json!(state::token());
        let response = self
            .center_request("grant", url, path, body)
            .await
            .map_err(|error| {
                let code = request_error(&error, "grant");
                error.context(code)
            })?;
        if let Some(reason @ ("invite" | "denied" | "connectionCodeBusy")) =
            response["data"]["reason"].as_str()
        {
            anyhow::bail!("{reason}");
        }
        if response["code"] == 404 {
            anyhow::bail!("invite");
        }
        Ok(response)
    }

    fn authorizer(&self) -> Option<(String, String)> {
        self.lock()
            .disk
            .center
            .as_ref()
            .filter(|c| !c.blocked && !c.temporary)
            .map(|c| (c.url.clone(), c.registration.clone()))
    }

    async fn issue_connection(self: &Arc<Self>) -> Result<Value> {
        let (_, registration) = self.authorizer().context("removed")?;
        let _guard = self.issuance_guard().await?;
        let session = self.authorizer().context("removed")?;
        ensure!(session.1 == registration, "removed");
        ensure!(
            !self
                .lock()
                .pending
                .values()
                .any(|p| p.details["type"] == "join"),
            "busy"
        );
        let url = origin(&session.0)?;
        let response = self
            .connection_packet(
                &url,
                "/v1/connection/create",
                json!({"registration": registration}),
            )
            .await?;
        ensure!(self.authorizer().as_ref() == Some(&session), "removed");
        check_response(&response)?;
        let data = response["data"].clone();
        let code = data["code"].as_str().context("invalid")?.to_owned();
        let expires = data["expires"].as_u64().context("invalid")?;
        ensure!(
            code.len() == CONNECTION_CODE_LENGTH && code.bytes().all(|c| c.is_ascii_digit()),
            "invalid"
        );
        ensure!(expires > now(), "expired");
        self.lock().connection_invite = Some(code.clone());
        let app = self.clone();
        tokio::spawn(async move { app.watch_connection(session, url, code, expires).await });
        Ok(data)
    }

    async fn watch_connection(
        &self,
        session: (String, String),
        url: String,
        code: String,
        expires: u64,
    ) {
        let active = || {
            let presenting = self.lock().connection_invite.as_deref() == Some(code.as_str());
            now() < expires && presenting && self.authorizer().as_ref() == Some(&session)
        };
        while active() {
            let remaining = Duration::from_secs(expires.saturating_sub(now()));
            let next = self.connection_packet(
                &url,
                "/v1/connection/pending/get",
                json!({"registration": session.1, "code": code}),
            );
            let response = tokio::select! {
                _ = self.closed() => return,
                _ = tokio::time::sleep(remaining) => return,
                response = next => response,
            };
            match response {
                Ok(value) if value["code"] == 0 => {
                    if let Some(request) =
                        value["data"]["requests"].as_array().and_then(|r| r.first())
                        && active()
                    {
                        let prompt = self.ask(json!({
                            "type": "join", "name": request["name"], "kind": request["kind"],
                            "code": request["verify"],
                        }));
                        let accept = tokio::select! {
                            _ = self.closed() => return,
                            result = tokio::time::timeout(Duration::from_secs(expires.saturating_sub(now())), prompt) => {
                                match result { Ok(accept) => accept, Err(_) => return }
                            }
                        };
                        if !active() {
                            return;
                        }
                        let answer = json!({
                            "registration": session.1, "request": request["request"], "accept": accept,
                        });
                        let mut result = self
                            .connection_packet(&url, "/v1/connection/answer", answer.clone())
                            .await;
                        if result.as_ref().is_err_and(|e| {
                            matches!(
                                e.to_string().as_str(),
                                "centerConnect" | "centerTimeout" | "centerOffline"
                            )
                        }) && active()
                        {
                            result = self
                                .connection_packet(&url, "/v1/connection/answer", answer.clone())
                                .await;
                        }
                        match result.and_then(|response| check_response(&response)) {
                            Ok(()) if accept => {
                                self.directory_wake.notify_one();
                                return;
                            }
                            Ok(()) => {}
                            Err(error) if error.to_string() == "invite" => return,
                            Err(error) => {
                                let reason = Self::public_error(&error);
                                if accept && reason == "conflict" && active() {
                                    let mut refusal = answer;
                                    refusal["accept"] = json!(false);
                                    let _ = self
                                        .connection_packet(&url, "/v1/connection/answer", refusal)
                                        .await;
                                }
                                self.lock().error = Some(reason);
                            }
                        }
                    }
                }
                Ok(value) if value["code"] == 403 => return,
                Err(error) if error.to_string() == "invite" => return,
                _ => {}
            }
            tokio::select! {
                _ = self.closed() => return,
                _ = tokio::time::sleep(TICK) => {},
            }
        }
    }

    async fn issue_peer_connection(&self, args: Value) -> Result<Value> {
        ensure!(self.internet, "offline");
        let url = origin(args["url"].as_str().context("address")?)?;
        let guest = args["guest"].as_bool().unwrap_or(false);
        if !guest {
            ensure!(self.lock().disk.center.is_none(), "bound");
            let existing = self.view()["invite"].clone();
            if args["fresh"] != true
                && existing["guest"] != true
                && existing["url"] == url
                && existing["until"]
                    .as_u64()
                    .is_some_and(|until| until > now() + 3)
            {
                return Ok(existing);
            }
        }
        self.make_invite(guest)?;
        let invite = self.view()["invite"].clone();
        let code = invite["code"].as_str().context("invite")?;
        let result = self
            .connection_packet(
                &url,
                "/v1/connection/guest/create",
                json!({"code": code, "ticket": invite["ticket"], "guest_only": guest}),
            )
            .await;
        let outcome = result.and_then(|response| {
            check_response(&response)?;
            let expires = response["data"]["expires"].as_u64().context("invalid")?;
            Ok(json!({"code": code, "expires": expires, "url": url}))
        });
        let mut state = self.lock();
        if let Some(local) = state.invite.as_mut().filter(|i| i.locator == code) {
            match outcome.as_ref() {
                Ok(data) => {
                    local.until = local
                        .until
                        .min(data["expires"].as_u64().unwrap_or_default());
                    local.center_url = Some(url);
                }
                Err(_) if guest => state.invite = None,
                Err(_) => {}
            }
        } else {
            anyhow::bail!("expired");
        }
        outcome
    }

    async fn connect_short(self: &Arc<Self>, args: Value) -> Result<Value> {
        let code = connection_code(args["code"].as_str().context("invite")?).context("invite")?;
        let kind = args["kind"].as_str().unwrap_or("desktop");
        let member = self.describe(args["name"].as_str().context("name")?, kind)?;
        let center_only = args["centerOnly"].as_bool() == Some(true);
        if !center_only {
            let mut local = self.by_code(&code).ok();
            if local.is_none() && code.len() == CONNECTION_CODE_LENGTH {
                #[cfg(not(target_os = "ios"))]
                {
                    if !cfg!(test) {
                        local = self.bonjour.find(&code, &self.id()).await;
                    }
                }
                #[cfg(target_os = "ios")]
                {
                    local = local_ticket(&code, &args["local"]);
                }
            }
            if let Some(ticket) = local {
                self.begin_join_ticket(ticket, member, true)?;
                return Ok(json!({"local": true}));
            }
        }
        ensure!(code.len() == CONNECTION_CODE_LENGTH, "offline");
        let url = origin(args["url"].as_str().context("offline")?)?;
        let _management = self.management.lock().await;
        ensure!(!self.ep().is_closed() && !self.busy(), "busy");
        {
            let mut state = self.lock();
            ensure!(
                state.joining.is_none() && state.disk.center.as_ref().is_none_or(|c| c.blocked),
                "bound"
            );
            state.joining = Some(String::new());
            state.error = None;
        }
        let result = self
            .connection_packet(
                &url,
                "/v1/connection/request",
                json!({"code":code,"name":member.name,"kind":kind,
                "remember":args["remember"].as_bool().unwrap_or(true)}),
            )
            .await
            .and_then(|value| {
                check_response(&value)?;
                Ok(value["data"].clone())
            });
        let (request, verify, expires) = match result {
            Ok(value) if value["guest"] == true => {
                self.lock().joining = None;
                return Ok(json!({"guest":true}));
            }
            Ok(value) if value["peer"] == true => {
                self.lock().joining = None;
                let ticket =
                    ruxhop_wire::Ticket::decode(value["ticket"].as_str().context("invite")?)
                        .map_err(|_| anyhow::anyhow!("invite"))?;
                self.begin_join_ticket(ticket, member, true)?;
                return Ok(json!({"local":true}));
            }
            Ok(value) => {
                let request = value["request"].as_str();
                let verify = value["verify"].as_str();
                let expires = value["expires"].as_u64();
                match (request, verify, expires) {
                    (Some(request), Some(verify), Some(expires)) => {
                        (request.to_owned(), verify.to_owned(), expires)
                    }
                    _ => {
                        self.lock().joining = None;
                        anyhow::bail!("invalid");
                    }
                }
            }
            Err(error) => {
                self.lock().joining = None;
                return Err(error);
            }
        };
        self.lock().joining = Some(verify);
        let app = self.clone();
        tokio::spawn(async move {
            let result = app.wait_for_connection(&url, &request, expires).await;
            let mut state = app.lock();
            state.joining = None;
            if let Err(error) = result {
                state.error = Some(Self::public_error(&error));
            }
        });
        Ok(json!({}))
    }

    async fn wait_for_connection(&self, url: &str, request: &str, expires: u64) -> Result<()> {
        // Allow a short grace period to read a consent result accepted before expiry.
        let deadline = tokio::time::Instant::now()
            + Duration::from_secs(expires.saturating_sub(now()).clamp(1, 120) + 3);
        loop {
            ensure!(tokio::time::Instant::now() < deadline, "expired");
            let packet =
                self.connection_packet(url, "/v1/connection/get", json!({"request": request}));
            let next = tokio::select! {
                _ = self.closed() => anyhow::bail!("cancelled"),
                next = tokio::time::timeout_at(deadline, packet) => next.context("expired")?,
            };
            match next {
                Ok(response) => {
                    check_response(&response)?;
                    if response["data"]["pending"] != true {
                        let _management = self.management.lock().await;
                        let current = self.lock().disk.center.clone();
                        ensure!(current.as_ref().is_none_or(|c| c.blocked), "bound");
                        self.apply_center_result(
                            Ok(response),
                            true,
                            "connect",
                            current,
                            url.to_owned(),
                        )
                        .await?;
                        return Ok(());
                    }
                }
                Err(error)
                    if matches!(
                        error.to_string().as_str(),
                        "centerConnect" | "centerTimeout" | "centerOffline"
                    ) => {}
                Err(error) => return Err(error),
            }
            let next_poll = (tokio::time::Instant::now() + TICK).min(deadline);
            tokio::select! {
                _ = self.closed() => anyhow::bail!("cancelled"),
                _ = tokio::time::sleep_until(next_poll) => {},
            }
        }
    }
}

#[cfg(target_os = "ios")]
fn local_ticket(code: &str, entry: &Value) -> Option<ruxhop_wire::Ticket> {
    let owner = entry["id"].as_str()?;
    owner.parse::<iroh::EndpointId>().ok()?;
    let hints: Vec<SocketAddr> = entry["hints"]
        .as_array()?
        .iter()
        .take(8)
        .filter_map(|address| address.as_str()?.parse().ok())
        .filter(ruxhop_wire::local)
        .collect();
    (!hints.is_empty()).then(|| ruxhop_wire::Ticket {
        owner: owner.to_owned(),
        nonce: code.to_owned(),
        hints,
    })
}
