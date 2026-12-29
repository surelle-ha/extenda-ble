use bt_hci::{controller::ExternalController, param::BdAddr};
use std::sync::atomic::{AtomicU8, Ordering};
use trouble_host::prelude::*;
static LINKS: AtomicU8 = AtomicU8::new(0);

#[gatt_server]
struct Server {
    test: TestService,
}
#[gatt_service(uuid = "e17e0001-335e-4b80-a841-d37bf0e8a001")]
struct TestService {
    #[characteristic(uuid = "e17e0002-335e-4b80-a841-d37bf0e8a001", read)]
    marker: [u8; 10],
}

async fn serve<P: PacketPool>(server: &Server<'_>, conn: GattConnection<'_, '_, P>) {
    let count = LINKS.fetch_add(1, Ordering::SeqCst) + 1;
    println!(
        "connected: active_links={count} local={:?}",
        conn.raw().local_address()
    );
    loop {
        match conn.next().await {
            GattConnectionEvent::Disconnected { reason } => {
                println!("disconnected: {reason:?}");
                LINKS.fetch_sub(1, Ordering::SeqCst);
                return;
            }
            GattConnectionEvent::Gatt { event } => {
                let reply = match event {
                    GattEvent::Read(event) if event.handle() == server.test.marker.handle => {
                        let a = BdAddr::new([0xa1, 0, 0x10, 0xda, 0xea, 0xc2]);
                        let b = BdAddr::new([0xb1, 0, 0x10, 0xda, 0xea, 0xc2]);
                        let marker = match conn.raw().local_address() {
                            Some(local) if local == a => Some(*b"identity=A"),
                            Some(local) if local == b => Some(*b"identity=B"),
                            _ => None,
                        };
                        match marker {
                            Some(marker) => {
                                println!(
                                    "read: {:?} active_links={}",
                                    std::str::from_utf8(&marker),
                                    LINKS.load(Ordering::SeqCst)
                                );
                                event.accept_unprocessed(&marker)
                            }
                            None => event.reject(AttErrorCode::UNLIKELY_ERROR),
                        }
                    }
                    event => event.accept(),
                };
                match reply {
                    Ok(reply) => reply.send().await,
                    Err(error) => println!("gatt error: {error:?}"),
                }
            }
            _ => {}
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let mut args = std::env::args().skip(1);
    let index = args
        .next()
        .ok_or("explicit controller index required")?
        .parse::<u16>()?;
    let seconds = args
        .next()
        .unwrap_or_else(|| "900".into())
        .parse::<u64>()?
        .min(1800);
    if args.next().is_some() {
        return Err("usage: extenda-trouble-qualification INDEX [SECONDS]".into());
    }
    let transport = bt_hci_linux::Transport::new(index)?;
    let controller = ExternalController::<_, 8>::new(transport);
    let mut resources: HostResources<DefaultPacketPool, 2, 4, 2> = HostResources::new();
    let stack = trouble_host::new(controller, &mut resources)
        .set_random_address(Address::random([0xcc, 0, 0x10, 0xda, 0xea, 0xc2]))
        .build();
    let mut runner = stack.runner();
    let mut peripheral = stack.peripheral();
    let server = Server::new_with_config(GapConfig::Peripheral(PeripheralConfig {
        name: "Extenda qualification",
        appearance: &appearance::power_device::GENERIC_POWER_DEVICE,
    }))
    .unwrap();
    let mut data_a = [0u8; 31];
    let len_a = AdStructure::encode_slice(
        &[
            AdStructure::Flags(LE_GENERAL_DISCOVERABLE | BR_EDR_NOT_SUPPORTED),
            AdStructure::CompleteLocalName(b"Extenda Test A"),
        ],
        &mut data_a,
    )
    .unwrap();
    let mut data_b = [0u8; 31];
    let len_b = AdStructure::encode_slice(
        &[
            AdStructure::Flags(LE_GENERAL_DISCOVERABLE | BR_EDR_NOT_SUPPORTED),
            AdStructure::CompleteLocalName(b"Extenda Test B"),
        ],
        &mut data_b,
    )
    .unwrap();
    let params = AdvertisementParameters {
        interval_min: embassy_time::Duration::from_millis(437),
        interval_max: embassy_time::Duration::from_millis(437),
        ..Default::default()
    };
    let sets = [
        AdvertisementSet {
            params,
            data: Advertisement::ConnectableScannableUndirected {
                adv_data: &data_a[..len_a],
                scan_data: &[],
            },
            address: Some(BdAddr::new([0xa1, 0, 0x10, 0xda, 0xea, 0xc2])),
        },
        AdvertisementSet {
            params,
            data: Advertisement::ConnectableScannableUndirected {
                adv_data: &data_b[..len_b],
                scan_data: &[],
            },
            address: Some(BdAddr::new([0xb1, 0, 0x10, 0xda, 0xea, 0xc2])),
        },
    ];
    let mut handles = AdvertisementSet::handles(&sets);
    let logic = async {
        let advertiser = peripheral.advertise_ext(&sets, &mut handles).await.unwrap();
        println!("ready: two local test identities (TrouBLE)");
        let first = advertiser
            .accept()
            .await
            .unwrap()
            .with_attribute_server(&server)
            .unwrap();
        let second_task = async {
            loop {
                if let Some(second) = peripheral.try_accept() {
                    serve(&server, second.with_attribute_server(&server).unwrap()).await;
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        };
        futures::join!(serve(&server, first), second_task);
    };
    tokio::select! {
        result = runner.run() => println!("runner stopped: {result:?}"),
        _ = logic => {},
        _ = tokio::signal::ctrl_c() => {},
        _ = tokio::time::sleep(std::time::Duration::from_secs(seconds)) => {},
    }
    Ok(())
}
