//! Who is who. An identity is a P-256 key; its fingerprint, the SHA-256 of the public half, is what the other end keeps.
use crate::{Done, now};
use base64::{Engine, engine::general_purpose::STANDARD};
use p256::ecdsa::{
    Signature, SigningKey, VerifyingKey,
    signature::{Signer, Verifier},
};
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// It holds the private key: it belongs in the keychain and never in a log, which is why it has no `Debug`.
#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    certificate: String,
    key: String,
}

impl Identity {
    pub fn new() -> Done<Self> {
        Self::from_key(rcgen::KeyPair::generate().map_err(|_| t!("No se pudo crear la identidad."))?)
    }
    /// The one a code carries: 32 bytes are the whole key, which keeps the code small enough to scan from afar.
    pub(crate) fn from_secret(secret: &[u8]) -> Done<Self> {
        let key = SigningKey::from_slice(secret).map_err(|_| t!("El código no es válido."))?;
        let der = key.to_pkcs8_der().map_err(|_| t!("El código no es válido."))?;
        Self::from_key(rcgen::KeyPair::try_from(der.as_bytes()).map_err(|_| t!("El código no es válido."))?)
    }
    fn from_key(key: rcgen::KeyPair) -> Done<Self> {
        let certificate = rcgen::CertificateParams::new(vec![crate::NAME.into()])
            .and_then(|params| params.self_signed(&key))
            .map_err(|_| t!("No se pudo crear la identidad."))?;
        Ok(Self { certificate: STANDARD.encode(certificate.der()), key: STANDARD.encode(key.serialize_der()) })
    }
    pub(crate) fn secret(&self) -> Done<[u8; 32]> {
        Ok(self.signer()?.to_bytes().into())
    }
    pub(crate) fn certificate(&self) -> &str {
        &self.certificate
    }
    pub(crate) fn certificate_der(&self) -> Done<Vec<u8>> {
        decode(&self.certificate)
    }
    pub(crate) fn key_der(&self) -> Done<Vec<u8>> {
        decode(&self.key)
    }
    fn signer(&self) -> Done<SigningKey> {
        SigningKey::from_pkcs8_der(&self.key_der()?).map_err(|_| t!("La identidad no es válida.").into())
    }
    pub fn fingerprint(&self) -> Done<String> {
        fingerprint(&self.certificate_der()?)
    }
    /// Shows that this key took part in this invitation, so nobody can enrol a key that is not theirs.
    pub(crate) fn proof(&self, invitation: &str) -> Done<String> {
        let signature: Signature = self.signer()?.sign(&message(invitation));
        Ok(STANDARD.encode(signature.to_bytes()))
    }
}

fn message(invitation: &str) -> Vec<u8> {
    format!("bruh-link/1 enrol {invitation}").into_bytes()
}

/// The fingerprint of the key that signed this invitation, or why not.
pub(crate) fn proven(certificate: &str, invitation: &str, proof: &str) -> Done<String> {
    let der = decode(certificate)?;
    let key = VerifyingKey::from_sec1_bytes(&public(&der)?).map_err(|_| t!("La clave del teléfono no es válida."))?;
    let signature = Signature::from_slice(&decode(proof)?).map_err(|_| t!("La prueba del teléfono no es válida."))?;
    key.verify(&message(invitation), &signature).map_err(|_| t!("El teléfono no pudo demostrar quién es."))?;
    fingerprint(&der)
}

fn decode(text: &str) -> Done<Vec<u8>> {
    if text.len() > 8192 {
        return Err(t!("La identidad es demasiado grande.").into());
    }
    STANDARD.decode(text).map_err(|_| t!("La identidad no se entiende.").into())
}

fn public(certificate: &[u8]) -> Done<Vec<u8>> {
    match x509_parser::parse_x509_certificate(certificate) {
        Ok(([], parsed)) => Ok(parsed.public_key().subject_public_key.data.to_vec()),
        _ => Err(t!("El certificado no es válido.").into()),
    }
}

/// Of the public key and not of the certificate, which the phone makes again from the key of a code.
pub(crate) fn fingerprint(certificate: &[u8]) -> Done<String> {
    Ok(hex(&Sha256::digest(public(certificate)?)))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Who may come in: the phones already paired, for good, and an invitation, until it runs out.
#[derive(Clone, Default, Debug)]
pub(crate) struct Gate(Arc<RwLock<HashMap<String, Option<u64>>>>);
impl Gate {
    pub fn allow(&self, key: String, until: Option<u64>) {
        self.0.write().unwrap().insert(key, until);
    }
    /// True if it was there and still valid. Taking an invitation out is what makes it good for one phone only.
    pub fn take(&self, key: &str) -> bool {
        self.0.write().unwrap().remove(key).is_some_and(|until| until.is_none_or(|until| until > now()))
    }
    pub fn admits(&self, key: &str) -> bool {
        self.0.read().unwrap().get(key).is_some_and(|until| until.is_none_or(|until| until > now()))
    }
    pub fn invited(&self, key: &str) -> bool {
        self.0.read().unwrap().get(key).is_some_and(|until| until.is_some())
    }
    /// Only the last invitation is good.
    pub fn uninvite(&self) {
        self.0.write().unwrap().retain(|_, until| until.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_proof_is_of_one_key_and_one_invitation() {
        let (phone, other) = (Identity::new().unwrap(), Identity::new().unwrap());
        let proof = phone.proof("a").unwrap();
        assert_eq!(proven(phone.certificate(), "a", &proof).unwrap(), phone.fingerprint().unwrap());
        assert!(proven(other.certificate(), "a", &proof).is_err());
        assert!(proven(phone.certificate(), "b", &proof).is_err());
    }
    #[test]
    fn the_key_of_a_code_keeps_its_fingerprint() {
        let one = Identity::new().unwrap();
        let again = Identity::from_secret(&one.secret().unwrap()).unwrap();
        assert_eq!(one.fingerprint().unwrap(), again.fingerprint().unwrap());
    }
    #[test]
    fn an_invitation_is_good_once_and_for_a_while() {
        let gate = Gate::default();
        gate.allow("old".into(), Some(now() - 1));
        gate.allow("new".into(), Some(now() + 60));
        gate.allow("phone".into(), None);
        assert!(!gate.admits("old") && gate.admits("new") && gate.admits("phone"));
        assert!(gate.take("new") && !gate.take("new") && !gate.take("old"));
        gate.uninvite();
        assert!(gate.admits("phone"));
    }

    #[test]
    fn a_key_of_before_signs_the_same() {
        // Written down with the library of before: a phone that is already paired knows this key, and has to go on knowing it.
        let one = Identity::from_secret(&[7u8; 32]).unwrap();
        assert_eq!(one.secret().unwrap(), [7u8; 32]);
        assert_eq!(one.proof("invitacion").unwrap(), "dpeJxrN3vNSgTk2yB8QrnyZkpMp4T6HLT+RETYDaMH7NATR1VT7q9MIfTtRV3UlbjpOikdIfRlSvz189fEdKNw==");
        let read: Identity = serde_json::from_str(&serde_json::to_string(&one).unwrap()).unwrap();
        assert_eq!(proven(read.certificate(), "invitacion", "dpeJxrN3vNSgTk2yB8QrnyZkpMp4T6HLT+RETYDaMH7NATR1VT7q9MIfTtRV3UlbjpOikdIfRlSvz189fEdKNw==").unwrap(), one.fingerprint().unwrap());
    }
}
