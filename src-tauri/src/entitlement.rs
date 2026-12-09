//! The Pro entitlement: the signed note from the licence service that says this PC has Raven
//! Suite Pro, until when, and which features it unlocks. The hub keeps it in
//! `%APPDATA%\Raven Suite\entitlement.json`, and each app reads that file and checks it by the
//! same rules as here. `docs/entitlement.md` is the contract.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The licence service's public key (Ed25519, the raw 32 bytes). The private half signs the
/// entitlements, and only the service holds it.
pub const PUBLIC_KEY: [u8; 32] = [
    0x51, 0x98, 0x72, 0x08, 0xfe, 0x22, 0x04, 0xcf, 0x9e, 0x38, 0xab, 0x04, 0xa2, 0xed, 0xda, 0x24,
    0xd7, 0xe1, 0xdf, 0x63, 0xea, 0x1e, 0x1c, 0x25, 0x4e, 0x83, 0x72, 0x7a, 0x27, 0x28, 0xef, 0xfe,
];

/// The entitlement format this hub reads (the payload's `v`).
pub const VERSION: u64 = 1;
const DAY: u64 = 24 * 60 * 60;

/// The entitlement as the service sends it and as `entitlement.json` holds it: the payload's
/// bytes and their signature, both as base64url without padding. The signature is over exactly
/// those bytes, so nobody ever has to write the JSON out again to check it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sealed {
    pub payload: String,
    pub signature: String,
}

/// The payload: what the service vouches for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entitlement {
    #[serde(default)]
    pub tier: String,
    /// The ids of the Pro features this unlocks (the catalog's `pro[].id`).
    #[serde(default)]
    pub features: Vec<String>,
    /// The PC it was made for: see `device_from_guid`.
    pub device: String,
    /// When the service made it, and when it stops counting (Unix seconds).
    pub issued: u64,
    pub expires: u64,
}

/// Why a sealed entitlement cannot be opened at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not base64url, not JSON, or fields missing.
    Unreadable,
    /// Not signed by the licence service.
    Signature,
    /// A format a newer hub would know.
    Version,
}

/// How an entitlement that opened stands on a PC at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Valid,
    /// Made for another PC.
    OtherDevice,
    Expired,
    /// Made more than a day after what this PC's clock says now: the clock is wrong.
    NotYetValid,
}

/// Checks the signature with `key` and reads the payload. What it says about the device and the
/// dates is for `Entitlement::standing`.
pub fn open(sealed: &Sealed, key: &[u8; 32]) -> Result<Entitlement, Refusal> {
    let payload = URL_SAFE_NO_PAD.decode(&sealed.payload).map_err(|_| Refusal::Unreadable)?;
    let signature = URL_SAFE_NO_PAD.decode(&sealed.signature).map_err(|_| Refusal::Unreadable)?;
    let signature = Signature::from_slice(&signature).map_err(|_| Refusal::Unreadable)?;
    let key = VerifyingKey::from_bytes(key).map_err(|_| Refusal::Signature)?;
    key.verify_strict(&payload, &signature).map_err(|_| Refusal::Signature)?;

    let json: Value = serde_json::from_slice(&payload).map_err(|_| Refusal::Unreadable)?;
    if json.get("v").and_then(Value::as_u64) != Some(VERSION) {
        return Err(Refusal::Version);
    }
    serde_json::from_value(json).map_err(|_| Refusal::Unreadable)
}

impl Entitlement {
    /// The contract's checks after the signature: this PC, not expired, and not made more than
    /// a day in the future.
    pub fn standing(&self, device: &str, now: u64) -> Standing {
        if self.device != device {
            Standing::OtherDevice
        } else if self.expires <= now {
            Standing::Expired
        } else if self.issued > now + DAY {
            Standing::NotYetValid
        } else {
            Standing::Valid
        }
    }

    pub fn unlocks(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }
}

/// The device ID for a Windows machine GUID: the first 16 bytes, as lowercase hex, of SHA-256
/// over `raven-suite-device:` followed by the GUID in lowercase.
pub fn device_from_guid(machine_guid: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"raven-suite-device:");
    hasher.update(machine_guid.to_ascii_lowercase().as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

/// This PC's device ID, or `None` if Windows does not give its machine GUID.
pub fn device_id() -> Option<String> {
    crate::win::machine_guid().map(|guid| device_from_guid(&guid))
}

#[cfg(test)]
pub mod testing {
    //! Entitlements signed with a key pair of the tests' own.
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    pub const DEVICE: &str = "0123456789abcdef0123456789abcdef";

    pub fn signing_key() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    pub fn public_key() -> [u8; 32] {
        signing_key().verifying_key().to_bytes()
    }

    /// Signs any payload text the way the service does.
    pub fn seal(payload: &str) -> Sealed {
        let signature = signing_key().sign(payload.as_bytes());
        Sealed {
            payload: URL_SAFE_NO_PAD.encode(payload),
            signature: URL_SAFE_NO_PAD.encode(signature.to_bytes()),
        }
    }

    /// An entitlement as the service makes it: for 30 days from `issued`.
    pub fn sealed_for(device: &str, issued: u64) -> Sealed {
        seal(&format!(
            r#"{{"v":1,"tier":"pro","features":["project.upscaling","project.frame-generation","read.catalogs"],"device":"{device}","issued":{issued},"expires":{}}}"#,
            issued + 30 * DAY
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    const NOW: u64 = 1_796_817_600;

    #[test]
    fn the_built_in_key_is_the_documented_one() {
        let doc = include_str!("../../docs/entitlement.md");
        assert!(doc.contains(&hex::encode(PUBLIC_KEY)), "docs/entitlement.md names another key (hex)");
        assert!(
            doc.contains(&URL_SAFE_NO_PAD.encode(PUBLIC_KEY)),
            "docs/entitlement.md names another key (base64url)"
        );
        assert!(VerifyingKey::from_bytes(&PUBLIC_KEY).is_ok());
        assert_ne!(PUBLIC_KEY, public_key(), "the tests sign with a key of their own");
    }

    #[test]
    fn device_ids() {
        // The example in docs/entitlement.md.
        let id = device_from_guid("6F9619FF-8B86-D011-B42D-00C04FC964FF");
        assert_eq!(id, "92d26586c9f8f9c5341f81bee32914f6", "update docs/entitlement.md too");
        assert_eq!(device_from_guid("6f9619ff-8b86-d011-b42d-00c04fc964ff"), id);
        assert_ne!(device_from_guid("6f9619ff-8b86-d011-b42d-00c04fc964fe"), id);
        assert!(include_str!("../../docs/entitlement.md").contains(&id));
    }

    /// docs/entitlement.md gives the apps' developers an entitlement to test their readers
    /// with, signed with the tests' key. It has to be what this code makes and accepts.
    #[test]
    fn the_documented_sample_is_right() {
        let doc = include_str!("../../docs/entitlement.md");
        let device = device_from_guid("6F9619FF-8B86-D011-B42D-00C04FC964FF");
        let sample = sealed_for(&device, NOW);
        assert!(doc.contains(&format!("\"payload\": \"{}\"", sample.payload)), "the sample's payload");
        assert!(doc.contains(&format!("\"signature\": \"{}\"", sample.signature)), "the sample's signature");
        assert!(doc.contains(&hex::encode(public_key())), "the test key (hex)");
        assert!(doc.contains(&URL_SAFE_NO_PAD.encode(public_key())), "the test key (base64url)");

        let e = open(&sample, &public_key()).unwrap();
        assert_eq!((e.issued, e.expires), (1_796_817_600, 1_799_409_600));
        assert_eq!(e.standing(&device, 1_796_817_600), Standing::Valid);
        assert_eq!(e.standing(&device, 1_799_409_599), Standing::Valid);
        assert_eq!(e.standing(&device, 1_799_409_600), Standing::Expired);
        assert_eq!(e.standing(&device, 1_796_731_200), Standing::Valid);
        assert_eq!(e.standing(&device, 1_796_731_199), Standing::NotYetValid);
        assert_eq!(open(&sample, &PUBLIC_KEY), Err(Refusal::Signature));
    }

    #[test]
    fn this_pc_has_a_device_id() {
        let id = device_id().expect("Windows gives the machine GUID");
        assert_eq!(id.len(), 32);
        assert!(id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)), "{id}");
        assert_eq!(device_id().as_deref(), Some(id.as_str()));
    }

    #[test]
    fn opens_what_the_service_signed() {
        let e = open(&sealed_for(DEVICE, NOW), &public_key()).unwrap();
        assert_eq!(e.tier, "pro");
        assert_eq!(e.device, DEVICE);
        assert_eq!((e.issued, e.expires), (NOW, NOW + 30 * DAY));
        assert!(e.unlocks("read.catalogs") && e.unlocks("project.upscaling"));
        assert!(!e.unlocks("read") && !e.unlocks("connect.anything"));
        assert_eq!(e.standing(DEVICE, NOW), Standing::Valid);
    }

    #[test]
    fn a_changed_byte_or_another_key_is_refused() {
        let sealed = sealed_for(DEVICE, NOW);
        assert_eq!(open(&sealed, &PUBLIC_KEY), Err(Refusal::Signature), "signed with another key");

        // One byte of the payload: a later expiry.
        let mut payload = URL_SAFE_NO_PAD.decode(&sealed.payload).unwrap();
        let last_digit = payload.len() - 2;
        payload[last_digit] ^= 1;
        let forged = Sealed { payload: URL_SAFE_NO_PAD.encode(&payload), ..sealed.clone() };
        assert_eq!(open(&forged, &public_key()), Err(Refusal::Signature));

        // One byte of the signature.
        let mut signature = URL_SAFE_NO_PAD.decode(&sealed.signature).unwrap();
        signature[10] ^= 1;
        let forged = Sealed { signature: URL_SAFE_NO_PAD.encode(&signature), ..sealed.clone() };
        assert_eq!(open(&forged, &public_key()), Err(Refusal::Signature));

        // The payload of one entitlement with the signature of another.
        let other = sealed_for(DEVICE, NOW + 1);
        let mixed = Sealed { payload: other.payload, signature: sealed.signature.clone() };
        assert_eq!(open(&mixed, &public_key()), Err(Refusal::Signature));
    }

    #[test]
    fn unreadable_entitlements_are_refused() {
        let good = sealed_for(DEVICE, NOW);
        let with = |payload: &str, signature: &str| Sealed { payload: payload.into(), signature: signature.into() };
        assert_eq!(open(&with("not base64!", &good.signature), &public_key()), Err(Refusal::Unreadable));
        assert_eq!(open(&with(&good.payload, "AAAA"), &public_key()), Err(Refusal::Unreadable));
        // Padding is not part of the format.
        assert_eq!(
            open(&with(&good.payload, &format!("{}==", good.signature)), &public_key()),
            Err(Refusal::Unreadable)
        );
        // Signed by the service, but not an entitlement this hub can read.
        assert_eq!(open(&seal("not json"), &public_key()), Err(Refusal::Unreadable));
        assert_eq!(open(&seal(r#"{"v":1,"device":"x"}"#), &public_key()), Err(Refusal::Unreadable));
        assert_eq!(
            open(&seal(r#"{"v":1,"device":"x","issued":-5,"expires":10}"#), &public_key()),
            Err(Refusal::Unreadable)
        );
    }

    #[test]
    fn another_version_is_refused() {
        for payload in [
            r#"{"v":2,"tier":"pro","features":[],"device":"x","issued":1,"expires":2}"#,
            r#"{"tier":"pro","features":[],"device":"x","issued":1,"expires":2}"#,
            r#"{"v":"1","tier":"pro","features":[],"device":"x","issued":1,"expires":2}"#,
        ] {
            assert_eq!(open(&seal(payload), &public_key()), Err(Refusal::Version), "{payload}");
        }
    }

    #[test]
    fn standing_follows_the_device_and_the_dates() {
        let e = open(&sealed_for(DEVICE, NOW), &public_key()).unwrap();
        assert_eq!(e.standing("ffffffffffffffffffffffffffffffff", NOW), Standing::OtherDevice);
        // Good from the moment it is made until just before it expires.
        assert_eq!(e.standing(DEVICE, NOW + 30 * DAY - 1), Standing::Valid);
        assert_eq!(e.standing(DEVICE, NOW + 30 * DAY), Standing::Expired);
        assert_eq!(e.standing(DEVICE, NOW + 400 * DAY), Standing::Expired);
        // A PC whose clock is a little behind the service's is fine; more than a day is not.
        assert_eq!(e.standing(DEVICE, NOW - DAY), Standing::Valid);
        assert_eq!(e.standing(DEVICE, NOW - DAY - 1), Standing::NotYetValid);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let payload = format!(
            r#"{{"v":1,"tier":"pro","features":["read.catalogs"],"device":"{DEVICE}","issued":{NOW},"expires":{},"seats":3}}"#,
            NOW + DAY
        );
        let e = open(&seal(&payload), &public_key()).unwrap();
        assert_eq!(e.features, ["read.catalogs"]);
    }
}
