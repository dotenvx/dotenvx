use crate::Error;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use ecies::{PublicKey, SecretKey};

pub(super) fn validate_public(public: &str) -> Result<(), Error> {
    let bytes =
        hex::decode(public).map_err(|_| Error::new("INVALID_PUBLIC_KEY", "invalid public key"))?;
    PublicKey::parse_slice(&bytes, None)
        .map(|_| ())
        .map_err(|_| Error::new("INVALID_PUBLIC_KEY", "invalid public key"))
}

pub(super) fn validate_payload(payload: &str) -> Result<(), Error> {
    let invalid = || {
        Error::new(
            "INVALID_CIPHERTEXT",
            "could not migrate malformed ciphertext",
        )
    };
    let bytes = BASE64.decode(payload).map_err(|_| invalid())?;
    let key_size = ecies::config::get_ephemeral_key_size();
    if bytes.len() < key_size + ecies::consts::NONCE_TAG_LENGTH {
        return Err(invalid());
    }
    PublicKey::parse_slice(&bytes[..key_size], None)
        .map(|_| ())
        .map_err(|_| invalid())
}

pub(super) fn derive(private_key_hex: &str) -> Result<String, Error> {
    let bytes = hex::decode(private_key_hex)
        .map_err(|_| Error::new("INVALID_PRIVATE_KEY", "could not derive public key"))?;
    let secret = SecretKey::parse_slice(&bytes)
        .map_err(|_| Error::new("INVALID_PRIVATE_KEY", "could not derive public key"))?;
    let public = PublicKey::from_secret_key(&secret);
    Ok(hex::encode(public.serialize_compressed()))
}

pub(super) fn encrypt(public_key_hex: &str, value: &str) -> Result<String, Error> {
    let public = hex::decode(public_key_hex)
        .map_err(|_| Error::new("INVALID_PUBLIC_KEY", "could not encrypt using public key"))?;
    let ciphertext = ecies::encrypt(&public, value.as_bytes())
        .map_err(|_| Error::new("ENCRYPTION_FAILED", "could not encrypt value"))?;
    Ok(BASE64.encode(ciphertext))
}

pub(super) fn decrypt(private_key_hex: &str, payload: &str) -> Result<String, Error> {
    let private = hex::decode(private_key_hex)
        .map_err(|_| Error::new("INVALID_PRIVATE_KEY", "could not decrypt using private key"))?;
    SecretKey::parse_slice(&private)
        .map_err(|_| Error::new("INVALID_PRIVATE_KEY", "could not decrypt using private key"))?;
    let payload = BASE64
        .decode(payload)
        .map_err(|_| Error::new("DECRYPTION_FAILED", "could not decrypt value"))?;
    let plaintext = ecies::decrypt(&private, &payload)
        .map_err(|_| Error::new("WRONG_PRIVATE_KEY", "could not decrypt using private key"))?;
    String::from_utf8(plaintext)
        .map_err(|_| Error::new("DECRYPTION_FAILED", "could not decrypt value"))
}
