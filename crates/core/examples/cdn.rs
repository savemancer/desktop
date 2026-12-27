//! Downloads the live catalog and every module bundle, checking integrity:
//!   cargo run -p savemancer-core --example cdn
use savemancer_core::Cdn;

fn main() {
    let cache = std::env::temp_dir().join("savemancer-cdn-example");
    let cdn = Cdn::new(savemancer_core::cdn::DEFAULT_CDN, cache.clone());
    let registry = cdn.registry().expect("registry");
    let json: serde_json::Value = serde_json::from_slice(&registry.data).unwrap();
    for m in json["modules"].as_array().unwrap() {
        let (file, integrity) = (m["file"].as_str().unwrap(), m["integrity"].as_str().unwrap());
        let bundle = cdn.module(file, integrity).expect("module");
        println!("{file}: {} bytes, integrity ok", bundle.data.len());
    }
    let _ = std::fs::remove_dir_all(cache);
}
