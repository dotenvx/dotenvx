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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn envelopes_round_trip_through_upstream_library() {
        let pair = keypair().unwrap();
        assert_eq!(crate::derive(&pair.private_key).unwrap(), pair.public_key);
        assert!(crate::public_keys_match(
            &pair.public_key,
            &format!("{}?custody=.env.keys", pair.public_key)
        ));
        let mut different = pair.public_key.clone().into_bytes();
        let pos = PUBLIC_KEY_MLKEM.len();
        different[pos] = if different[pos] == b'A' { b'B' } else { b'A' };
        assert!(!crate::public_keys_match(
            &pair.public_key,
            &String::from_utf8(different).unwrap()
        ));
        let seed = BASE64
            .decode(pair.private_key.strip_prefix(PRIVATE_KEY_MLKEM).unwrap())
            .unwrap();
        assert_eq!(seed.len(), 64);
        let public = pair.public_key.strip_prefix(PUBLIC_KEY_MLKEM).unwrap();
        assert_eq!(BASE64.decode(public).unwrap().len(), 1184);
        let first = encrypt(public, "World").unwrap();
        assert_eq!(crate::decrypt(&pair.private_key, &first).unwrap(), "World");
        let other = keypair().unwrap();
        assert!(crate::decrypt(&other.private_key, &first).is_err());
        let wrong_kind = crate::keypair(None).unwrap();
        assert!(crate::decrypt(&wrong_kind.private_key, &first).is_err());
        let mut altered_kid = first.clone().into_bytes();
        let kid_start = CIPHERTEXT_MLKEM_V3.len();
        let index = (kid_start..kid_start + KID_LEN)
            .find(|i| altered_kid[*i].is_ascii_alphabetic())
            .unwrap_or(kid_start);
        altered_kid[index] = if altered_kid[index].is_ascii_uppercase() {
            altered_kid[index].to_ascii_lowercase()
        } else {
            altered_kid[index].to_ascii_uppercase()
        };
        if altered_kid[index] == first.as_bytes()[index] {
            altered_kid[index] = b'A';
        }
        assert!(
            crate::decrypt(&pair.private_key, &String::from_utf8(altered_kid).unwrap()).is_err()
        );
        assert!(crate::decrypt(&pair.private_key, "DOTENV-CIPHERTEXT-3-UNKNOWN-invalid").is_err());
        assert!(crate::decrypt(
            &pair.private_key,
            &format!("{CIPHERTEXT_MLKEM_V3}short-AAAA")
        )
        .is_err());
        assert_eq!(
            crate::encryption_algorithm(Some(&pair.public_key), None).unwrap(),
            "mlkem768"
        );
        assert_eq!(
            crate::encryption_algorithm(Some(&pair.public_key), Some("secp256k1"))
                .unwrap_err()
                .code(),
            "ALGORITHM_MISMATCH"
        );
        assert_ne!(first, encrypt(public, "World").unwrap());
        let prefix = format!("DOTENV-CIPHERTEXT-3-MLKEM768-AES256GCM-{}-", &public[..10]);
        let raw = BASE64.decode(first.strip_prefix(&prefix).unwrap()).unwrap();
        assert_eq!(raw.len(), 1125);
        assert_eq!(
            ecies_post_quantum::decrypt_with_config(&seed, &raw, &config()).unwrap(),
            b"World"
        );
        let mut damaged = raw;
        damaged[1124] ^= 1;
        assert!(ecies_post_quantum::decrypt_with_config(&seed, &damaged, &config()).is_err());
        assert!(encrypt("invalid", "World").is_err());
        assert!(derive(&BASE64.encode([0u8; 63])).is_err());
    }
}
