use super::{CIPHERTEXT_MLKEM_V3, KID_LEN, PRIVATE_KEY_MLKEM, PUBLIC_KEY_MLKEM};
use crate::{Error, Keypair};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use ecies_post_quantum::{
    config::{AsymmetricAlgorithm, Config, NonceLength, SymmetricAlgorithm},
    decrypt_with_config, encrypt_with_config,
    utils::{generate_seed, keypair_from_seed},
    PublicKey, SecretKey,
};
use zeroize::Zeroizing;

fn config() -> Config {
    Config {
        asymmetric_algorithm: AsymmetricAlgorithm::MlKem768,
        symmetric_algorithm: SymmetricAlgorithm::Aes256Gcm,
        symmetric_nonce_length: NonceLength::Sixteen,
    }
}

pub(super) fn keypair() -> Result<Keypair, Error> {
    let seed = generate_seed()
        .map_err(|_| Error::new("KEY_GENERATION_FAILED", "could not generate ML-KEM seed"))?;
    let (_, public) = keypair_from_seed(AsymmetricAlgorithm::MlKem768, seed.as_bytes());
    Ok(Keypair {
        private_key: format!("{PRIVATE_KEY_MLKEM}{}", BASE64.encode(seed.as_bytes())),
        public_key: format!("{PUBLIC_KEY_MLKEM}{}", BASE64.encode(public.as_bytes())),
    })
}

pub(super) fn derive(encoded: &str) -> Result<String, Error> {
    let (_, public) = expand_seed(encoded)?;
    Ok(format!(
        "{PUBLIC_KEY_MLKEM}{}",
        BASE64.encode(public.as_bytes())
    ))
}

pub(super) fn encrypt(encoded: &str, value: &str) -> Result<String, Error> {
    let invalid = || Error::new("INVALID_PUBLIC_KEY", "invalid ML-KEM public key");
    let bytes = public_key_bytes(encoded).ok_or_else(invalid)?;
    // Preserve the library wire format and empty-AAD behavior. Envelope AAD is not specified yet.
    let payload = encrypt_with_config(&bytes, value.as_bytes(), &config()).map_err(|_| {
        Error::new(
            "ENCRYPTION_FAILED",
            "could not encrypt using ML-KEM public key",
        )
    })?;
    Ok(format!(
        "{CIPHERTEXT_MLKEM_V3}{}-{}",
        &encoded[..KID_LEN],
        BASE64.encode(payload)
    ))
}

pub(super) fn public_key_bytes(encoded: &str) -> Option<Vec<u8>> {
    let bytes = BASE64.decode(encoded).ok()?;
    (bytes.len() == 1184 && BASE64.encode(&bytes) == encoded).then_some(bytes)
}

fn expand_seed(encoded: &str) -> Result<(SecretKey, PublicKey), Error> {
    let invalid = || Error::new("INVALID_PRIVATE_KEY", "invalid ML-KEM seed");
    let bytes = Zeroizing::new(BASE64.decode(encoded).map_err(|_| invalid())?);
    if bytes.len() != 64 || Zeroizing::new(BASE64.encode(bytes.as_slice())).as_str() != encoded {
        return Err(invalid());
    }
    let seed = bytes.as_slice().try_into().expect("validated seed length");
    Ok(keypair_from_seed(AsymmetricAlgorithm::MlKem768, seed))
}

pub(super) fn decrypt(private: &str, encoded: &str) -> Result<String, Error> {
    let invalid = || Error::new("DECRYPTION_FAILED", "could not decrypt value");
    let (kid, payload) = encoded
        .split_once('-')
        .filter(|(kid, _)| {
            kid.len() == KID_LEN
                && kid
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
        })
        .ok_or_else(invalid)?;
    let encoded_seed = private
        .strip_prefix(PRIVATE_KEY_MLKEM)
        .ok_or_else(|| Error::new("INVALID_PRIVATE_KEY", "expected an ML-KEM private key"))?;
    let (secret, public) = expand_seed(encoded_seed)?;
    // Base64 identities are case-sensitive, unlike the secp256k1 hex envelope.
    if &BASE64.encode(public.as_bytes())[..KID_LEN] != kid {
        return Err(Error::new(
            "WRONG_PRIVATE_KEY",
            "could not decrypt using private key",
        ));
    }
    let bytes = BASE64.decode(payload).map_err(|_| invalid())?;
    if bytes.len() < 1120 || BASE64.encode(&bytes) != payload {
        return Err(invalid());
    }
    let plaintext = decrypt_with_config(secret.as_bytes(), &bytes, &config())
        .map_err(|_| Error::new("WRONG_PRIVATE_KEY", "could not decrypt using private key"))?;
    String::from_utf8(plaintext).map_err(|_| invalid())
}
