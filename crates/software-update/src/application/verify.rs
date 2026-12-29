//! Trust. The signature is checked on the raw bytes before any of them is read; HTTPS is only a layer more. Nothing outside of this module knows
//! which signature library is used.

use minisign_verify::{Error, PublicKey, Signature};
use sha2::Digest;

use super::release_text;
use crate::domain::keys::{KeyState, TrustedKeySet};
use crate::domain::release::{FileDescriptor, ReleaseInfo};

/// Lines of the signature in front of the signed text.
const SIGNATURE_LINES: usize = 4;

/// Why the information about a version is not used. It is thrown away as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidRelease {
    /// No signature, or not one of this text.
    #[error("the signature is not right")]
    BadSignature,
    /// Signed with a key OKey does not know.
    #[error("signed with an unknown key")]
    UnknownKey,
    /// Signed with a key that no longer counts.
    #[error("signed with a revoked key")]
    RevokedKey,
    /// Rightly signed, but something is missing or makes no sense.
    #[error("the release information is not complete")]
    Incomplete,
}

/// Information signed by the makers of OKey. There is no other way to one than [`verify`].
///
/// ```compile_fail
/// use software_update::application::verify::VerifiedRelease;
/// fn trust(info: software_update::domain::release::ReleaseInfo) -> VerifiedRelease {
///     VerifiedRelease(info)
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRelease(ReleaseInfo);

impl VerifiedRelease {
    /// The information.
    pub fn info(&self) -> &ReleaseInfo {
        &self.0
    }
}

/// Signature and signed text. The first line of a signature is a comment nobody signed; it is
/// needed to read the rest and used for nothing else.
fn split(raw: &[u8]) -> Option<(&str, &[u8])> {
    let mut ends = raw.iter().enumerate().filter(|(_, b)| **b == b'\n');
    let (end, _) = ends.nth(SIGNATURE_LINES - 1)?;
    let (signature, content) = raw.split_at_checked(end + 1)?;
    Some((std::str::from_utf8(signature).ok()?, content))
}

/// Whether `content` was signed, as `signature` says, with a key that counts.
///
/// # Errors
///
/// [`InvalidRelease`]; never [`InvalidRelease::Incomplete`].
pub fn check_signature(
    content: &[u8],
    signature: &str,
    keys: &TrustedKeySet,
) -> Result<(), InvalidRelease> {
    let signature = Signature::decode(signature).map_err(|_| InvalidRelease::BadSignature)?;
    let mut signer = Err(InvalidRelease::UnknownKey);
    for key in keys.keys() {
        // A broken key of our own trusts nothing.
        let Ok(public) = PublicKey::from_base64(&key.public) else {
            continue;
        };
        match public.verify(content, &signature, false) {
            Ok(()) if key.state == KeyState::Revoked => return Err(InvalidRelease::RevokedKey),
            Ok(()) => signer = Ok(()),
            Err(Error::UnexpectedKeyId) => {}
            Err(_) => return Err(InvalidRelease::BadSignature),
        }
    }
    signer
}

/// Checks the signature, then reads the text.
///
/// # Errors
///
/// [`InvalidRelease`].
pub fn verify(raw: &[u8], keys: &TrustedKeySet) -> Result<VerifiedRelease, InvalidRelease> {
    let (signature, content) = split(raw).ok_or(InvalidRelease::BadSignature)?;
    check_signature(content, signature, keys)?;
    release_text::decode(content)
        .map(VerifiedRelease)
        .ok_or(InvalidRelease::Incomplete)
}

/// Whether the content is exactly what was signed: size first, then fingerprint.
pub fn is_as_signed(file: &FileDescriptor, content: &[u8]) -> bool {
    let size = u64::try_from(content.len()).ok();
    size == Some(file.size) && sha2::Sha256::digest(content)[..] == file.sha256.0
}
