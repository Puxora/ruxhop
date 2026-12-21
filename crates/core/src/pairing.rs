use super::*;
use anyhow::bail;
use iroh::endpoint::Connection;
use ruxhop_wire::{Group, Reply, Request, Ticket, connection_code, match_code, read, write};
use tokio::time::{Duration, timeout};

const MAX_LOCAL_MEMBERS: usize = 48;

impl Engine {
    pub fn begin_join(self: &Arc<Self>, ticket: &str, name: &str, kind: &str) -> Result<()> {
        let t = if let Some(code) = connection_code(ticket) {
            self.by_code(&code)?
        } else {
            Ticket::decode(ticket).map_err(|_| anyhow::anyhow!("invite"))?
        };
        let member = self.describe(name, kind)?;
        self.begin_join_ticket(t, member, false)
    }
    pub(crate) fn begin_join_ticket(
        self: &Arc<Self>,
        t: Ticket,
        member: Member,
        confirm_joiner: bool,
    ) -> Result<()> {
        ensure!(member.id != t.owner, "invite");
        {
            let mut s = self.lock();
            ensure!(
                s.disk.center.is_none()
                    && s.joining.is_none()
                    && s.jobs.is_empty()
                    && s.pending.is_empty(),
                "bound"
            );
            if let Some(g) = &s.disk.group {
                ensure!(g.member(&t.owner).is_none(), "bound");
                ensure!(g.members.len() < MAX_LOCAL_MEMBERS, "limit");
            }
            s.invite = None;
            s.joining = Some(String::new());
            s.error = None;
        }
        let this = self.clone();
        tokio::spawn(async move {
            let result = this.join(t, member, confirm_joiner).await;
            let mut s = this.lock();
            s.joining = None;
            if let Err(e) = result {
                s.error = Some(Self::public_error(&e))
            }
        });
        Ok(())
    }
    async fn join(&self, t: Ticket, member: Member, confirm_joiner: bool) -> Result<()> {
        let conn = self
            .connect(&t.owner, &t.hints)
            .await
            .map_err(|_| anyhow::anyhow!("offline"))?;
        let code = match_code(&conn)?;
        self.lock().joining = Some(code.clone());
        let manual = confirm_joiner || connection_code(&t.nonce).is_some();
        let (mut tx, mut rx) = conn.open_bi().await?;
        write(
            &mut tx,
            &Request::Join {
                nonce: t.nonce,
                member: member.clone(),
            },
        )
        .await?;
        tx.finish()?;
        let reply = timeout(Duration::from_secs(110), read(&mut rx)).await??;
        let Reply::Group { group } = reply else {
            bail!("denied")
        };
        group.check(&t.owner)?;
        ensure!(group.member(&self.id()).is_some(), "denied");
        let peer = group.member(&t.owner).context("owner")?.clone();
        if manual
            && !self
                .ask(json!({"type":"verify","name":peer.name,"code":code}))
                .await
        {
            bail!("denied")
        }
        let mut s = self.lock();
        let me = self.id();
        ensure!(s.disk.center.is_none(), "bound");
        s.disk.edit(&self.dir, |d| {
            d.revoked = false;
            match d.group.as_mut() {
                Some(g) if g.owner == me => {
                    if let Some(existing) = g.members.iter_mut().find(|m| m.id == peer.id) {
                        *existing = peer.clone();
                    } else {
                        ensure!(g.members.len() < MAX_LOCAL_MEMBERS, "limit");
                        g.members.push(peer.clone());
                    }
                    g.sign(self.ep().secret_key())
                }
                _ => {
                    let mut g = Group {
                        owner: me.clone(),
                        version: 0,
                        members: vec![member.clone(), peer.clone()],
                        signature: String::new(),
                    };
                    g.sign(self.ep().secret_key())?;
                    d.group = Some(g);
                    Ok(())
                }
            }
        })?;
        s.online(&t.owner);
        self.rediscover
            .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        self.wake.notify_one();
        Ok(())
    }
    pub(crate) async fn accept_join(
        &self,
        peer: &str,
        conn: &Connection,
        m: Member,
        nonce: &str,
        lan: bool,
    ) -> Result<Reply> {
        m.check()?;
        ensure!(peer == m.id, "unknown");
        let expires = {
            let mut s = self.lock();
            ensure!(
                s.can_invite(&self.id())
                    && s.member(peer).is_none()
                    && (s.disk.center.is_none() || m.kind == "web"),
                "owner"
            );
            let i = s.invite.as_ref().context("expired")?;
            ensure!(
                i.until > now()
                    && (!i.guest_only || m.kind == "web")
                    && (i.ticket.nonce == nonce || (m.kind != "web" && lan && i.locator == nonce)),
                "expired"
            );
            let t = i.until;
            s.invite = None;
            t
        };
        let code = match_code(conn)?;
        ensure!(
            self.ask(json!({"type":"join","name":m.name,"code":code,"kind":m.kind}))
                .await,
            "denied"
        );
        ensure!(now() < expires, "expired");
        let mut s = self.lock();
        ensure!(
            s.can_invite(&self.id()) && (s.disk.center.is_none() || m.kind == "web"),
            "owner"
        );
        let reply = if m.kind == "web" {
            let owner = s.member(&self.id()).context("owner")?.clone();
            s.guests.retain(|_, (_, until)| *until > now());
            ensure!(s.guests.len() < 8, "limit");
            s.guests.insert(m.id.clone(), (m, now() + 3600));
            Reply::Guest { owner }
        } else {
            let me_id = self.id();
            let self_member = s.member(&me_id).context("no_group")?.clone();
            let joined = m.clone();
            s.disk.edit(&self.dir, |d| {
                let g = d.group.as_mut().context("no_group")?;
                ensure!(g.members.len() < MAX_LOCAL_MEMBERS, "limit");
                g.members.push(m);
                g.sign(self.ep().secret_key())
            })?;
            // Return a signed 2-member pair view so peer-to-peer pairing stays
            // wire-compatible with older clients without disclosing unrelated peers.
            let mut pair_group = Group {
                owner: me_id,
                version: 0,
                members: vec![self_member, joined],
                signature: String::new(),
            };
            pair_group.sign(self.ep().secret_key())?;
            Reply::Group { group: pair_group }
        };
        s.online(peer);
        self.rediscover
            .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        self.wake.notify_one();
        Ok(reply)
    }
}
