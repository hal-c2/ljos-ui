//! An update signed by its author (ARCHITECTURE §12.2): the envelope `ljos
//! update --sign` wraps a pack in, which a program built with an update key
//! ([`Installed::update_key`](super::Installed::update_key)) checks before
//! it reads anything of the pack.
//!
//! An envelope is a mark of eight bytes (`LJOSSIGN`), the version of its
//! layout ([`VERSION`]) as a little-endian `u32`, the 32 bytes of the
//! ed25519 public key it was signed with, the 64 bytes of the signature,
//! and then the pack. The signature covers everything but itself: the
//! mark, the version, the key and the pack, so that neither the key nor
//! the layout can be swapped under it.

use alloc::string::String;
use alloc::vec::Vec;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

/// The version of the envelope's layout this version writes and reads.
pub const VERSION: u32 = 1;

/// The length of a public key, in bytes.
pub const KEY_LEN: usize = 32;

/// The length of a signing key's seed, in bytes: what a key file holds.
pub const SEED_LEN: usize = 32;

const SIGNATURE_LEN: usize = 64;

/// The bytes before the signature: mark, version and key.
const HEAD_LEN: usize = 8 + 4 + KEY_LEN;

/// The kind of the envelope, after `LJOS` in its mark.
const SIGN: &[u8; 4] = b"SIGN";

/// The mark an envelope begins with. Made at run time, as the kept set's
/// is, so a program does not carry it among its constants.
fn mark() -> Vec<u8> {
    [b"LJOS".as_slice(), SIGN].concat()
}

/// Why an envelope does not open.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SignedError {
    /// The envelope is of a layout this version does not read.
    #[error(
        "the update is signed in layout {found}, and this version of Ljós reads layout {reads}"
    )]
    Layout { found: u32, reads: u32 },
    /// The envelope ends before its pack.
    #[error("the update's signature is cut short")]
    Cut,
    /// The key in the envelope is not a point of the curve.
    #[error("the key the update says it is signed with is not an ed25519 key")]
    Key,
}

/// An opened envelope: what it says it was signed with, and the pack in
/// it, not yet verified.
#[derive(Debug, Clone, Copy)]
pub struct Signed<'a> {
    /// The public key it says it was signed with.
    pub key: [u8; KEY_LEN],
    signature: [u8; SIGNATURE_LEN],
    head: &'a [u8],
    /// The pack it wraps.
    pub pack: &'a [u8],
}

impl Signed<'_> {
    /// Whether the signature is the key's over the envelope. Strict:
    /// a signature another one can be made from, or a key of small order,
    /// is refused.
    pub fn verifies(&self) -> bool {
        let Ok(key) = VerifyingKey::from_bytes(&self.key) else {
            return false;
        };
        let signature = Signature::from_bytes(&self.signature);
        key.verify_strict(&message(self.head, self.pack), &signature)
            .is_ok()
    }

    /// The key as [`Installed::update_key`](super::Installed::update_key)
    /// spells it.
    pub fn key_hex(&self) -> String {
        to_hex(&self.key)
    }
}

/// The envelope `bytes` are, or none when they are not one (an unsigned
/// pack). One that begins as an envelope and cannot be opened is the
/// error.
pub fn open(bytes: &[u8]) -> Option<Result<Signed<'_>, SignedError>> {
    let rest = bytes.strip_prefix(mark().as_slice())?;
    Some(open_after_mark(bytes, rest))
}

fn open_after_mark<'a>(bytes: &'a [u8], rest: &'a [u8]) -> Result<Signed<'a>, SignedError> {
    let (version, rest) = rest.split_first_chunk::<4>().ok_or(SignedError::Cut)?;
    let found = u32::from_le_bytes(*version);
    if found != VERSION {
        return Err(SignedError::Layout {
            found,
            reads: VERSION,
        });
    }
    let (key, rest) = rest
        .split_first_chunk::<KEY_LEN>()
        .ok_or(SignedError::Cut)?;
    let (signature, pack) = rest
        .split_first_chunk::<SIGNATURE_LEN>()
        .ok_or(SignedError::Cut)?;
    if VerifyingKey::from_bytes(key).is_err() {
        return Err(SignedError::Key);
    }
    Ok(Signed {
        key: *key,
        signature: *signature,
        head: &bytes[..HEAD_LEN],
        pack,
    })
}

/// `pack` in an envelope signed with the key of `seed`.
pub fn sign(seed: &[u8; SEED_LEN], pack: &[u8]) -> Vec<u8> {
    let key = SigningKey::from_bytes(seed);
    let mut head = mark();
    head.extend_from_slice(&VERSION.to_le_bytes());
    head.extend_from_slice(key.verifying_key().as_bytes());
    let signature = key.sign(&message(&head, pack));
    let mut envelope = head;
    envelope.extend_from_slice(&signature.to_bytes());
    envelope.extend_from_slice(pack);
    envelope
}

/// The public key of `seed`'s signing key.
pub fn public_key(seed: &[u8; SEED_LEN]) -> [u8; KEY_LEN] {
    SigningKey::from_bytes(seed).verifying_key().to_bytes()
}

/// What a signature covers. Copied once, as ed25519 hashes its message
/// twice and the pack is the bulk of it either way.
fn message(head: &[u8], pack: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(head.len() + pack.len());
    message.extend_from_slice(head);
    message.extend_from_slice(pack);
    message
}

/// `bytes` as lower-case hex, as key files and kept sets spell keys.
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        hex.push(char::from(DIGITS[usize::from(b >> 4)]));
        hex.push(char::from(DIGITS[usize::from(b & 0xf)]));
    }
    hex
}

/// The 32 bytes `hex` spells (64 hex digits, either case, with blanks
/// around them), or none when it spells something else.
pub fn from_hex(hex: &str) -> Option<[u8; 32]> {
    let hex = hex.trim().as_bytes();
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0; 32];
    for (at, pair) in hex.chunks_exact(2).enumerate() {
        let digit = |b: u8| char::from(b).to_digit(16);
        let high = digit(pair[0])?;
        let low = digit(pair[1])?;
        out[at] = u8::try_from((high << 4) | low).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: [u8; 32] = [1; 32];

    #[test]
    fn a_signed_pack_opens_and_verifies_with_the_key_it_names() {
        let envelope = sign(&SEED, b"the pack");
        let signed = open(&envelope).unwrap().unwrap();
        assert_eq!(signed.pack, b"the pack");
        assert_eq!(signed.key, public_key(&SEED));
        assert!(signed.verifies());
    }

    #[test]
    fn a_change_anywhere_under_the_signature_is_caught() {
        let envelope = sign(&SEED, b"the pack");
        // The version (refused before the signature), the key, the
        // signature and the pack.
        for at in [8, 12, HEAD_LEN, envelope.len() - 1] {
            let mut changed = envelope.clone();
            changed[at] ^= 1;
            let verified = open(&changed)
                .unwrap()
                .is_ok_and(|signed| signed.verifies());
            assert!(!verified, "a change at byte {at} was not caught");
        }
    }

    #[test]
    fn a_key_swapped_in_with_its_own_signature_is_its_own_key() {
        // Re-signing with another key verifies, but names that key, which
        // is what the program compares with its own.
        let other = sign(&[2; 32], b"the pack");
        let signed = open(&other).unwrap().unwrap();
        assert!(signed.verifies());
        assert_ne!(signed.key, public_key(&SEED));
    }

    #[test]
    fn an_unsigned_pack_is_no_envelope_and_a_cut_one_is_refused() {
        assert!(open(b"LJOSPACK...").is_none());
        let envelope = sign(&SEED, b"");
        assert!(open(&envelope).unwrap().is_ok());
        assert_eq!(
            open(&envelope[..envelope.len() - 1]).unwrap().unwrap_err(),
            SignedError::Cut
        );
        let mut later = envelope.clone();
        later[8..12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(
            open(&later).unwrap().unwrap_err(),
            SignedError::Layout { found: 2, reads: 1 }
        );
    }

    #[test]
    fn hex_round_trips_and_refuses_what_is_not_a_key() {
        let key = public_key(&SEED);
        let hex = to_hex(&key);
        assert_eq!(hex.len(), 64);
        assert_eq!(from_hex(&hex), Some(key));
        assert_eq!(from_hex(&format!(" {}\n", hex.to_uppercase())), Some(key));
        assert_eq!(from_hex(&hex[1..]), None);
        assert_eq!(from_hex(&"z".repeat(64)), None);
    }
}
