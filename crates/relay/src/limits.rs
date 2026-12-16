use std::{io::ErrorKind, path::PathBuf, sync::Mutex, time::Duration};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio::{
    fs,
    io::AsyncWriteExt,
    time::{Instant, sleep_until},
};

// Reserve time on both clocks in one operation. No connection can reset its
// account's clock by opening a second stream. Locks never span network I/O.
pub struct Rate {
    next: Mutex<Instant>,
    bytes_per_second: f64,
}

impl Rate {
    pub fn new(mbps: u32) -> Self {
        Self {
            next: Mutex::new(Instant::now()),
            bytes_per_second: f64::from(mbps) * 125_000.0,
        }
    }

    fn reserve(&self, size: usize) -> Instant {
        let mut next = self.next.lock().unwrap();
        // Permit a few milliseconds of packet coalescing so a timer tick per
        // datagram cannot become a bottleneck on high-bandwidth links.
        *next = (*next).max(Instant::now() - Duration::from_millis(4))
            + Duration::from_secs_f64(size as f64 / self.bytes_per_second);
        *next
    }

    pub async fn pace(&self, account: &Rate, size: usize) {
        let deadline = self.reserve(size).max(account.reserve(size));
        if deadline > Instant::now() {
            sleep_until(deadline).await;
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Ledger {
    month: i32,
    reserved: u64,
    #[serde(skip)]
    used: u64,
}

fn month() -> i32 {
    let date = OffsetDateTime::now_utc();
    date.year() * 12 + date.month() as i32
}

impl Ledger {
    fn roll(&mut self) {
        let current = month();
        if current > self.month {
            *self = Self {
                month: current,
                ..Default::default()
            };
        }
    }
}

pub struct Quota {
    path: PathBuf,
    cap: u64,
    ledger: tokio::sync::Mutex<Ledger>,
}

impl Quota {
    pub async fn open(path: PathBuf, cap: u64) -> Result<Self> {
        let mut ledger: Ledger = match fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(err) if err.kind() == ErrorKind::NotFound => Ledger::default(),
            Err(err) => return Err(err.into()),
        };
        ledger.used = ledger.reserved;
        ledger.roll();
        Ok(Self {
            path,
            cap,
            ledger: ledger.into(),
        })
    }

    pub fn exhausted(&self, used: u64) -> bool {
        self.cap != 0 && used >= self.cap
    }

    pub async fn usage(&self) -> u64 {
        let mut ledger = self.ledger.lock().await;
        ledger.roll();
        ledger.used
    }

    // Persist ahead of forwarding. On an unclean restart at most 1 MiB of
    // unused allowance is lost. Failure to update the ledger stops forwarding.
    pub async fn charge(&self, size: usize) -> Result<()> {
        let mut ledger = self.ledger.lock().await;
        ledger.roll();
        let next = ledger.used.saturating_add(size as u64);
        ensure!(self.cap == 0 || next <= self.cap, "monthly quota reached");
        if next > ledger.reserved {
            let ceiling = if self.cap == 0 { u64::MAX } else { self.cap };
            let new = Ledger {
                month: ledger.month,
                reserved: next.saturating_add(1 << 20).min(ceiling),
                used: next,
            };
            let temp = self.path.with_extension("pending");
            let mut file = fs::File::create(&temp).await?;
            file.write_all(&serde_json::to_vec(&new)?).await?;
            file.sync_all().await?;
            drop(file);
            fs::rename(temp, &self.path).await?;
            ledger.reserved = new.reserved;
        }
        ledger.used = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn account_and_node_rates_are_aggregate() {
        for (node, account) in [(1, 100), (100, 1)] {
            let node = Rate::new(node);
            let account = Rate::new(account);
            let start = Instant::now();
            tokio::join!(node.pace(&account, 12500), node.pace(&account, 12500));
            assert!(start.elapsed() >= Duration::from_millis(195));
        }
    }

    #[tokio::test]
    async fn quota_survives_restart() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "ruxhop-test-{}-{}.json",
            std::process::id(),
            OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        let quota = Quota::open(path.clone(), 1000).await?;
        quota.charge(950).await?;
        assert!(quota.charge(51).await.is_err());
        quota.charge(50).await?;
        let reopened = Quota::open(path.clone(), 1000).await?;
        assert!(reopened.charge(1).await.is_err());
        fs::remove_file(path).await?;
        Ok(())
    }
}
