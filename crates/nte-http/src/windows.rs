use std::{
    io::{self, Read, Write},
    net::TcpStream,
    sync::{Arc, LazyLock},
};

use rustls::{
    ClientConfig, ClientConnection, RootCertStore, SignatureScheme, StreamOwned,
    crypto::WebPkiSupportedAlgorithms,
    pki_types::{ServerName, SignatureVerificationAlgorithm},
};
use ureq::{ReadWrite, TlsConnector};

type Algorithm = &'static dyn SignatureVerificationAlgorithm;
type Scheme = (SignatureScheme, &'static [Algorithm]);

// Keep the same TLS signature schemes and certificate algorithms as Rustls's ring
// provider. CNG handles P-256 and P-384. WebPKI keeps the original RSA key limits,
// the absent-parameters variants and Ed25519 support.
fn signatures() -> WebPkiSupportedAlgorithms {
    use rustls::SignatureScheme::*;
    use rustls::pki_types::alg_id;
    use webpki::ring;

    static ECDSA: LazyLock<Vec<(SignatureScheme, Vec<Algorithm>)>> = LazyLock::new(|| {
        rustls_cng_crypto::SUPPORTED_SIG_ALGS
            .mapping
            .iter()
            .filter(|(scheme, _)| matches!(scheme, ECDSA_NISTP384_SHA384 | ECDSA_NISTP256_SHA256))
            .map(|&(scheme, algorithms)| {
                let supported = algorithms
                    .iter()
                    .copied()
                    .filter(|alg| {
                        [alg_id::ECDSA_P256, alg_id::ECDSA_P384].contains(&alg.public_key_alg_id())
                    })
                    .collect();
                (scheme, supported)
            })
            .collect()
    });
    static OTHER: &[Scheme] = &[
        (ED25519, &[ring::ED25519]),
        (RSA_PSS_SHA512, &[ring::RSA_PSS_2048_8192_SHA512_LEGACY_KEY]),
        (RSA_PSS_SHA384, &[ring::RSA_PSS_2048_8192_SHA384_LEGACY_KEY]),
        (RSA_PSS_SHA256, &[ring::RSA_PSS_2048_8192_SHA256_LEGACY_KEY]),
        (RSA_PKCS1_SHA512, &[ring::RSA_PKCS1_2048_8192_SHA512]),
        (RSA_PKCS1_SHA384, &[ring::RSA_PKCS1_2048_8192_SHA384]),
        (RSA_PKCS1_SHA256, &[ring::RSA_PKCS1_2048_8192_SHA256]),
    ];
    static MAPPING: LazyLock<Vec<Scheme>> = LazyLock::new(|| {
        ECDSA
            .iter()
            .map(|(scheme, algs)| (*scheme, algs.as_slice()))
            .chain(OTHER.iter().copied())
            .collect()
    });
    static ALL: LazyLock<Vec<Algorithm>> = LazyLock::new(|| {
        let mut all = vec![
            ring::RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS,
            ring::RSA_PKCS1_2048_8192_SHA384_ABSENT_PARAMS,
            ring::RSA_PKCS1_2048_8192_SHA512_ABSENT_PARAMS,
        ];
        for (_, algorithms) in MAPPING.iter() {
            all.extend_from_slice(algorithms);
        }
        all
    });
    WebPkiSupportedAlgorithms {
        all: &ALL,
        mapping: &MAPPING,
    }
}

fn provider() -> rustls::crypto::CryptoProvider {
    let mut provider = rustls_cng_crypto::default_provider();
    provider.signature_verification_algorithms = signatures();
    provider
}

static CONFIG: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = ClientConfig::builder_with_provider(provider().into())
        .with_safe_default_protocol_versions()
        .expect("provider supports TLS 1.2 and 1.3")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
});

pub(super) struct Connector;

impl TlsConnector for Connector {
    fn connect(
        &self,
        host: &str,
        mut io: Box<dyn ReadWrite>,
    ) -> Result<Box<dyn ReadWrite>, ureq::Error> {
        let host = host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(host);
        let server_name = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;
        let mut connection =
            ClientConnection::new(CONFIG.clone(), server_name).map_err(io::Error::other)?;
        connection.complete_io(&mut io)?;
        Ok(Box::new(Connection(StreamOwned::new(connection, io))))
    }
}

#[derive(Debug)]
struct Connection(StreamOwned<ClientConnection, Box<dyn ReadWrite>>);

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl ReadWrite for Connection {
    fn socket(&self) -> Option<&TcpStream> {
        self.0.get_ref().socket()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_rustls_ring_capabilities() {
        let previous = rustls::crypto::ring::default_provider();
        let current = provider();
        assert!(
            current
                .cipher_suites
                .iter()
                .map(|s| s.suite())
                .eq(previous.cipher_suites.iter().map(|s| s.suite()))
        );
        assert!(
            current
                .kx_groups
                .iter()
                .map(|g| g.name())
                .eq(previous.kx_groups.iter().map(|g| g.name()))
        );
        let expected = previous.signature_verification_algorithms;
        let actual = current.signature_verification_algorithms;
        let ids = |alg: &Algorithm| (alg.public_key_alg_id(), alg.signature_alg_id());
        assert_eq!(actual.supported_schemes(), expected.supported_schemes());
        for ((_, a), (_, b)) in actual.mapping.iter().zip(expected.mapping) {
            assert!(a.iter().map(ids).eq(b.iter().map(ids)));
        }
        assert_eq!(actual.all.len(), expected.all.len());
        for algorithm in expected.all {
            assert!(actual.all.iter().any(|a| ids(a) == ids(algorithm)));
        }
    }
}
