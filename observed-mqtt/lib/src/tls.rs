//! Certificate and key files: the checks that saving a configuration, `mqttd
//! check`, and connecting have in common.

use std::path::Path;
use std::sync::Arc;

use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ClientConfig, RootCertStore};

use crate::config::{MAX_CERTIFICATE_BYTES, read_secret};
use crate::error::Violation;
use crate::profile::TlsFiles;

/// Build the TLS settings that `files` describe. `system_roots` supplies the
/// trusted authorities when they name none.
///
/// ## Errors
///
/// The key of the unusable file, and what is wrong with it.
pub(crate) fn client_config(
    files: &TlsFiles,
    system_roots: impl FnOnce() -> RootCertStore,
) -> Result<ClientConfig, (&'static str, Violation)> {
    let roots = match &files.ca {
        Some(path) => {
            let mut roots = RootCertStore::empty();
            for certificate in certificates(path).map_err(|violation| ("ca_file", violation))? {
                roots.add(certificate).map_err(|_| ("ca_file", Violation::Certificate))?;
            }
            roots
        }
        None => system_roots(),
    };
    // Chosen here because installing a process-wide default is the host
    // program's decision, and rustls panics when it finds two and no default.
    let provider = CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(ring::default_provider()));
    let builder = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| ("url", Violation::NeedsTls))?
        .with_root_certificates(roots);
    let Some(identity) = &files.client else {
        return Ok(builder.with_no_client_auth());
    };
    let chain = certificates(&identity.cert).map_err(|violation| ("cert_file", violation))?;
    let key = private_key(&identity.key).map_err(|violation| ("key_file", violation))?;
    // This also refuses a key that belongs to another certificate.
    builder.with_client_auth_cert(chain, key).map_err(|_| ("key_file", Violation::PrivateKey))
}

fn read_pem(path: &Path) -> Result<zeroize::Zeroizing<Vec<u8>>, Violation> {
    let pem = read_secret(path, MAX_CERTIFICATE_BYTES)?;
    if pem.is_empty() { Err(Violation::Empty) } else { Ok(pem) }
}

fn certificates(path: &Path) -> Result<Vec<CertificateDer<'static>>, Violation> {
    let pem = read_pem(path)?;
    let found: Result<Vec<_>, _> = CertificateDer::pem_slice_iter(&pem).collect();
    found.ok().filter(|found| !found.is_empty()).ok_or(Violation::Certificate)
}

fn private_key(path: &Path) -> Result<PrivateKeyDer<'static>, Violation> {
    PrivateKeyDer::from_pem_slice(&read_pem(path)?).map_err(|_| Violation::PrivateKey)
}
