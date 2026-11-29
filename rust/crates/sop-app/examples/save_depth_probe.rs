use serde_json::Value;
fn main() {
    let fixture: Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/save-depth.json")).unwrap();
    let result=fixture["cases"].as_array().unwrap().iter().map(|c|serde_json::json!({"depth":c["depth"],"bytes":c["bytes"],"source_decode":c["accepted"],"source_encode":c["encoded"],"rust_decode":sop_app::persistence::decode(c["raw"].as_str().unwrap()).is_ok()})).collect::<Vec<_>>();
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
}
