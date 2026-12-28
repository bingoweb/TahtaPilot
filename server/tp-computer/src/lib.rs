//! How a computer proves who it is (ADR 0059): the owner's own by the lab
//! token, any other by a key of its own that the owner has let in. The key
//! never leaves the computer, so nothing secret is carried there, and
//! what is read on the way is of no use later.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use ed25519_dalek::VerifyingKey;
pub use tp_signing::{HEADER_BOARD, HEADER_SIG, HEADER_TIME, decode_public_key};
use tp_signing::{Identity, IdentityError};

/// The server's own name first, then its other addresses, as the boards know
/// them (ADR 0006).
pub const SERVERS: [&str; 3] = [
    "https://tahtapilot.taylansoylu.tech",
    "https://tahtapilot-edge.taylansoylu.workers.dev",
    "https://tahtapilot-edge.fly.dev",
];
/// `packaging/server-pubkey.txt`, as the boards know it.
const SERVER_KEY: &str = "O6d-XVF9RVqmG-Uro1eOxQRCIJSUipuqMCsTUjHZjjs";
/// Without the letters and digits that look alike.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub enum Access {
    /// The lab token.
    Token(String),
    Own(Box<Own>),
}

/// A computer's own key.
pub struct Own {
    identity: Identity,
    pub id: String,
    server: VerifyingKey,
}

/// A request's signature.
pub struct Signed {
    /// The path with a number that is used once: a signature is good once.
    pub uri: String,
    pub time: String,
    pub sig: String,
}

fn folder(home: &Path) -> PathBuf {
    home.join(".tahtapilot")
}

fn key_file(home: &Path) -> PathBuf {
    folder(home).join("bilgisayar.json")
}

/// `TP_LAB_TOKEN`, or the file of the owner's computer.
#[must_use]
pub fn token(from_env: Option<String>, home: Option<&Path>) -> Option<String> {
    from_env
        .or_else(|| fs::read_to_string(folder(home?).join("lab-token.txt")).ok())
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
}

impl Access {
    /// The token where there is one, else the computer's own key; `None`
    /// when it has neither.
    ///
    /// # Errors
    /// A key file that cannot be read.
    pub fn find(from_env: Option<String>, home: Option<&Path>) -> Result<Option<Self>, String> {
        if let Some(token) = token(from_env, home) {
            return Ok(Some(Self::Token(token)));
        }
        let Some(home) = home else { return Ok(None) };
        match Identity::load(&key_file(home)) {
            Ok(identity) => Ok(Some(Self::Own(Box::new(Own::new(identity)?)))),
            Err(IdentityError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Where the server may be; `given` replaces the known addresses. The
    /// token goes only to the server's own name.
    #[must_use]
    pub fn servers(&self, given: Option<String>) -> Vec<String> {
        match (given, self) {
            (Some(given), _) => vec![given],
            (None, Self::Token(_)) => vec![SERVERS[0].to_owned()],
            (None, Self::Own(_)) => SERVERS.map(str::to_owned).into(),
        }
    }
}

impl Own {
    fn new(identity: Identity) -> Result<Self, String> {
        // Another server only for trials.
        let server = std::env::var("TP_SERVER_KEY").unwrap_or_else(|_| SERVER_KEY.to_owned());
        Ok(Self {
            id: tp_protocol::sha256_hex(identity.public().as_bytes()),
            identity,
            server: decode_public_key(server.trim()).map_err(|e| e.to_string())?,
        })
    }

    /// This computer's key, a new one the first time.
    ///
    /// # Errors
    /// A key file that cannot be read or written.
    pub fn load_or_create(home: &Path) -> Result<Self, String> {
        let made = Identity::load_or_create(&key_file(home), SystemTime::now());
        Self::new(made.map_err(|e| e.to_string())?.0)
    }

    #[must_use]
    pub fn public_key(&self) -> String {
        self.identity.public_key_base64()
    }

    /// What the computer shows and the owner lets in.
    #[must_use]
    pub fn code(&self) -> String {
        code(&self.identity.public())
    }

    /// # Errors
    /// The system has no randomness.
    pub fn sign(&self, method: &str, path: &str, body: &[u8]) -> Result<Signed, String> {
        let nonce = getrandom::u64().map_err(|e| e.to_string())?;
        let join = if path.contains('?') { '&' } else { '?' };
        let uri = format!("{path}{join}n={nonce:016x}");
        let key = &self.identity.key;
        let (time, sig) = tp_signing::sign(key, method, &uri, SystemTime::now(), body);
        Ok(Signed { uri, time, sig })
    }

    /// Whether the server itself gave this answer to this very request.
    #[must_use]
    pub fn is_answer(
        &self,
        signed: &Signed,
        method: &str,
        signatures: &[&str],
        status: u16,
        body: &[u8],
    ) -> bool {
        tp_signing::verify_response(
            &self.server,
            signatures,
            method,
            &signed.uri,
            &self.id,
            &signed.time,
            &signed.sig,
            status,
            body,
        )
        .is_ok()
    }
}

/// Ten letters and digits of a key's digest. Fifty bits: nobody on the way
/// finds another key with the same code while two people compare them.
#[must_use]
pub fn code(key: &VerifyingKey) -> String {
    let mut of = b"tahtapilot-computer-v1:".to_vec();
    of.extend(key.as_bytes());
    let digest = tp_protocol::sha256_hex(&of);
    let mut bits = u64::from_str_radix(&digest[..13], 16).unwrap_or_default();
    let mut out = String::with_capacity(11);
    for n in 0..10 {
        if n == 5 {
            out.push('-');
        }
        out.push(char::from(
            ALPHABET[usize::try_from(bits % 32).unwrap_or_default()],
        ));
        bits /= 32;
    }
    out
}

/// A code as a person typed it.
#[must_use]
pub fn typed(code: &str) -> String {
    let plain: String = code.chars().filter(char::is_ascii_alphanumeric).collect();
    plain.to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_comes_before_the_own_key() {
        let home = tempfile::tempdir().unwrap();
        let find = |env: Option<&str>| Access::find(env.map(str::to_owned), Some(home.path()));
        assert!(find(None).unwrap().is_none());
        let own = Own::load_or_create(home.path()).unwrap();
        assert_eq!(Own::load_or_create(home.path()).unwrap().id, own.id);
        let Some(Access::Own(found)) = find(None).unwrap() else {
            panic!("no key")
        };
        assert_eq!((&found.id, found.code()), (&own.id, own.code()));
        assert_eq!(Access::Own(found).servers(None).len(), 3);
        fs::write(home.path().join(".tahtapilot/lab-token.txt"), " t ").unwrap();
        assert!(matches!(find(None), Ok(Some(Access::Token(t))) if t == "t"));
        let Ok(Some(token)) = find(Some("env")) else {
            panic!("no token")
        };
        // The token never goes through another entry.
        assert_eq!(token.servers(None), [SERVERS[0]]);
    }

    #[test]
    fn a_broken_key_is_never_replaced() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(folder(home.path())).unwrap();
        fs::write(key_file(home.path()), "{}").unwrap();
        assert!(Own::load_or_create(home.path()).is_err());
        assert!(Access::find(None, Some(home.path())).is_err());
    }

    #[test]
    fn codes_are_easy_to_read_out() {
        let home = tempfile::tempdir().unwrap();
        let code = Own::load_or_create(home.path()).unwrap().code();
        assert_eq!((code.len(), code.find('-')), (11, Some(5)));
        let said = format!(" {} ", code.to_lowercase());
        assert_eq!(typed(&said), code.replace('-', ""));
    }

    #[test]
    fn a_path_is_never_signed_the_same_twice() {
        let home = tempfile::tempdir().unwrap();
        let own = Own::load_or_create(home.path()).unwrap();
        let signed = |path| own.sign("GET", path, b"").unwrap();
        let (a, b) = (signed("/a"), signed("/a?b=1"));
        assert!(a.uri.starts_with("/a?n=") && b.uri.starts_with("/a?b=1&n="));
        assert_ne!(a.sig, signed("/a").sig);
        assert!(!own.is_answer(&a, "GET", &["x"], 200, b""));
    }
}
