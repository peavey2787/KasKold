use crate::presentation::amount::ExactKas;
use shared_signer::limits::MAX_SOMPI;
use std::format;

#[test]
fn every_sompi_digit_is_shown() {
    assert_eq!(format!("{}", ExactKas(0)), "0.00000000 KAS");
    assert_eq!(format!("{}", ExactKas(1)), "0.00000001 KAS");
    assert_eq!(format!("{}", ExactKas(150_000_000)), "1.50000000 KAS");
    assert_eq!(format!("{}", ExactKas(123_456_789)), "1.23456789 KAS");
}

#[test]
fn the_supply_ceiling_fits_the_review_line() {
    let shown = format!("{}", ExactKas(MAX_SOMPI));
    assert_eq!(shown, "29000000000.00000000 KAS");
    assert!(shown.len() <= 24);
}
