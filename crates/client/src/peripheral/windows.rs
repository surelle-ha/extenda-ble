use crate::bridge::Session;
use anyhow::{Context, Result};
use extenda_core::bridge::{Event, Profile};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use tokio::sync::mpsc;
use uuid::Uuid;
use windows::{
    Devices::Bluetooth::{BluetoothAdapter, BluetoothError, GenericAttributeProfile::*},
    Foundation::TypedEventHandler,
    Storage::Streams::{DataReader, DataWriter, IBuffer},
    core::GUID,
};

pub async fn capabilities() -> Result<serde_json::Value> {
    let adapter = tokio::time::timeout(
        Duration::from_secs(10),
        BluetoothAdapter::GetDefaultAsync()?,
    )
    .await??;
    Ok(
        serde_json::json!({"supported":adapter.IsPeripheralRoleSupported()?,"central":adapter.IsCentralRoleSupported()?,"low_energy":adapter.IsLowEnergySupported()?}),
    )
}
struct Registered {
    characteristic: GattLocalCharacteristic,
    read: Option<i64>,
    write: Option<i64>,
    subscription: Option<i64>,
}
impl Drop for Registered {
    fn drop(&mut self) {
        if let Some(token) = self.read {
            let _ = self.characteristic.RemoveReadRequested(token);
        }
        if let Some(token) = self.write {
            let _ = self.characteristic.RemoveWriteRequested(token);
        }
        if let Some(token) = self.subscription {
            let _ = self.characteristic.RemoveSubscribedClientsChanged(token);
        }
    }
}
struct Advertising {
    providers: Vec<GattServiceProvider>,
    handlers: Vec<Registered>,
    status_handlers: Vec<(GattServiceProvider, i64)>,
}
impl Drop for Advertising {
    fn drop(&mut self) {
        for provider in &self.providers {
            let _ = provider.StopAdvertising();
        }
        for (provider, token) in &self.status_handlers {
            let _ = provider.RemoveAdvertisementStatusChanged(*token);
        }
    }
}
fn guid(uuid: Uuid) -> GUID {
    GUID::from_u128(uuid.as_u128())
}
fn buffer(value: &[u8]) -> windows::core::Result<IBuffer> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(value)?;
    writer.DetachBuffer()
}
fn reserved(uuid: Uuid) -> bool {
    [0x1800u128, 0x1801, 0x180a, 0x1813]
        .iter()
        .any(|short| uuid.as_u128() == (short << 96) | 0x0000_1000_8000_0080_5f9b_34fb)
}

pub async fn advertise(
    session: Session,
    profile: Profile,
    report: &(impl Fn(String) + Send + Sync),
) -> Result<()> {
    let mut events = session.events();
    let adapter = tokio::time::timeout(
        Duration::from_secs(10),
        BluetoothAdapter::GetDefaultAsync()?,
    )
    .await??;
    anyhow::ensure!(
        adapter.IsPeripheralRoleSupported()?,
        "local adapter does not support BLE peripheral role"
    );
    let mut resources = Advertising {
        providers: vec![],
        handlers: vec![],
        status_handlers: vec![],
    };
    let mut notify_map = HashMap::new();
    let mut seen = HashSet::new();
    let (errors, mut error_rx) = mpsc::channel::<String>(8);
    let handle = tokio::runtime::Handle::current();
    let skipped = profile.services.iter().filter(|s| reserved(s.uuid)).count();
    for service in &profile.services {
        if reserved(service.uuid) {
            continue;
        }
        anyhow::ensure!(
            service.primary,
            "secondary/included services require a device-specific bridge"
        );
        let result = tokio::time::timeout(
            Duration::from_secs(10),
            GattServiceProvider::CreateAsync(guid(service.uuid))?,
        )
        .await??;
        anyhow::ensure!(
            result.Error()? == BluetoothError::Success,
            "cannot create service {}: {:?}",
            service.uuid,
            result.Error()?
        );
        let provider = result.ServiceProvider()?;
        // Register early so any later error still stops and releases everything.
        resources.providers.push(provider.clone());
        let failures = errors.clone();
        let token = provider.AdvertisementStatusChanged(&TypedEventHandler::<
            GattServiceProvider,
            GattServiceProviderAdvertisementStatusChangedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref()
                && let Ok(error) = args.Error()
                && (error != BluetoothError::Success
                    || args.Status().ok() == Some(GattServiceProviderAdvertisementStatus::Aborted))
            {
                let _ = failures.try_send(format!("Windows BLE advertising error: {error:?}"));
            }
            Ok(())
        }))?;
        resources.status_handlers.push((provider.clone(), token));
        for c in &service.characteristics {
            anyhow::ensure!(
                seen.insert(c.uuid),
                "duplicate characteristic UUID {} cannot be routed unambiguously",
                c.uuid
            );
            let mut flags = GattCharacteristicProperties::None;
            if c.read {
                flags |= GattCharacteristicProperties::Read;
            }
            if c.write {
                flags |= GattCharacteristicProperties::Write;
            }
            if c.write_without_response {
                flags |= GattCharacteristicProperties::WriteWithoutResponse;
            }
            if c.notify {
                flags |= GattCharacteristicProperties::Notify;
            }
            if c.indicate {
                flags |= GattCharacteristicProperties::Indicate;
            }
            anyhow::ensure!(
                flags != GattCharacteristicProperties::None,
                "characteristic {} has no supported operations",
                c.uuid
            );
            let parameters = GattLocalCharacteristicParameters::new()?;
            parameters.SetCharacteristicProperties(flags)?;
            parameters.SetReadProtectionLevel(GattProtectionLevel::Plain)?;
            parameters.SetWriteProtectionLevel(GattProtectionLevel::Plain)?;
            let result = tokio::time::timeout(
                Duration::from_secs(10),
                provider
                    .Service()?
                    .CreateCharacteristicAsync(guid(c.uuid), &parameters)?,
            )
            .await??;
            anyhow::ensure!(
                result.Error()? == BluetoothError::Success,
                "cannot create characteristic {}: {:?}",
                c.uuid,
                result.Error()?
            );
            let local = result.Characteristic()?;
            let mut registered = Registered {
                characteristic: local.clone(),
                read: None,
                write: None,
                subscription: None,
            };
            let service_uuid = service.uuid;
            let characteristic = c.uuid;
            if c.read {
                let remote = session.clone();
                let runtime = handle.clone();
                registered.read =
                    Some(local.ReadRequested(&TypedEventHandler::<
                        GattLocalCharacteristic,
                        GattReadRequestedEventArgs,
                    >::new(move |_, args| {
                        let args = args
                            .as_ref()
                            .ok_or_else(windows::core::Error::empty)?
                            .clone();
                        let deferral = args.GetDeferral()?;
                        let remote = remote.clone();
                        runtime.spawn(async move {
                            if let Ok(request) = async { args.GetRequestAsync()?.await }.await {
                                if request.Offset().unwrap_or(1) != 0 {
                                    let _ = request.RespondWithProtocolError(0x07);
                                } else {
                                    match remote
                                        .read(service_uuid, characteristic)
                                        .await
                                        .and_then(|bytes| Ok(buffer(&bytes)?))
                                    {
                                        Ok(value) => {
                                            let _ = request.RespondWithValue(&value);
                                        }
                                        Err(_) => {
                                            let _ = request.RespondWithProtocolError(0x0e);
                                        }
                                    }
                                }
                            }
                            let _ = deferral.Complete();
                        });
                        Ok(())
                    }))?);
            }
            if c.write || c.write_without_response {
                let remote = session.clone();
                let runtime = handle.clone();
                let failures = errors.clone();
                registered.write =
                    Some(local.WriteRequested(&TypedEventHandler::<
                        GattLocalCharacteristic,
                        GattWriteRequestedEventArgs,
                    >::new(move |_, args| {
                        let args = args
                            .as_ref()
                            .ok_or_else(windows::core::Error::empty)?
                            .clone();
                        let deferral = args.GetDeferral()?;
                        let remote = remote.clone();
                        let failures = failures.clone();
                        runtime.spawn(async move {
                            if let Ok(request) = async { args.GetRequestAsync()?.await }.await {
                                let with_response = request.Option().ok()
                                    == Some(GattWriteOption::WriteWithResponse);
                                let result: Result<()> = async {
                                    anyhow::ensure!(
                                        request.Offset()? == 0,
                                        "long/prepared writes are not supported"
                                    );
                                    let bytes = {
                                        let value = request.Value()?;
                                        anyhow::ensure!(value.Length()? <= 512, "write too large");
                                        let mut bytes = vec![0; value.Length()? as usize];
                                        DataReader::FromBuffer(&value)?.ReadBytes(&mut bytes)?;
                                        bytes
                                    };
                                    remote
                                        .write(service_uuid, characteristic, &bytes, with_response)
                                        .await
                                }
                                .await;
                                if with_response {
                                    if result.is_ok() {
                                        let _ = request.Respond();
                                    } else {
                                        let _ = request.RespondWithProtocolError(0x0e);
                                    }
                                }
                                if let Err(error) = result {
                                    let _ = failures.try_send(format!(
                                        "GATT write failed; never replayed: {error:#}"
                                    ));
                                }
                            }
                            let _ = deferral.Complete();
                        });
                        Ok(())
                    }))?);
            }
            if c.notify || c.indicate {
                let remote = session.clone();
                let runtime = handle.clone();
                let failures = errors.clone();
                registered.subscription =
                    Some(local.SubscribedClientsChanged(&TypedEventHandler::<
                        GattLocalCharacteristic,
                        windows::core::IInspectable,
                    >::new(
                        move |sender, _| {
                            let enabled = sender
                                .as_ref()
                                .ok_or_else(windows::core::Error::empty)?
                                .SubscribedClients()?
                                .Size()?
                                > 0;
                            let remote = remote.clone();
                            let failures = failures.clone();
                            runtime.spawn(async move {
                                if let Err(error) = remote
                                    .subscribe(service_uuid, characteristic, enabled)
                                    .await
                                {
                                    let _ = failures.try_send(format!(
                                        "notification subscription failed: {error:#}"
                                    ));
                                }
                            });
                            Ok(())
                        },
                    ))?);
                notify_map.insert((service_uuid, characteristic), local.clone());
            }
            resources.handlers.push(registered);
        }
    }
    anyhow::ensure!(
        !resources.providers.is_empty(),
        "no publishable services: Windows reserves GAP, GATT, Device Information and Scan Parameters"
    );
    let parameters = GattServiceProviderAdvertisingParameters::new()?;
    parameters.SetIsConnectable(true)?;
    parameters.SetIsDiscoverable(true)?;
    for provider in &resources.providers {
        provider.StartAdvertisingWithParameters(&parameters)?;
    }
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let statuses = resources.providers.iter().map(|p| p.AdvertisementStatus()).collect::<windows::core::Result<Vec<_>>>()?;
            if statuses.contains(&GattServiceProviderAdvertisementStatus::Aborted) {
                tokio::time::sleep(Duration::from_millis(200)).await;
                anyhow::bail!("Windows aborted BLE advertising: {}", error_rx.try_recv().unwrap_or_else(|_| "driver supplied no error".into()));
            }
            if statuses.iter().all(|s| *s == GattServiceProviderAdvertisementStatus::Started || *s == GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData) { return Ok::<_,anyhow::Error>(()); }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }).await.context("Windows did not start advertising")??;
    let partial = resources.providers.iter().any(|p| {
        p.AdvertisementStatus().ok()
            == Some(GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData)
    });
    report(format!(
        "Advertising {} service(s) locally{}. {} reserved service(s) omitted.{}",
        resources.providers.len(),
        if profile.diagnostic {
            " [DIAGNOSTIC]"
        } else {
            ""
        },
        skipped,
        if partial {
            " Some UUIDs did not fit in advertisements; service-filtered apps may not find this bridge."
        } else {
            ""
        }
    ));
    let mut check = tokio::time::interval(Duration::from_secs(3));
    loop {
        tokio::select! {
            _ = session.closed() => anyhow::bail!("remote bridge disconnected; local advertising withdrawn"),
            error = error_rx.recv() => anyhow::bail!("{}", error.unwrap_or_else(|| "local bridge event channel closed".into())),
            event = events.recv() => match event? {
                Event::Notification { service, characteristic, value } => {
                    if let Some(local) = notify_map.get(&(service, characteristic)) {
                        let bytes = hex::decode(value)?;
                        for client in local.SubscribedClients()? { anyhow::ensure!(bytes.len() <= client.MaxNotificationSize()? as usize, "local BLE MTU is too small for remote notification; refusing silent truncation"); }
                        let notification = { let value = buffer(&bytes)?; local.NotifyValueAsync(&value)? };
                        tokio::time::timeout(Duration::from_secs(3), notification).await??;
                    }
                }
                Event::Closed { error } => anyhow::bail!(error),
                _ => {},
            },
            _ = check.tick() => {
                for provider in &resources.providers {
                    let status = provider.AdvertisementStatus()?;
                    anyhow::ensure!(status == GattServiceProviderAdvertisementStatus::Started || status == GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData, "local BLE advertising stopped");
                }
            }
        }
    }
}
