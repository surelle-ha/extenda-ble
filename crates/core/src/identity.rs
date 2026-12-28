use anyhow::{Context, Result};
use rcgen::{
    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
};
use std::{fs, path::Path};

/// Explicit provisioning tool, never invoked implicitly when a connection fails.
pub fn provision(directory: &Path, hostname: &str) -> Result<()> {
    fs::create_dir(directory).context("choose a new, nonexisting identity directory")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    let ca_key = KeyPair::generate()?;
    let mut params = CertificateParams::new(Vec::<String>::new())?;
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "Extenda Root CA");
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::CrlSign,
    ];
    let ca = params.self_signed(&ca_key)?;
    fs::write(directory.join("ca.pem"), ca.pem())?;
    for (name, usage) in [
        ("server", ExtendedKeyUsagePurpose::ServerAuth),
        ("client", ExtendedKeyUsagePurpose::ClientAuth),
    ] {
        let key = KeyPair::generate()?;
        let mut params = CertificateParams::new(if name == "server" {
            vec![hostname.to_owned()]
        } else {
            vec![]
        })?;
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, format!("Extenda {name}"));
        params.use_authority_key_identifier_extension = true;
        params.extended_key_usages = vec![usage];
        let cert = params.signed_by(&key, &ca, &ca_key)?;
        fs::write(directory.join(format!("{name}.pem")), cert.pem())?;
        fs::write(directory.join(format!("{name}.key")), key.serialize_pem())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(
                directory.join(format!("{name}.key")),
                fs::Permissions::from_mode(0o600),
            )?;
        }
    }
    // CA private key is deliberately not retained: this bundle authorizes one client.
    Ok(())
}
