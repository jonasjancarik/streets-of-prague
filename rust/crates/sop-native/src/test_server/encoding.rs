//! Lossless full-reply framing. Serialize directly into the socket byte buffer
//! rather than sending JSON through fmt::Display's formatting adapter.
pub(super) fn response(value: &serde_json::Value) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(value).expect("JSON Value serialization");
    bytes.push(b'\n');
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_json_and_faults_keep_exact_wire_bytes() {
        for raw in [
            r#"null"#,
            r#"[true,false,0,-0.0,1e308,1e-308]"#,
            r#"{"place":"Žižkov 🚌","escaped":"\n\t\"\\","empty":[],"absent":null}"#,
            r#"{"mapped_water":{"cpu":{"tiles":[{"ticket":{"generation":18,"tile":[53,61]},"error":"water complete pair SourceAux limit: 1069316 > 1048576"}]}},"static_tram":{"projection":{"rails":{"errors":[{"error":"tram ground projection: Uncovered"}]}}}}"#,
        ] {
            let value: serde_json::Value = serde_json::from_str(raw).unwrap();
            let bytes = response(&value);
            assert_eq!(bytes, format!("{value}\n").as_bytes());
            assert_eq!(bytes.iter().filter(|&&b| b == b'\n').count(), 1);
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(), value);
        }
    }
}
