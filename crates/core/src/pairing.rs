use super::*;
use anyhow::bail;
use iroh::endpoint::Connection;
use ruxhop_wire::{Group, Reply, Request, Ticket, match_code, read, write};
use tokio::time::{Duration, timeout};

fn can_replace_solo_group(group: Option<&Group>, me: &str) -> bool {
    match group {
        None => true,
        Some(g) => g.owner == me && g.members.len() == 1 && g.members[0].id == me,
    }
}

impl Engine {
    pub fn begin_join(self: &Arc<Self>, ticket: &str, name: &str, kind: &str) -> Result<()> {
        let t = if ticket.trim().len() == 6 {
            self.by_code(ticket.trim())?
        } else {
            Ticket::decode(ticket).map_err(|_| anyhow::anyhow!("invite"))?
        };
        let member = self.describe(name, kind)?;
        ensure!(member.id != t.owner, "invite");
        {
            let mut s = self.lock();
            ensure!(
                s.disk.center.is_none()
                    && can_replace_solo_group(s.disk.group.as_ref(), &self.id())
                    && s.joining.is_none()
                    && s.jobs.is_empty()
                    && s.pending.is_empty(),
                "bound"
            );
            s.invite = None;
            s.joining = Some(String::new());
            s.error = None;
        }
        let this = self.clone();
        tokio::spawn(async move {
            let result = this.join(t, member).await;
            let mut s = this.lock();
            s.joining = None;
            if let Err(e) = result {
                s.error = Some(Self::public_error(&e))
            }
        });
        Ok(())
    }
    async fn join(&self, t: Ticket, member: Member) -> Result<()> {
        let conn = self
            .connect(&t.owner, &t.hints)
            .await
            .map_err(|_| anyhow::anyhow!("offline"))?;
        let code = match_code(&conn)?;
        self.lock().joining = Some(code.clone());
        let manual = t.nonce.len() == 6;
        let (mut tx, mut rx) = conn.open_bi().await?;
        write(
            &mut tx,
            &Request::Join {
                nonce: t.nonce,
                member,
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
        if manual && !self.ask(json!({"type":"verify","name":group.member(&t.owner).context("owner")?.name,"code":code})).await{
            bail!("denied")
        }
        let mut s = self.lock();
        let me = self.id();
        s.disk.edit(&self.dir, |d| {
            ensure!(can_replace_solo_group(d.group.as_ref(), &me), "bound");
            d.group = Some(group);
            Ok(())
        })?;
        s.online(&t.owner);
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
            s.disk.edit(&self.dir, |d| {
                let g = d.group.as_mut().context("no_group")?;
                g.members.push(m);
                g.sign(self.ep().secret_key())
            })?;
            Reply::Group {
                group: s.disk.group.clone().context("no_group")?,
            }
        };
        s.online(peer);
        self.wake.notify_one();
        Ok(reply)
    }
}
