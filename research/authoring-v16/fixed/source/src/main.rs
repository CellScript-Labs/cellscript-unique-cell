// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript_unique_cell::{compile, sha};
use serde_json::{Value, json};
use std::fs;

// Extract the published mainnet code Cell and verify its deployment record.
fn reference() -> Value {
    let dir = Utf8Path::new(".deps/upstream/deloyments/mainnet");
    let load = |file: &str| serde_json::from_slice::<Value>(&fs::read(dir.join(file)).unwrap()).unwrap();
    let deployment = load("deloyments/2024-04-03-info.json");
    let migration = load("migrations/2024-04-03-192842.json");
    let recipe = &migration["cell_recipes"][0];
    assert_eq!(recipe["name"], "unique-type");
    assert_eq!(recipe["tx_hash"], "0x67524c01c0cb5492e499c7c7e406f2f9d823e162d6b0cf432eacde0c9808c2ad");
    assert_eq!(recipe["index"], 0);
    assert_eq!(recipe["data_hash"], "0x2c8c11c985da60b0a330c61a85507416d6382c130ba67f0c47ab071e00aec628");
    let output = &deployment["cell_tx"]["outputs"][0];
    assert_eq!(output["lock"]["hash_type"], "type");
    assert_eq!(output["lock"]["args"], "0xfd851647600858c78221ccb880252c11813b35bb");
    assert_eq!(output["lock"]["code_hash"], "0x9bd7e06f3ecf4be0f2fcd2188b23f1b9fcc88e5d4b65a8637b17723bbda3cce8");
    assert!(output["type"].is_null());
    let data = deployment["cell_tx"]["outputs_data"][0].as_str().unwrap();
    let bytes = hex::decode(data.strip_prefix("0x").unwrap()).unwrap();
    assert_eq!(sha(&bytes), "c196688793c80c25dc4988b9e88678cbc1902c7acffb5b93a1899dd4a69965c3");
    let capacity = u64::from_str_radix(output["capacity"].as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap();
    assert_eq!(recipe["occupied_capacity"], capacity);
    assert_eq!(capacity, (bytes.len() as u64 + 61) * 100_000_000);
    fs::create_dir_all("target/reference").unwrap();
    fs::write("target/reference/unique-type", &bytes).unwrap();
    json!({"recipe":recipe, "elf_sha256":sha(&bytes), "elf_bytes":bytes.len()})
}

fn main() {
    let dir = Utf8Path::new("target/artifacts");
    let mut report = compile("src/unique.cell", dir, Default::default());
    report["reference"] = reference();
    let summary = serde_json::to_string_pretty(&report).unwrap() + "\n";
    fs::write("target/compiler.json", &summary).unwrap();
    print!("{summary}");
}
