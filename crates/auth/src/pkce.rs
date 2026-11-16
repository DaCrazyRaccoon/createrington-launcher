use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};

use crate::error::AuthError;

pub(crate) struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    pub(crate) fn generate() -> Result<Self, AuthError> {
        let verifier = random_token()?;
        let challenge = challenge_for(&verifier);
        Ok(Self {
            verifier,
            challenge,
        })
    }
}

pub(crate) fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub(crate) fn random_token() -> Result<String, AuthError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| AuthError::Random)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_unreserved(token: &str) -> bool {
        token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    }

    #[test]
    fn verifier_is_43_unreserved_characters() {
        let pkce = Pkce::generate().unwrap();
        assert_eq!(pkce.verifier.len(), 43);
        assert!(is_unreserved(&pkce.verifier));
    }

    #[test]
    fn challenge_is_the_unpadded_sha256_of_the_verifier() {
        let pkce = Pkce::generate().unwrap();
        assert_eq!(pkce.challenge.len(), 43);
        assert!(is_unreserved(&pkce.challenge));
        let digest = URL_SAFE_NO_PAD.decode(&pkce.challenge).unwrap();
        assert_eq!(digest, Sha256::digest(pkce.verifier.as_bytes()).to_vec());
    }

    #[test]
    fn challenge_matches_a_vector_computed_with_openssl() {
        assert_eq!(challenge_for(VECTOR_VERIFIER), VECTOR_CHALLENGE);
    }

    #[test]
    fn every_flow_gets_fresh_values() {
        let first = Pkce::generate().unwrap();
        let second = Pkce::generate().unwrap();
        assert_ne!(first.verifier, second.verifier);
        assert_ne!(random_token().unwrap(), random_token().unwrap());
    }

    const VECTOR_VERIFIER: &str = "createrington-launcher-pkce-test-verifier-0";
    const VECTOR_CHALLENGE: &str = "z55V0vewKnYrgavQvMei22MtcooES44g8FyfIXVBC0Q";
}
