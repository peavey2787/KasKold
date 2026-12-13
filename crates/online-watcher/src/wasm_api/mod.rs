#[cfg(target_arch = "wasm32")]
pub use wasm_bindgen::JsValue;

#[cfg(not(target_arch = "wasm32"))]
mod host_compat {
    /// Native-test stand-in for the browser-only `wasm_bindgen::JsValue`.
    ///
    /// Host builds execute adapter/domain logic without crossing the wasm ABI.
    /// The actual JavaScript-facing type is restored unchanged on wasm32.
    #[derive(Clone, Debug, Default, Eq, PartialEq)]
    pub struct JsValue(Option<String>);

    impl JsValue {
        pub(crate) fn from_str(message: &str) -> Self {
            Self(Some(message.to_owned()))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use host_compat::JsValue;
macro_rules! wasm_error {
    ($message:expr $(,)?) => {
        $crate::wasm_api::utilities::common::js_error($message)
    };
}

mod contracts;
mod privacy;
mod protocol;
mod transactions;
mod utilities;
mod wallet;

pub use contracts::*;
pub use privacy::*;
pub use protocol::*;
pub use transactions::*;
pub use utilities::*;
pub use wallet::*;

#[cfg(test)]
pub(crate) mod test_support {
    use core::{
        future::Future,
        pin::pin,
        task::{Context, Poll, Waker},
    };

    /// Fill the PSKT fields the canonical grammar requires but fixtures omit.
    pub(crate) fn canonical_test_pskt(mut value: serde_json::Value) -> serde_json::Value {
        match &mut value {
            serde_json::Value::Array(items) => items.iter_mut().for_each(fill_pskt_defaults),
            serde_json::Value::Object(_) => fill_pskt_defaults(&mut value),
            _ => {}
        }
        value
    }

    fn fill_pskt_defaults(pskt: &mut serde_json::Value) {
        let input_count = entry_count(pskt, "inputs");
        let output_count = entry_count(pskt, "outputs");
        if let Some(global) = pskt
            .get_mut("global")
            .and_then(serde_json::Value::as_object_mut)
        {
            for (key, default) in [
                ("version", 0usize),
                ("txVersion", 0),
                ("inputCount", input_count),
                ("outputCount", output_count),
            ] {
                global
                    .entry(key)
                    .or_insert(serde_json::Value::from(default));
            }
        }
        for entry in entries_mut(pskt, "inputs") {
            entry
                .entry("sighashType")
                .or_insert(serde_json::Value::from(1u8));
            ensure_proprietaries(entry);
        }
        for entry in entries_mut(pskt, "outputs") {
            ensure_proprietaries(entry);
        }
    }

    fn entry_count(pskt: &serde_json::Value, key: &str) -> usize {
        pskt.get(key)
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len)
    }

    fn entries_mut<'a>(
        pskt: &'a mut serde_json::Value,
        key: &str,
    ) -> impl Iterator<Item = &'a mut serde_json::Map<String, serde_json::Value>> {
        pskt.get_mut(key)
            .and_then(serde_json::Value::as_array_mut)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_object_mut)
    }

    fn ensure_proprietaries(entry: &mut serde_json::Map<String, serde_json::Value>) {
        if !entry
            .get("proprietaries")
            .is_some_and(serde_json::Value::is_object)
        {
            entry.insert(
                "proprietaries".into(),
                serde_json::Value::Object(serde_json::Map::new()),
            );
        }
    }

    /// Poll a boundary future that is expected to complete without browser I/O.
    pub(crate) fn ready<F: Future>(future: F) -> F::Output {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = pin!(future);
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("host boundary unexpectedly attempted browser I/O"),
        }
    }

    /// Unwrap an adapter result in tests. Native builds use the host-safe
    /// `JsValue` stand-in, while wasm32 keeps the real browser error type.
    pub(crate) fn expect_js<T>(result: Result<T, crate::wasm_api::JsValue>, label: &str) -> T {
        match result {
            Ok(value) => value,
            Err(_) => panic!("{label} returned a wasm adapter error"),
        }
    }

    /// The PSKT documents inside a PSKB wire.
    pub(crate) fn decode_pskb_document(wire: &str) -> serde_json::Value {
        let bytes = hex::decode(wire).expect("wire hex");
        assert_eq!(&bytes[..4], b"PSKB");
        let json_hex = core::str::from_utf8(&bytes[4..]).expect("JSON hex");
        serde_json::from_slice(&hex::decode(json_hex).expect("JSON bytes")).expect("PSKB JSON")
    }

    /// The mainnet address a redeem script locks funds at.
    pub(crate) fn covenant_address(redeem_script: &[u8]) -> String {
        crate::protocol::script::p2sh::script_to_address(redeem_script, "kaspa")
            .expect("redeem script address")
    }

    /// A real two-key covenant: the owner now, the heir after an inactivity delay.
    pub(crate) fn two_key_covenant() -> (String, String) {
        let redeem =
            crate::contracts::covenant::script::build_dms_csv_script(&[0x31; 32], &[0x32; 32], 100);
        (covenant_address(&redeem), hex::encode(redeem))
    }

    pub(crate) fn xonly_key(seed: u8) -> String {
        use k256::elliptic_curve::sec1::ToSec1Point;

        let point = (k256::ProjectivePoint::GENERATOR * k256::Scalar::from(u64::from(seed.max(1))))
            .to_affine()
            .to_sec1_point(true);
        hex::encode(&point.as_bytes()[1..])
    }

    /// A mainnet hidden-key (KIP-22) wallet watched by its account key.
    pub(crate) fn hidden_key_wallet() -> crate::account::bip32::WalletData {
        watched_wallet(
            kaspa_portal::wallet::key::xpub::derive_and_serialize_kip22_kpub,
            kaspa_portal::wallet::account::hidden_key::import_hidden_key_kpub,
        )
    }

    /// A mainnet standard (BIP44) wallet watched by its account key.
    pub(crate) fn standard_wallet() -> crate::account::bip32::WalletData {
        watched_wallet(
            kaspa_portal::wallet::key::xpub::derive_and_serialize_kpub,
            crate::account::bip32::import_kpub,
        )
    }

    type SerializeKpub = fn(
        &[u8; 64],
        &mut [u8; kaspa_portal::wallet::key::xpub::KPUB_MAX_LEN],
    )
        -> Result<usize, kaspa_portal::wallet::derivation::bip32::Bip32Error>;
    type ImportKpub = fn(&str, &str) -> Result<crate::account::bip32::WalletData, String>;

    /// The wallet one fixed test seed's account key watches.
    fn watched_wallet(
        serialize: SerializeKpub,
        import: ImportKpub,
    ) -> crate::account::bip32::WalletData {
        let mut kpub = [0u8; kaspa_portal::wallet::key::xpub::KPUB_MAX_LEN];
        let len = serialize(&[0x52; 64], &mut kpub).expect("account kpub");
        import(
            core::str::from_utf8(&kpub[..len]).expect("kpub text"),
            "kaspa",
        )
        .expect("watched wallet")
    }
}
