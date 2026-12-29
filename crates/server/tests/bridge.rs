use extenda_client::{Client, Config as ClientConfig, bridge::Session};
use extenda_core::bridge::{DIAGNOSTIC_CHARACTERISTIC as C, DIAGNOSTIC_SERVICE as S, Event};
use extenda_server::{Config, serve};
use std::{fs, time::Duration};

async fn exercise(insecure: bool) {
    let temp = tempfile::tempdir().unwrap();
    let identity = temp.path().join("identity");
    extenda_core::identity::provision(&identity, "127.0.0.1").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let (stop, rx) = tokio::sync::watch::channel(false);
    let server = tokio::spawn(serve(
        Config {
            bind: address,
            identity: if insecure {
                Default::default()
            } else {
                identity.clone()
            },
            adapter: 0,
            demo: true,
            allow_insecure: insecure,
        },
        rx,
    ));
    let config = ClientConfig {
        endpoint: format!("{}://{address}", if insecure { "http" } else { "https" }),
        ca_pem: fs::read_to_string(identity.join("ca.pem")).unwrap(),
        certificate_pem: fs::read_to_string(identity.join("client.pem")).unwrap(),
        private_key_pem: fs::read_to_string(identity.join("client.key")).unwrap(),
        allow_insecure: insecure,
    };
    let client = Client::new(&config).unwrap();
    let (session, profile) = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match Session::open(&client, "demo-sensor".into()).await {
                Ok(open) => break open,
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    })
    .await
    .unwrap();
    assert!(profile.diagnostic);
    assert_eq!(profile.services[0].uuid, S);
    assert_eq!(session.read(S, C).await.unwrap(), b"Extenda diagnostic");
    // Equal UUIDs must stay isolated by device/session. Owning A must neither
    // block B nor permit a second owner to alter A's subscriptions.
    let (other, other_profile) = Session::open(&client, "demo-sensor-2".into())
        .await
        .unwrap();
    assert_eq!(other_profile.device, "demo-sensor-2");
    assert!(Session::open(&client, "demo-sensor".into()).await.is_err());
    other
        .write(S, C, b"isolated second device", true)
        .await
        .unwrap();
    assert_eq!(other.read(S, C).await.unwrap(), b"isolated second device");
    session.write(S, C, b"roundtrip", true).await.unwrap();
    assert_eq!(session.read(S, C).await.unwrap(), b"roundtrip");
    assert_eq!(other.read(S, C).await.unwrap(), b"isolated second device");
    let mut events = session.events();
    session.subscribe(S, C, true).await.unwrap();
    let notification = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::Notification {
                service,
                characteristic,
                value,
            } = events.recv().await.unwrap()
            {
                break (service, characteristic, value);
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(notification, (S, C, "726f756e6474726970".into()));
    assert!(session.read(S, uuid::Uuid::nil()).await.is_err());
    assert_eq!(session.read(S, C).await.unwrap(), b"roundtrip");
    assert!(session.write(S, C, &[0; 513], false).await.is_err());
    drop(other);
    let (_reopened, _) = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match Session::open(&client, "demo-sensor-2".into()).await {
                Ok(open) => break open,
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    })
    .await
    .unwrap();
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(5), session.closed())
        .await
        .unwrap();
    assert!(session.write(S, C, b"must-not-replay", true).await.is_err());
    server.await.unwrap().unwrap();
}
#[tokio::test]
async fn secure_bidirectional_bridge_and_shutdown() {
    exercise(false).await;
}
#[tokio::test]
async fn explicit_insecure_bidirectional_bridge() {
    exercise(true).await;
}
#[test]
fn insecure_is_never_implicit() {
    let config = ClientConfig {
        endpoint: "http://127.0.0.1:7443".into(),
        ca_pem: String::new(),
        certificate_pem: String::new(),
        private_key_pem: String::new(),
        allow_insecure: false,
    };
    assert!(Client::new(&config).is_err());
    let mut config = config;
    config.allow_insecure = true;
    assert!(Client::new(&config).is_ok());
    config.endpoint = "https://127.0.0.1:7443".into();
    assert!(Client::new(&config).is_err());
}
