//! Compiled identity is self-reported provenance, not reproducible-build proof.
pub const VERSION: &str = match option_env!("SOP_NATIVE_VERSION_TEXT") {
    Some(s) => s,
    None => concat!(env!("CARGO_PKG_VERSION"), " (build unknown)"),
};
const UNKNOWN: &str = concat!(
    "{\"format\":\"sop-native-build/1\",\"product\":\"Streets of Prague Native\",\"native\":\"",
    env!("CARGO_PKG_VERSION"),
    "\",\"game\":null,\"commit\":null,\"dirty\":null}"
);
const JSON: &str = match option_env!("SOP_NATIVE_BUILD_JSON") {
    Some(s) => s,
    None => UNKNOWN,
};
const PREFIX: &[u8] = b"SOP_NATIVE_BUILD_RECORD_V1\n";
const END: &[u8] = b"\nSOP_NATIVE_BUILD_RECORD_END\n";
const BYTES: usize = 1024;
const fn record() -> [u8; BYTES] {
    assert!(PREFIX.len() + JSON.len() + 1 < BYTES - END.len());
    let mut out = [0; BYTES];
    let mut i = 0;
    while i < PREFIX.len() {
        out[i] = PREFIX[i];
        i += 1;
    }
    let mut j = 0;
    while j < JSON.len() {
        out[i + j] = JSON.as_bytes()[j];
        j += 1;
    }
    let mut k = 0;
    while k < END.len() {
        out[BYTES - END.len() + k] = END[k];
        k += 1;
    }
    out
}
#[used]
static BUILD_RECORD: [u8; BYTES] = record();
/// Referencing the actual record also keeps it in the supplied executable.
pub fn json() -> &'static str {
    let bytes = std::hint::black_box(&BUILD_RECORD);
    std::str::from_utf8(&bytes[PREFIX.len()..PREFIX.len() + JSON.len()])
        .expect("compiled UTF8 identity")
}
pub fn value() -> serde_json::Value {
    serde_json::from_str(json()).expect("bounded compiled Native identity JSON")
}
pub fn game() -> Option<&'static str> {
    match option_env!("SOP_NATIVE_BUILD_GAME") {
        Some(s) if s != "null" => Some(s),
        _ => None,
    }
}
pub fn commit() -> Option<&'static str> {
    match option_env!("SOP_NATIVE_BUILD_COMMIT") {
        Some(s) if s != "null" => Some(s),
        _ => None,
    }
}
pub fn dirty() -> Option<bool> {
    match option_env!("SOP_NATIVE_BUILD_DIRTY") {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn one_fixed_build_record_contains_the_actual_runtime_json() {
        use super::*;
        assert_eq!(&BUILD_RECORD[..PREFIX.len()], PREFIX);
        assert_eq!(&BUILD_RECORD[BYTES - END.len()..], END);
        assert_eq!(
            &BUILD_RECORD[PREFIX.len()..PREFIX.len() + json().len()],
            json().as_bytes()
        );
        assert!(
            BUILD_RECORD[PREFIX.len() + json().len()..BYTES - END.len()]
                .iter()
                .all(|b| *b == 0)
        );
        assert_eq!(value()["format"], "sop-native-build/1");
    }
}
