//! Which PINs and passwords may be chosen or entered. Shared by the device
//! and the software vault so both enforce one policy.
//!
//! UX INVARIANT (owner decision, do not raise): the user chooses a PIN or a
//! password; a PIN is at least 4 digits and a password at least 6 characters,
//! with no composition rules. Longer minimums make the wallet unpleasant to
//! unlock, and nobody will use a wallet its own owner refuses to unlock.
//! See docs/security/CREDENTIAL_POLICY.md.

pub const MIN_PIN_DIGITS: usize = 4;
pub const MAX_PIN_DIGITS: usize = 12;
/// Minimum length of a newly chosen password.
pub const MIN_PASSWORD_CHARS: usize = 6;
pub const MAX_PASSWORD_CHARS: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialPolicyKind {
    Pin = 1,
    Password = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialError {
    PinTooShort,
    PinTooLong,
    PinNotNumeric,
    PasswordTooShort,
    PasswordTooLong,
}

pub fn validate(kind: CredentialPolicyKind, secret: &[u8]) -> Result<(), CredentialError> {
    match kind {
        CredentialPolicyKind::Pin => validate_pin(secret),
        CredentialPolicyKind::Password => validate_password(secret),
    }
}

fn validate_pin(secret: &[u8]) -> Result<(), CredentialError> {
    if !secret.iter().all(|byte| byte.is_ascii_digit()) {
        return Err(CredentialError::PinNotNumeric);
    }
    if secret.len() < MIN_PIN_DIGITS {
        return Err(CredentialError::PinTooShort);
    }
    if secret.len() > MAX_PIN_DIGITS {
        return Err(CredentialError::PinTooLong);
    }
    Ok(())
}

fn validate_password(secret: &[u8]) -> Result<(), CredentialError> {
    if secret.len() < MIN_PASSWORD_CHARS {
        return Err(CredentialError::PasswordTooShort);
    }
    if secret.len() > MAX_PASSWORD_CHARS {
        return Err(CredentialError::PasswordTooLong);
    }
    Ok(())
}

/// A newly chosen secret where the user picked PIN or password in the same
/// field: a valid PIN is accepted as is, anything else must be a valid
/// password.
pub fn validate_pin_or_password(secret: &[u8]) -> Result<(), CredentialError> {
    validate_pin(secret).or_else(|_| validate_password(secret))
}

/// A password typed to open existing ciphertext. Backups sealed before the
/// current minimum must stay openable, so only the KDF's length bounds apply;
/// the authenticated decryption decides whether the password is right.
pub fn validate_entered_password(secret: &[u8]) -> Result<(), CredentialError> {
    if secret.is_empty() {
        return Err(CredentialError::PasswordTooShort);
    }
    if secret.len() > MAX_PASSWORD_CHARS {
        return Err(CredentialError::PasswordTooLong);
    }
    Ok(())
}
