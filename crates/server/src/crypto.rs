//! Случайные токены, хеши и PKCE.

use aes_gcm::{
    Aes256Gcm, KeyInit,
    aead::{Aead, Payload},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub fn b64(data: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

pub fn b64_decode(data: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(data.trim_end_matches('=')).ok()
}

/// Случайные байты из системного генератора. Его отказ — поломка окружения: запрос получит 500.
pub fn random_bytes<const N: usize>() -> Result<[u8; N], getrandom::Error> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf)?;
    Ok(buf)
}

/// 256 бит в base64url: коды, state, nonce, verifier и токены сессий.
pub fn random_token() -> Result<String, getrandom::Error> {
    Ok(b64(random_bytes::<32>()?))
}

pub fn sha256(data: impl AsRef<[u8]>) -> [u8; 32] {
    Sha256::digest(data.as_ref()).into()
}

/// PKCE S256: base64url(sha256(verifier)).
pub fn pkce_challenge(verifier: &str) -> String {
    b64(sha256(verifier))
}

/// verifier и challenge по RFC 7636: 43–128 символов из unreserved.
pub fn valid_pkce(value: &str) -> bool {
    (43..=128).contains(&value.len())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~'))
}

/// Сравнение секретов за постоянное время. Хеши выравнивают длину, поэтому не утекает и она.
pub fn secrets_match(a: &str, b: &str) -> bool {
    sha256(a).ct_eq(&sha256(b)).into()
}

const NONCE: usize = 12;

/// Ключ для секретов в базе. Выведен из SECRET_KEY: в дампе базы без `.env` сервера секретов не прочесть.
fn vault(secret_key: &[u8; 32]) -> anyhow::Result<Aes256Gcm> {
    let mut key = [0u8; 32];
    Hkdf::<Sha256>::new(Some(b"dalywave secrets"), secret_key)
        .expand(b"database v1", &mut key)
        .map_err(|_| anyhow::anyhow!("hkdf"))?;
    Aes256Gcm::new_from_slice(&key).map_err(|_| anyhow::anyhow!("aes key"))
}

/// Секрет для базы: случайный nonce и шифротекст. `purpose` не даёт подставить один секрет вместо другого.
pub fn seal(secret_key: &[u8; 32], purpose: &str, secret: &str) -> anyhow::Result<Vec<u8>> {
    let nonce = random_bytes::<NONCE>().map_err(anyhow::Error::new)?;
    let body = Payload {
        msg: secret.as_bytes(),
        aad: purpose.as_bytes(),
    };
    let sealed = vault(secret_key)?
        .encrypt(&aes_gcm::Nonce::from(nonce), body)
        .map_err(|_| anyhow::anyhow!("aes-gcm"))?;
    Ok([&nonce[..], &sealed].concat())
}

/// `None` — SECRET_KEY сменился или строка испорчена.
pub fn unseal(secret_key: &[u8; 32], purpose: &str, sealed: &[u8]) -> Option<String> {
    let (nonce, body) = sealed.split_at_checked(NONCE)?;
    let nonce: [u8; NONCE] = nonce.try_into().ok()?;
    let body = Payload {
        msg: body,
        aad: purpose.as_bytes(),
    };
    let plain = vault(secret_key)
        .ok()?
        .decrypt(&aes_gcm::Nonce::from(nonce), body)
        .ok()?;
    String::from_utf8(plain).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_secret_opens_only_with_its_key_and_purpose() {
        let sealed = seal(&[7; 32], "hub token", "dhb_вымышленный").unwrap();
        assert_ne!(
            sealed,
            seal(&[7; 32], "hub token", "dhb_вымышленный").unwrap()
        );
        assert_eq!(
            unseal(&[7; 32], "hub token", &sealed).as_deref(),
            Some("dhb_вымышленный")
        );
        assert_eq!(unseal(&[8; 32], "hub token", &sealed), None);
        assert_eq!(unseal(&[7; 32], "hub secret", &sealed), None);
        assert_eq!(unseal(&[7; 32], "hub token", &sealed[..5]), None);
    }

    #[test]
    fn pkce_matches_rfc7636_example() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert!(valid_pkce("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"));
        assert!(!valid_pkce("short"));
        assert!(!valid_pkce(&"a".repeat(43).replace('a', "+")));
    }

    #[test]
    fn tokens_are_random_and_compare_safely() {
        let (a, b) = (random_token().unwrap(), random_token().unwrap());
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert!(secrets_match(&a, &a.clone()));
        assert!(!secrets_match(&a, &b));
        assert!(!secrets_match(&a, ""));
    }
}
