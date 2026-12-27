//! Lists the saves found on this machine for every module of a registry.json:
//!   cargo run -p savemancer-core --example scan -- path/to/registry.json
use savemancer_core::{find_saves, Env};

fn main() {
    let path = std::env::args().nth(1).expect("usage: scan <registry.json>");
    let registry: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let env = Env::detect();
    println!("steam roots: {:?}\nlibraries: {:?}", env.steam_roots, env.steam_libraries);
    for m in registry["modules"].as_array().unwrap() {
        let text = |v: &serde_json::Value| v.as_str().map(str::to_owned).or_else(|| v["en"].as_str().map(str::to_owned));
        let locations: Vec<String> = m["saveLocations"].as_object().into_iter().flat_map(|o| o.values()).flat_map(|v| v.as_array().cloned().unwrap_or_default()).filter_map(|v| text(&v)).collect();
        let patterns: Vec<String> = m["files"].as_array().unwrap().iter().filter_map(|f| f["pattern"].as_str().map(str::to_owned)).collect();
        let saves = find_saves(&locations, &patterns, &env);
        println!("{:32} {} save(s){}", m["id"].as_str().unwrap(), saves.len(), saves.first().map(|s| format!(", newest {}", s.path)).unwrap_or_default());
    }
}
