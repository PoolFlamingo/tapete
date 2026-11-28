//! **The TLS of each platform**, in a single place. There are two consumers: the HTTP clients
//! (`reqwest`: Scryfall, the updater, the Tapete server…) and the iroh node.
//!
//! On desktop, the system verifier (the certificates the system already has, with their
//! revocation). On Android (and iOS, until it is tested there) that verifier panics if it is not
//! initialized with its Kotlin part, so on mobile the Mozilla root certificates embedded in the app
//! are used: no Kotlin or JNI at startup. The authorities someone installs by hand on the phone are
//! lost, which this app does not need.
//!
//! 🛑 Nobody else creates a client: no `reqwest::Client::builder()`, `with_platform_verifier` or
//! `CaTlsConfig::` outside this file (a test watches it).

/// The `User-Agent` of all the app's requests: Scryfall asks for a name and a way of contact, and
/// GitHub, Google Fonts and the other sites of `sources` see it too.
pub const USER_AGENT: &str = concat!(
    "Tapete/",
    env!("CARGO_PKG_VERSION"),
    " (+https://tapete.zodhub.app)"
);

/// A `reqwest::ClientBuilder` with the TLS of this platform. It is used like this:
/// `tls::reqwest(reqwest::Client::builder()).user_agent(tls::USER_AGENT).build()`.
pub fn reqwest(b: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    #[cfg(mobile)]
    {
        b.tls_certs_only(reqwest_roots().iter().cloned())
    }
    #[cfg(not(mobile))]
    {
        b
    }
}

/// The Mozilla root certificates the way `reqwest` wants them, built once.
#[cfg(mobile)]
fn reqwest_roots() -> &'static [reqwest::Certificate] {
    use std::sync::OnceLock;
    static ROOTS: OnceLock<Vec<reqwest::Certificate>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        webpki_root_certs::TLS_SERVER_ROOT_CERTS
            .iter()
            .filter_map(|c| reqwest::Certificate::from_der(c.as_ref()).ok())
            .collect()
    })
}

/// The certificates the iroh node checks the relays with.
pub fn iroh() -> iroh::tls::CaTlsConfig {
    #[cfg(mobile)]
    {
        iroh::tls::CaTlsConfig::embedded()
    }
    #[cfg(not(mobile))]
    {
        iroh::tls::CaTlsConfig::system()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn collect_files(dir: &Path, output: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_files(&p, output);
            } else if p.extension().is_some_and(|x| x == "rs") {
                output.push(p);
            }
        }
    }

    #[test]
    fn no_client_or_verifier_outside_tls_rs() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut all_files = Vec::new();
        collect_files(&src, &mut all_files);
        let mut offenders = Vec::new();
        for f in all_files {
            if f.file_name().is_some_and(|n| n == "tls.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            for (i, l) in text.lines().enumerate() {
                let l = l.trim();
                if l.starts_with("//") {
                    continue;
                }
                let is_client = l.contains("Client::builder()") && !l.contains("tls::reqwest(");
                if is_client || l.contains("with_platform_verifier") || l.contains("CaTlsConfig::")
                {
                    offenders.push(format!("{}:{}", f.display(), i + 1));
                }
            }
        }
        assert!(offenders.is_empty(), "TLS outside tls.rs: {offenders:?}");
    }
}
