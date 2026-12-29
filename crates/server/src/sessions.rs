//! Bounded ownership per remote device, independent of the scanner's adapter lock.
use anyhow::{Result, ensure};
use btleplug::{api::Peripheral as _, platform::Peripheral};
use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

#[derive(Clone)]
pub(crate) struct Sessions {
    devices: Arc<Mutex<HashSet<String>>>,
    slots: Arc<Semaphore>,
    closing: Arc<AtomicBool>,
}
impl Default for Sessions {
    fn default() -> Self {
        Self {
            devices: Arc::default(),
            slots: Arc::new(Semaphore::new(8)),
            closing: Arc::default(),
        }
    }
}
impl Sessions {
    pub fn claim(&self, device: &str) -> Result<Lease> {
        let slot = self.slots.clone().try_acquire_owned()?;
        let mut devices = self.devices.lock().unwrap_or_else(|e| e.into_inner());
        ensure!(!self.closing.load(Ordering::Acquire), "Server stopping");
        ensure!(
            devices.insert(device.to_owned()),
            "device busy: another session owns this peripheral"
        );
        Ok(Lease {
            owner: Some(Owner {
                devices: self.devices.clone(),
                device: device.to_owned(),
                _slot: slot,
            }),
            peripheral: None,
        })
    }
    pub async fn shutdown(&self) -> Result<()> {
        {
            let _guard = self.devices.lock().unwrap_or_else(|e| e.into_inner());
            self.closing.store(true, Ordering::Release);
        }
        // WebSocket stop + bounded disconnect can each take three seconds.
        let _all = tokio::time::timeout(
            Duration::from_secs(7),
            self.slots.clone().acquire_many_owned(8),
        )
        .await??;
        Ok(())
    }
}
struct Owner {
    devices: Arc<Mutex<HashSet<String>>>,
    device: String,
    _slot: OwnedSemaphorePermit,
}
impl Drop for Owner {
    fn drop(&mut self) {
        self.devices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.device);
    }
}
pub(crate) struct Lease {
    owner: Option<Owner>,
    peripheral: Option<Peripheral>,
}
impl Lease {
    pub fn attach(&mut self, peripheral: Peripheral) {
        self.peripheral = Some(peripheral);
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let owner = self.owner.take();
        if let Some(peripheral) = self.peripheral.take() {
            // Also runs when a WebSocket task is cancelled, setup times out or the
            // Server stops. Retain ownership until disconnect finishes/times out.
            tokio::spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(3), peripheral.disconnect()).await;
                drop(owner);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_devices_coexist_and_duplicates_are_rejected() {
        let sessions = Sessions::default();
        let a = sessions.claim("a").unwrap();
        let b = sessions.claim("b").unwrap();
        assert!(sessions.claim("a").is_err());
        drop(a);
        assert!(sessions.claim("a").is_ok());
        assert!(sessions.claim("b").is_err());
        drop(b);
        assert!(sessions.claim("b").is_ok());
    }
    #[test]
    fn capacity_is_bounded_and_recovered_after_release() {
        let sessions = Sessions::default();
        let mut leases: Vec<_> = (0..8)
            .map(|i| sessions.claim(&i.to_string()).unwrap())
            .collect();
        assert!(sessions.claim("ninth").is_err());
        leases.pop();
        assert!(sessions.claim("ninth").is_ok());
    }
    #[tokio::test]
    async fn shutdown_rejects_new_sessions_and_waits_for_existing_owners() {
        let sessions = Sessions::default();
        let lease = sessions.claim("a").unwrap();
        let stopping = sessions.clone();
        let task = tokio::spawn(async move { stopping.shutdown().await });
        while !sessions.closing.load(Ordering::Acquire) {
            tokio::task::yield_now().await;
        }
        assert!(sessions.claim("b").is_err());
        assert!(!task.is_finished());
        drop(lease);
        task.await.unwrap().unwrap();
        assert!(sessions.claim("a").is_err());
    }
}
