mod mlkem;
mod secp256k1;
const PUBLIC_KEY_MLKEM: &str = "DOTENV-PUBLIC-KEY-3-MLKEM768-";
const PRIVATE_KEY_MLKEM: &str = "DOTENV-PRIVATE-KEY-3-MLKEM768-";

use crate::{Error, Keypair};

pub const ENCRYPTED_PREFIX: &str = "encrypted:";
const PRIVATE_KEY_V3: &str = "DOTENV-PRIVATE-KEY-3-SECP256K1-";
const PUBLIC_KEY_V3: &str = "DOTENV-PUBLIC-KEY-3-SECP256K1-";
const CIPHERTEXT_PREFIX: &str = "DOTENV-CIPHERTEXT-";
const CIPHERTEXT_MLKEM_V3: &str = "DOTENV-CIPHERTEXT-3-MLKEM768-AES256GCM-";
const CIPHERTEXT_V3: &str = "DOTENV-CIPHERTEXT-3-SECP256K1-AES256GCM-";
const KID_LEN: usize = 10;

enum Ciphertext<'a> {
    Classic(&'a str),
    Versioned(&'a str),
}

impl<'a> Ciphertext<'a> {
    fn recognize(value: &'a str) -> Option<Self> {
        // Recognition includes malformed ciphertext so callers never treat it as plaintext.
        if let Some(payload) = value.strip_prefix(ENCRYPTED_PREFIX) {
            Some(Self::Classic(payload))
        } else {
            value
                .starts_with(CIPHERTEXT_PREFIX)
                .then_some(Self::Versioned(value))
        }
    }
}

pub fn encrypted(value: &str) -> bool {
    Ciphertext::recognize(value).is_some()
}

/// Return the hex portion of a Classic or 3.0 public key with a supported encoding.
pub fn public_key_hex(public: &str) -> Option<&str> {
    let public = public_key_metadata(public).0;
    let hex = public.strip_prefix(PUBLIC_KEY_V3).unwrap_or(public);
    (matches!(
        (hex.len(), hex.get(..2)),
        (66, Some("02" | "03")) | (130, Some("04"))
    ) && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
    .then_some(hex)
}

/// Return the hex portion of a Classic or 3.0 private key.
pub fn private_key_hex(private: &str) -> Option<&str> {
    let hex = private.strip_prefix(PRIVATE_KEY_V3).unwrap_or(private);
    (hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(hex)
}

/// Compare full key identities independently of classic/v3 encoding and custody metadata.
pub fn public_keys_match(left: &str, right: &str) -> bool {
    if public_key_algorithm(left) == Some("mlkem768")
        && public_key_algorithm(right) == Some("mlkem768")
    {
        return public_key_metadata(left).0 == public_key_metadata(right).0;
    }
    match (public_key_hex(left), public_key_hex(right)) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        _ => false,
    }
}

/// Encode an existing compressed key as v3 without changing its identity or custody metadata.
pub fn public_key_to_v3(public: &str) -> Result<String, Error> {
    let hex = public_key_hex(public)
        .filter(|hex| hex.len() == 66)
        .ok_or_else(|| {
            Error::new(
                "INVALID_PUBLIC_KEY",
                "format 3 requires a compressed public key",
            )
        })?;
    secp256k1::validate_public(hex)?;
    let core = public_key_metadata(public).0;
    Ok(format!(
        "{PUBLIC_KEY_V3}{}{suffix}",
        hex.to_ascii_lowercase(),
        suffix = &public[core.len()..]
    ))
}

/// Restore the classic public-key representation, omitting v3 custody metadata.
pub fn public_key_to_classic(public: &str) -> Result<String, Error> {
    let hex = public_key_hex(public)
        .ok_or_else(|| Error::new("INVALID_PUBLIC_KEY", "invalid public key"))?;
    secp256k1::validate_public(hex)?;
    Ok(hex.to_ascii_lowercase())
}

/// Restore a classic ciphertext envelope without changing the encrypted payload.
pub fn ciphertext_to_classic(public: &str, value: &str) -> Result<String, Error> {
    if let Some(Ciphertext::Classic(payload)) = Ciphertext::recognize(value) {
        public_key_to_classic(public)?;
        secp256k1::validate_payload(payload)?;
        return Ok(value.to_owned());
    }
    let versioned = ciphertext_to_v3(public, value)?;
    let (_, payload) = versioned
        .strip_prefix(CIPHERTEXT_V3)
        .and_then(|value| value.split_once('-'))
        .expect("validated v3 ciphertext");
    Ok(format!("{ENCRYPTED_PREFIX}{payload}"))
}

/// Rewrap an existing ECIES payload as v3 without decrypting or accessing a private key.
/// This validates the envelope structure, not the payload's authentication tag.
pub fn ciphertext_to_v3(public: &str, value: &str) -> Result<String, Error> {
    let public = public_key_to_v3(public)?;
    let hex = public_key_hex(&public).expect("validated public key");
    let kid = &hex[..KID_LEN];
    let invalid = || {
        Error::new(
            "INVALID_CIPHERTEXT",
            "could not migrate malformed or mismatched ciphertext",
        )
    };
    let payload = match Ciphertext::recognize(value) {
        Some(Ciphertext::Classic(payload)) => payload,
        Some(Ciphertext::Versioned(value)) => {
            let (existing_kid, payload) = value
                .strip_prefix(CIPHERTEXT_V3)
                .and_then(|value| value.split_once('-'))
                .ok_or_else(invalid)?;
            if !existing_kid.eq_ignore_ascii_case(kid) {
                return Err(invalid());
            }
            secp256k1::validate_payload(payload)?;
            return Ok(value.to_owned());
        }
        None => return Err(invalid()),
    };
    secp256k1::validate_payload(payload)?;
    Ok(format!("{CIPHERTEXT_V3}{kid}-{payload}"))
}

pub fn derive(private_key: &str) -> Result<String, Error> {
    if let Some(seed) = private_key.strip_prefix(PRIVATE_KEY_MLKEM) {
        return mlkem::derive(seed);
    }
    match private_key.strip_prefix(PRIVATE_KEY_V3) {
        Some(hex) => Ok(format!("{PUBLIC_KEY_V3}{}", secp256k1::derive(hex)?)),
        None => secp256k1::derive(private_key),
    }
}

pub fn keypair(private_key: Option<&str>) -> Result<Keypair, Error> {
    if let Some(private_key) = private_key {
        return Ok(Keypair {
            private_key: private_key.to_owned(),
            public_key: derive(private_key)?,
        });
    }

    loop {
        let bytes: [u8; 32] = rand::random();
        let hex = hex::encode(bytes);
        if let Ok(public) = secp256k1::derive(&hex) {
            return Ok(Keypair {
                private_key: format!("{PRIVATE_KEY_V3}{hex}"),
                public_key: format!("{PUBLIC_KEY_V3}{public}"),
            });
        }
    }
}

pub fn encrypt(public_key: &str, value: &str) -> Result<String, Error> {
    let public_key = public_key_metadata(public_key).0;
    if let Some(encoded) = public_key.strip_prefix(PUBLIC_KEY_MLKEM) {
        return mlkem::encrypt(encoded, value);
    }
    if let Some(hex) = public_key.strip_prefix(PUBLIC_KEY_V3) {
        // V3 uses compressed keys so the KID is the same when derived from the private key.
        let kid = public_key_hex(public_key)
            .filter(|hex| hex.len() == 66)
            .map(|hex| &hex[..KID_LEN])
            .ok_or_else(|| {
                Error::new("INVALID_PUBLIC_KEY", "could not encrypt using public key")
            })?;
        let payload = secp256k1::encrypt(hex, value)?;
        return Ok(format!("{CIPHERTEXT_V3}{kid}-{payload}"));
    }
    let payload = secp256k1::encrypt(public_key, value)?;
    Ok(format!("{ENCRYPTED_PREFIX}{payload}"))
}

pub fn decrypt(private_key: &str, value: &str) -> Result<String, Error> {
    let Some(ciphertext) = Ciphertext::recognize(value) else {
        return Ok(value.to_owned());
    };
    if private_key.is_empty() {
        return Err(Error::new(
            "MISSING_PRIVATE_KEY",
            "could not decrypt because private key is missing",
        ));
    }

    match ciphertext {
        Ciphertext::Classic(payload) => secp256k1::decrypt(
            private_key_hex(private_key).ok_or_else(|| {
                Error::new("INVALID_PRIVATE_KEY", "could not decrypt using private key")
            })?,
            payload,
        ),
        Ciphertext::Versioned(value) => decrypt_v3(private_key, value),
    }
}

fn decrypt_v3(private_key: &str, value: &str) -> Result<String, Error> {
    if let Some(encoded) = value.strip_prefix(CIPHERTEXT_MLKEM_V3) {
        return mlkem::decrypt(private_key, encoded);
    }
    let (kid, payload) = value
        .strip_prefix(CIPHERTEXT_V3)
        .and_then(|value| value.split_once('-'))
        .filter(|(kid, _)| kid.len() == KID_LEN && kid.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| Error::new("DECRYPTION_FAILED", "could not decrypt value"))?;
    let invalid_key = || Error::new("INVALID_PRIVATE_KEY", "could not decrypt using private key");
    let hex = private_key_hex(private_key).ok_or_else(invalid_key)?;
    let public = secp256k1::derive(hex).map_err(|_| invalid_key())?;
    if !public[..KID_LEN].eq_ignore_ascii_case(kid) {
        return Err(Error::new(
            "WRONG_PRIVATE_KEY",
            "could not decrypt using private key",
        ));
    }
    secp256k1::decrypt(hex, payload)
}

/// Split a 3.0 public key into its cryptographic identity and optional custody hint.
pub fn public_key_metadata(public: &str) -> (&str, Option<&str>) {
    if public.starts_with(PUBLIC_KEY_V3) || public.starts_with(PUBLIC_KEY_MLKEM) {
        if let Some((core, query)) = public.split_once('?') {
            let custody = query
                .split('&')
                .find_map(|field| field.strip_prefix("custody="));
            return (core, custody);
        }
    }
    (public, None)
}

/// Identify a supported public-key encoding without selecting a cryptographic backend.
pub fn public_key_algorithm(public: &str) -> Option<&'static str> {
    let public = public_key_metadata(public).0;
    if let Some(encoded) = public.strip_prefix(PUBLIC_KEY_MLKEM) {
        return mlkem::public_key_bytes(encoded).map(|_| "mlkem768");
    }
    public_key_hex(public).map(|_| "secp256k1")
}

pub fn keypair_for_algorithm(algorithm: &str) -> Result<Keypair, Error> {
    match algorithm {
        "secp256k1" => keypair(None),
        "mlkem768" => mlkem::keypair(),
        _ => Err(Error::new(
            "UNSUPPORTED_ALGORITHM",
            "unsupported encryption algorithm",
        )),
    }
}

/// Select an encryption algorithm and reject a conflicting recipient key.
/// When neither is provided, preserve secp256k1 as the default.
pub fn encryption_algorithm(
    public: Option<&str>,
    requested: Option<&str>,
) -> Result<&'static str, Error> {
    let requested = requested
        .map(|name| match name {
            "secp256k1" => Ok("secp256k1"),
            "mlkem768" => Ok("mlkem768"),
            _ => Err(Error::new(
                "UNSUPPORTED_ALGORITHM",
                "unsupported encryption algorithm",
            )),
        })
        .transpose()?;
    let existing = public
        .map(|key| {
            public_key_algorithm(key)
                .ok_or_else(|| Error::new("INVALID_PUBLIC_KEY", "invalid encryption public key"))
        })
        .transpose()?;
    if existing
        .zip(requested)
        .is_some_and(|(key, selected)| key != selected)
    {
        return Err(Error::new("ALGORITHM_MISMATCH", "requested algorithm does not match the public key; changing algorithms requires decryption and re-encryption"));
    }
    Ok(existing.or(requested).unwrap_or("secp256k1"))
}
