//! Certificate and key files: the checks that saving a configuration, `mqttd
//! check`, and connecting have in common.

use std::path::Path;
use std::sync::Arc;

use biscuit_hash::blake3_hash_bytes;
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ClientConfig, RootCertStore};
use zeroize::Zeroizing;

use crate::config::{MAX_CERTIFICATE_BYTES, read_secret};
use crate::error::Violation;
use crate::profile::TlsFiles;

/// TLS settings, and which file contents they were made from.
#[cfg_attr(not(feature = "engine"), expect(dead_code, reason = "a check needs only the errors"))]
pub(crate) struct Loaded {
    pub config: ClientConfig,
    pub contents: Contents,
}

/// A digest of each file, by the key that names it. Equal ones mean equal
/// credentials, wherever the files are.
#[derive(Default, PartialEq, Eq)]
pub(crate) struct Contents(Vec<(&'static str, [u8; 32])>);

/// Build the TLS settings that `files` describe. `system_roots` supplies the
/// trusted authorities when they name none.
///
/// ## Errors
///
/// The key of the unusable file, and what is wrong with it.
pub(crate) fn client_config(
    files: &TlsFiles,
    system_roots: impl FnOnce() -> RootCertStore,
) -> Result<Loaded, (&'static str, Violation)> {
    let mut contents = Contents::default();
    let roots = match &files.ca {
        Some(path) => {
            let mut roots = RootCertStore::empty();
            for certificate in certificates(&contents.read("ca_file", path)?).ok_or(("ca_file", Violation::Certificate))? {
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
        return Ok(Loaded { config: builder.with_no_client_auth(), contents });
    };
    let chain = certificates(&contents.read("cert_file", &identity.cert)?);
    let chain = chain.ok_or(("cert_file", Violation::Certificate))?;
    let unusable_key = |_| ("key_file", Violation::PrivateKey);
    let key = contents.read("key_file", &identity.key)?;
    let key = PrivateKeyDer::from_pem_slice(&key).map_err(unusable_key)?;
    // This also refuses a key that belongs to another certificate.
    let config = builder.with_client_auth_cert(chain, key).map_err(|_| ("key_file", Violation::PrivateKey))?;
    Ok(Loaded { config, contents })
}

impl Contents {
    fn read(
        &mut self,
        field: &'static str,
        path: &Path,
    ) -> Result<Zeroizing<Vec<u8>>, (&'static str, Violation)> {
        let pem = read_secret(path, MAX_CERTIFICATE_BYTES).map_err(|violation| (field, violation))?;
        if pem.is_empty() {
            return Err((field, Violation::Empty));
        }
        self.0.push((field, blake3_hash_bytes(&pem)));
        Ok(pem)
    }
}

fn certificates(pem: &[u8]) -> Option<Vec<CertificateDer<'static>>> {
    let found: Result<Vec<_>, _> = CertificateDer::pem_slice_iter(pem).collect();
    found.ok().filter(|found| !found.is_empty())
}
