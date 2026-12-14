use std::path::Path;
use anyhow::Result;

/// Download the certificate for a program and install it in the user's trusted store.
pub fn install_certificate(cert_url: &str, app_name: &str, temp_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(temp_dir)?;
    let cert_path = temp_dir.join(format!("{}.crt", app_name));

    // Download certificate
    let client = reqwest::blocking::Client::builder()
        .user_agent("suite_install/0.1")
        .build()?;
    let bytes = client.get(cert_url).send()?.bytes()?;
    std::fs::write(&cert_path, &bytes)?;

    install_cert_windows(&cert_path)?;
    Ok(())
}

/// Ajoute le certificat (DER ou PEM) au magasin « Autorités racines de confiance » de
/// l'utilisateur, par la CryptoAPI (sans lancer `certutil`, que les antivirus signalent).
/// Windows affiche alors sa propre demande de confirmation.
#[cfg(windows)]
fn install_cert_windows(cert_path: &Path) -> anyhow::Result<()> {
    use windows_sys::Win32::Security::Cryptography::{
        CertAddEncodedCertificateToStore, CertCloseStore, CertOpenStore, CryptStringToBinaryA, CERT_STORE_ADD_REPLACE_EXISTING, CERT_STORE_PROV_SYSTEM_W, CERT_SYSTEM_STORE_CURRENT_USER, CRYPT_STRING_BASE64HEADER, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };
    let raw = std::fs::read(cert_path)?;
    let der = if raw.starts_with(b"-----BEGIN") {
        // SAFETY : premier appel pour la taille, second dans un tampon de cette taille.
        unsafe {
            let mut len = 0u32;
            if CryptStringToBinaryA(raw.as_ptr(), raw.len() as u32, CRYPT_STRING_BASE64HEADER, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err(anyhow::anyhow!("certificat PEM illisible"));
            }
            let mut der = vec![0u8; len as usize];
            if CryptStringToBinaryA(raw.as_ptr(), raw.len() as u32, CRYPT_STRING_BASE64HEADER, der.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err(anyhow::anyhow!("certificat PEM illisible"));
            }
            der.truncate(len as usize);
            der
        }
    } else {
        raw
    };
    let name: Vec<u16> = "Root".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY : magasin fermé après l'ajout ; données vivantes pendant l'appel.
    unsafe {
        let store = CertOpenStore(CERT_STORE_PROV_SYSTEM_W, 0, 0, CERT_SYSTEM_STORE_CURRENT_USER, name.as_ptr().cast());
        if store.is_null() {
            return Err(anyhow::anyhow!("magasin de certificats : {}", std::io::Error::last_os_error()));
        }
        let ok = CertAddEncodedCertificateToStore(store, X509_ASN_ENCODING | PKCS_7_ASN_ENCODING, der.as_ptr(), der.len() as u32, CERT_STORE_ADD_REPLACE_EXISTING, std::ptr::null_mut()) != 0;
        let err = std::io::Error::last_os_error();
        CertCloseStore(store, 0);
        if ok {
            Ok(())
        } else {
            Err(anyhow::anyhow!("certificat non ajouté : {err}"))
        }
    }
}

#[cfg(not(windows))]
fn install_cert_windows(_cert_path: &Path) -> anyhow::Result<()> {
    Ok(()) // no-op on non-Windows
}

/// Returns true if a certificate exists for this app in the repo.
pub fn cert_exists(cert_url: &str) -> bool {
    let client = reqwest::blocking::Client::builder()
        .user_agent("suite_install/0.1")
        .build();
    if let Ok(c) = client {
        if let Ok(resp) = c.head(cert_url).send() {
            return resp.status().is_success();
        }
    }
    false
}
