//! Board enrolment HTTP contract (`contracts/schema/enrollment.schema.json`,
//! Go: `internal/protocol/enrollment.go`).

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Map, Value};

use crate::Invalid;

pub const MAX_ENROLLMENT_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollmentRequest {
    pub activation_code: String,
    pub public_key: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollmentResponse {
    pub board_id: String,
    pub server_public_key: String,
}

impl EnrollmentRequest {
    /// The request body exactly as the server expects it.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "activationCode": self.activation_code,
            "publicKey": self.public_key,
            "name": self.name,
        })
        .to_string()
    }
}

/// # Errors
/// [`Invalid`] when the body is not exactly the request object.
pub fn decode_enrollment_request(data: &[u8]) -> Result<EnrollmentRequest, Invalid> {
    let mut f = fields(data, &["activationCode", "publicKey", "name"])?;
    let (code, key, name) = (f.remove(0), f.remove(0), f.remove(0));
    if code.chars().count() > 256 || name.chars().count() > 128 || !enrollment_key(&key) {
        return Err(Invalid::new("invalid enrollment request"));
    }
    Ok(EnrollmentRequest {
        activation_code: code,
        public_key: key,
        name,
    })
}

/// # Errors
/// [`Invalid`] when the body is not exactly the response object.
pub fn decode_enrollment_response(data: &[u8]) -> Result<EnrollmentResponse, Invalid> {
    let mut f = fields(data, &["boardId", "serverPublicKey"])?;
    let (id, key) = (f.remove(0), f.remove(0));
    let lower_hex = id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !lower_hex || !enrollment_key(&key) {
        return Err(Invalid::new("invalid enrollment response"));
    }
    Ok(EnrollmentResponse {
        board_id: id,
        server_public_key: key,
    })
}

/// A 32-byte key in canonical unpadded base64url.
fn enrollment_key(value: &str) -> bool {
    URL_SAFE_NO_PAD
        .decode(value)
        .is_ok_and(|key| key.len() == 32 && URL_SAFE_NO_PAD.encode(&key) == value)
}

/// Exactly `keys`, each a non-empty string (Go: `enrollmentFields`).
fn fields(data: &[u8], keys: &[&str]) -> Result<Vec<String>, Invalid> {
    if data.len() > MAX_ENROLLMENT_BYTES {
        return Err(Invalid::new("enrollment too large"));
    }
    let object: Map<String, Value> =
        serde_json::from_slice(data).map_err(|_| Invalid::new("invalid enrollment JSON"))?;
    if object.len() != keys.len() {
        return Err(Invalid::new("enrollment fields"));
    }
    keys.iter()
        .map(|key| match object.get(*key) {
            Some(Value::String(s)) if !s.is_empty() => Ok(s.clone()),
            _ => Err(Invalid::new(format!("enrollment field {key}"))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_enrollment_fixtures() {
        let path = crate::contracts_dir().join("fixtures/enrollment.json");
        let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_ne!(cases.len(), 0);
        for case in cases {
            let body = serde_json::to_vec(&case["value"]).unwrap();
            let valid = match case["kind"].as_str().unwrap() {
                "request" => decode_enrollment_request(&body).is_ok(),
                "response" => decode_enrollment_response(&body).is_ok(),
                other => panic!("unknown kind {other}"),
            };
            assert_eq!(valid, case["valid"].as_bool().unwrap(), "{}", case["name"]);
        }
    }

    #[test]
    fn request_round_trips() {
        let req = EnrollmentRequest {
            activation_code: "fixture-only-code".into(),
            public_key: "A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg".into(),
            name: "Akıllı Tahta".into(),
        };
        assert_eq!(decode_enrollment_request(req.to_json().as_bytes()), Ok(req));
    }

    #[test]
    fn limits_count_characters_and_reject_uppercase_ids() {
        let key = "A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg";
        let name = "ş".repeat(128);
        let ok = format!(r#"{{"activationCode":"c","publicKey":"{key}","name":"{name}"}}"#);
        assert!(decode_enrollment_request(ok.as_bytes()).is_ok());
        let long = format!(r#"{{"activationCode":"c","publicKey":"{key}","name":"{name}ş"}}"#);
        assert!(decode_enrollment_request(long.as_bytes()).is_err());
        let upper = format!(
            r#"{{"boardId":"{}","serverPublicKey":"{key}"}}"#,
            "A".repeat(64)
        );
        assert!(decode_enrollment_response(upper.as_bytes()).is_err());
        let big = vec![b' '; MAX_ENROLLMENT_BYTES + 1];
        assert!(decode_enrollment_request(&big).is_err());
    }
}
