use extenda_client::{Client, Config as ClientConfig};
use extenda_server::{Config, serve};
use std::{fs, time::Duration};

#[tokio::test]
async fn authenticated_stream_and_wrong_identity_rejection() {
    let temp = tempfile::tempdir().unwrap();
    let identity = temp.path().join("identity");
    extenda_core::identity::provision(&identity, "127.0.0.1").unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let bind = listener.local_addr().unwrap();
    drop(listener);
    let (stop, rx) = tokio::sync::watch::channel(false);
    let server = tokio::spawn(serve(
        Config {
            bind,
            identity: identity.clone(),
            adapter: 0,
            demo: true,
            allow_insecure: false,
        },
        rx,
    ));
    let config = ClientConfig {
        endpoint: format!("https://{bind}"),
        ca_pem: fs::read_to_string(identity.join("ca.pem")).unwrap(),
        certificate_pem: fs::read_to_string(identity.join("client.pem")).unwrap(),
        private_key_pem: fs::read_to_string(identity.join("client.key")).unwrap(),
        allow_insecure: false,
    };
    let client = Client::new(&config).unwrap();
    let (first, rx) = tokio::sync::oneshot::channel();
    let stream = tokio::spawn(async move {
        let mut first = Some(first);
        loop {
            let _ = client
                .stream(|snapshot| {
                    if let Some(tx) = first.take() {
                        let _ = tx.send(snapshot);
                    }
                })
                .await;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    let snapshot = tokio::time::timeout(Duration::from_secs(10), rx)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.status, "demo");
    assert_eq!(snapshot.devices[0].id, "demo-sensor");
    let other = temp.path().join("other");
    extenda_core::identity::provision(&other, "127.0.0.1").unwrap();
    let mut invalid = config.clone();
    invalid.certificate_pem = fs::read_to_string(other.join("client.pem")).unwrap();
    invalid.private_key_pem = fs::read_to_string(other.join("client.key")).unwrap();
    assert!(
        tokio::time::timeout(
            Duration::from_secs(5),
            Client::new(&invalid)
                .unwrap()
                .stream(|_| panic!("unauthorized data"))
        )
        .await
        .unwrap()
        .is_err()
    );
    let mut wrong_host = config.clone();
    wrong_host.endpoint = format!("https://localhost:{}", bind.port());
    assert!(
        tokio::time::timeout(
            Duration::from_secs(5),
            Client::new(&wrong_host)
                .unwrap()
                .stream(|_| panic!("unverified host"))
        )
        .await
        .unwrap()
        .is_err()
    );
    let mut plaintext = config;
    plaintext.endpoint = format!("http://{bind}");
    assert!(Client::new(&plaintext).is_err());
    stream.abort();
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
}
