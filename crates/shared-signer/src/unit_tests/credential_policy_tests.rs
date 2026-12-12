use crate::credential_policy::{
    validate, validate_entered_password, validate_pin_or_password, CredentialError,
    CredentialPolicyKind, MIN_PASSWORD_CHARS, MIN_PIN_DIGITS,
};

#[test]
fn credential_policy_rejects_weak_inputs() {
    assert_eq!(MIN_PIN_DIGITS, 4);
    assert_eq!(MIN_PASSWORD_CHARS, 6);
    assert_eq!(
        validate(CredentialPolicyKind::Pin, b""),
        Err(CredentialError::PinTooShort)
    );
    assert_eq!(
        validate(CredentialPolicyKind::Pin, b"123"),
        Err(CredentialError::PinTooShort)
    );
    assert!(validate(CredentialPolicyKind::Pin, b"1234").is_ok());
    assert!(validate(CredentialPolicyKind::Pin, b"123456789012").is_ok());
    assert_eq!(
        validate(CredentialPolicyKind::Pin, b"1234567890123"),
        Err(CredentialError::PinTooLong)
    );
    assert_eq!(
        validate(CredentialPolicyKind::Pin, b"12a4"),
        Err(CredentialError::PinNotNumeric)
    );
    assert_eq!(
        validate(CredentialPolicyKind::Password, b"abcde"),
        Err(CredentialError::PasswordTooShort)
    );
    assert!(validate(CredentialPolicyKind::Password, b"abcdef").is_ok());
    assert!(validate(CredentialPolicyKind::Password, b"123456").is_ok());
    assert!(validate(CredentialPolicyKind::Password, &[b'a'; 128]).is_ok());
    assert_eq!(
        validate(CredentialPolicyKind::Password, &[b'a'; 129]),
        Err(CredentialError::PasswordTooLong)
    );
}

#[test]
fn a_pin_or_a_password_may_be_chosen_in_one_field() {
    assert_eq!(validate_pin_or_password(b"1234"), Ok(()));
    assert_eq!(validate_pin_or_password(b"abcdef"), Ok(()));
    assert_eq!(validate_pin_or_password(b"1234567890123"), Ok(()));
    assert_eq!(
        validate_pin_or_password(b"abc12"),
        Err(CredentialError::PasswordTooShort)
    );
    assert_eq!(
        validate_pin_or_password(b"123"),
        Err(CredentialError::PasswordTooShort)
    );
}

#[test]
fn entered_passwords_keep_opening_ciphertext_sealed_under_older_minimums() {
    assert_eq!(
        validate_entered_password(b""),
        Err(CredentialError::PasswordTooShort)
    );
    assert_eq!(validate_entered_password(b"a"), Ok(()));
    assert_eq!(validate_entered_password(b"abcdefgh"), Ok(()));
    assert_eq!(validate_entered_password(&[b'a'; 128]), Ok(()));
    assert_eq!(
        validate_entered_password(&[b'a'; 129]),
        Err(CredentialError::PasswordTooLong)
    );
}
