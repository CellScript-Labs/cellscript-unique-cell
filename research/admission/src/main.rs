// SPDX-License-Identifier: MIT
//! Rebuild signed Unique Cell transactions with Recipe and both ProtocolBundle checkers.
//! Based on the MIT iCKB admission study, see NOTICE.md.
use cellscript::{
    package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

// Bind the package and genesis from the archived lock, independently of transaction data.
fn stage(path: &Path) {
    fs::create_dir_all(path.join("src")).unwrap();
    fs::copy("src/unique.cell", path.join("src/main.cell")).unwrap();
    for file in ["Cell.toml", "Cell.lock"] {
        fs::copy(Path::new("research/admission/package").join(file), path.join(file)).unwrap();
    }
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}

fn main() {
    let build_only = std::env::args().nth(1).as_deref() == Some("--build");
    let input = fs::read(if build_only { "docs/signed.json" } else { "research/admission/signed.json" }).unwrap();
    let archive: Value = serde_json::from_slice(&input).unwrap();
    let network = &archive["network"];
    let saved = &archive["run"];
    assert_eq!(network["chain_id"], "ckb_integration_test");
    let work = Path::new("target/admission-review");
    let pkg = work.join("unique");
    stage(&pkg);
    let path = pkg.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let entry = EntrySelection::Action("verify".into());
    let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    let digest = format!("0x{}", hex::encode(Sha256::digest(elf)));
    eprintln!("Unique {} bytes {digest}", elf.len());
    assert_eq!(module.artifact(), elf);
    let (chain, genesis) = module.deployment_network();
    assert_eq!(*network, json!({"chain_id":chain,"genesis_hash":genesis}));
    let strict = cellscript::proof_plan::soundness::check_metadata(module.metadata(), true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    let public = fs::read("target/artifacts/unique.elf").unwrap();
    assert_eq!(sha(&public), "0x1fb8083d4008f797aaedaa35d480fa0fa192ea6101a6097891cff9abeabd731c");
    assert_eq!(digest, "0x4e3fb7401b7378995a2978dedfc4be3aea7a1619d5b20bb00215e0465755e5a5");
    assert_ne!(elf, public, "the two compiler revisions require separate deployments");
    let direct = cellscript::compile_path_with_executable_surface_policy(
        "src/unique.cell",
        cellscript::CompileOptions {
            target: Some("riscv64-elf".into()),
            target_profile: Some("ckb".into()),
            ..Default::default()
        },
        Some(cellscript::CompileEntryScope::Action("verify".into())),
        cellscript::ExecutableSurfacePolicy::DenyFailClosed,
    )
    .unwrap();
    assert_eq!(direct.artifact_bytes, elf);
    fs::write(work.join("unique.elf"), elf).unwrap();
    if build_only {
        return;
    }

    let original = fs::read("target/reference/unique-type").unwrap();
    let mut restored = saved["deployment"]["tx"].clone();
    for (i, bin) in [original.as_slice(), elf].into_iter().enumerate() {
        assert_eq!(restored["outputs_data"][i], json!({"sha256":sha(bin)}));
        restored["outputs_data"][i] = json!(bytes(bin));
    }
    assert_eq!(saved["deployment"]["tx_hash"], bytes(unpack(&restored).calc_tx_hash().as_slice()));
    assert_eq!(saved["deployment"]["status"]["status"], "committed");
    let action = &module.metadata().actions[0];
    assert!(action.params.is_empty());
    assert_eq!(action.name, "verify");

    fs::write(work.join("metadata.json"), metadata).unwrap();
    fs::write(work.join("record.json"), record).unwrap();
    fs::write(work.join("map.json"), map).unwrap();
    write(&work.join("ordinary.json"), &serde_json::to_value(module.metadata()).unwrap());
    let mut descriptors = vec![];
    for (name, file) in [("developer", "ordinary.json"), ("architect", "metadata.json")] {
        let status = Command::new(std::env::var("SDK_CLI").unwrap())
            .current_dir(work)
            .args(["gen-builder", "--metadata", file, "--target", "typescript", "--output", &format!("{name}-sdk")])
            .status()
            .unwrap();
        assert!(status.success());
        let mut item = json!({"id":"unique","package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
            "entry":{"kind":"action","name":"verify"},"script_role":"type",
            "files":{"artifact":"unique.elf","metadata":file,"builder_manifest":format!("{name}-sdk/cellscript-builder-manifest.json")},
            "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":null,
            "code_cell_dep":{"out_point":{"tx_hash":saved["deployment"]["tx_hash"],"index":1},"dep_type":"code"}}});
        if name == "developer" {
            item["compiled_source"] = json!({"package":"unique","environment":"dev"});
        } else {
            item["files"]["lowering_record"] = json!("record.json");
            item["files"]["source_map"] = json!("map.json");
        }
        descriptors.push(item);
    }
    let profile_info = &module.metadata().target_profile;
    assert_eq!(profile_info.minimum_vm_version, 2);
    assert_eq!(profile_info.deployment_hash_types, ["data2"]);

    let mut steps = vec![];
    for (index, name) in ["original", "cellscript", "mixed"].into_iter().enumerate() {
        let tx = &saved["trials"][name]["creation"]["tx"];
        let selected = if name == "mixed" { 2 } else { 1 };
        let ty = &tx["outputs"][selected]["type"];
        if name != "cellscript" {
            let old = &tx["outputs"][1]["type"];
            assert_eq!(old["code_hash"], hash(&original));
            assert_eq!(old["hash_type"], "data1");
        }
        if name != "original" {
            assert_eq!(ty["code_hash"], hash(elf));
            assert_eq!(ty["hash_type"], "data2");
            for d in &mut descriptors {
                d["deployment"]["script"] = ty.clone();
            }
        }
        steps.push(review(work, saved, network, &descriptors, name, index + 2));
    }
    let result = json!({
        "compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
        "public_compiler":fs::read_to_string("compiler.rev").unwrap().trim(),
        "source_sha256":sha(&fs::read("src/unique.cell").unwrap()),
        "signed_sha256":sha(&input),"deployment":saved["deployment"]["tx_hash"],
        "elf_sha256":digest,"elf_bytes":elf.len(),"effects":action.effects,
        "proof_records":module.metadata().runtime.proof_plan.len(),"strict_issues":strict.issue_count,
        "network":network,"profile":profile_info,"steps":steps
    });
    write(&work.join("evidence.json"), &result);
}

fn review(work: &Path, saved: &Value, network: &Value, items: &[Value], name: &str, slot: usize) -> Value {
    let receipt = &saved["trials"][name]["creation"];
    assert_eq!(receipt["status"]["status"], "committed");
    let tx = &receipt["tx"];
    let original = unpack(tx);
    assert_eq!(receipt["tx_hash"], bytes(original.calc_tx_hash().as_slice()));
    let deployment = &saved["deployment"];
    let first = &tx["inputs"][0];
    let prev = point(&first["previous_output"]);
    assert_eq!(prev, json!({"tx_hash":deployment["tx_hash"],"index":slot}));
    let mut source = cell(&deployment["tx"], slot);
    source["out_point"] = prev;
    source["since"] = json!(number(&first["since"]));
    let inputs = vec![source];
    let outputs: Vec<_> = (0..original.raw().outputs().len()).map(|i| cell(tx, i)).collect();
    let ins = vec!["funding"];
    let outs = match name {
        "original" => vec!["change", "legacy"],
        "cellscript" => vec!["change", "record"],
        "mixed" => vec!["change", "legacy", "record"],
        _ => unreachable!(),
    };
    let unique = &items[0]["deployment"]["script"];
    let native = name != "original";
    let head = outs.len() - 1;
    let mut recipe = json!({"roots":[name],"actions":{(name):{"inputs":ins,"outputs":outs}}});
    let mut roles = vec![];
    if native {
        assert_eq!(outputs[head]["type"], *unique);
        assert_eq!(outputs.iter().filter(|v| v["type"] == *unique).count(), 1);
        recipe["actions"][name]["entry"] = json!({"entry":items[0]["entry"],"location":"output","port":"record",
            "script_role":"type","script":unique});
        for (loc, ports, cells) in [("input", &ins, &inputs), ("output", &outs, &outputs)] {
            for (i, (port, v)) in ports.iter().zip(cells).enumerate() {
                roles.push(json!({"artifact":"unique","name":port,"location":loc,"index":i,"ownership":"shared-read",
                    "expected_lock":v["lock"],"expected_type":v["type"],"cell_commitment":v["cell_commitment"],"exact_capacity":v["capacity"]}));
            }
        }
    }
    let parse = |recipe: Value| serde_json::from_value::<Recipe>(recipe).unwrap().plan().unwrap();
    let plan = parse(recipe.clone());
    let bind = |ports: &[&str], cells: Vec<Value>| {
        assert_eq!(ports.len(), cells.len());
        ports.iter().zip(cells).map(|(port, cell)| (RecipeRole::new(name, *port), cell)).collect()
    };
    let inputs = plan.bind_inputs(bind(&ins, inputs)).unwrap();
    let outputs = plan.bind_outputs(bind(&outs, outputs)).unwrap();
    let deps: Vec<_> = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect();
    let mut dep_claims = vec![];

    if native {
        for (i, d) in deps.iter().enumerate() {
            dep_claims.push(json!({"artifact":"unique","name":format!("dependency-{i}"),"index":i,"cell_dep":d}));
        }
        assert_eq!(deps.last().unwrap(), &items[0]["deployment"]["code_cell_dep"]);
    }
    assert_eq!(original.witnesses().len(), 1);
    let raw = original.witnesses().get(0).unwrap().raw_data();
    let parsed = packed::WitnessArgs::from_slice(&raw).unwrap();
    assert!(parsed.input_type().is_none() && parsed.output_type().is_none());
    let lock = parsed.lock().to_opt().unwrap().raw_data();
    assert_eq!(lock.len(), 65);
    let slots = json!([{"lock":hash(&lock),"lock_bytes":bytes(&lock)}]);
    let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
        "transaction":{"version":number(&tx["version"]),"inputs":inputs,"outputs":outputs,"cell_deps":deps,
            "header_deps":tx["header_deps"],"witnesses":slots,"fee_policy_hash":hash(b"exact-100000000"),
            "change_policy_hash":hash(b"exact-outputs")},
        "roles":roles,"header_deps":[],"cell_deps":dep_claims,"witnesses":[]});
    let mut result = json!({"transaction":name,"node_status":receipt["status"]["status"],"tx_hash":receipt["tx_hash"],
        "signed_sha256":sha(original.as_slice()),"bytes":original.as_slice().len(),"recipe":recipe,
        "witness_bytes":raw.len(),"has_external_type":name!="cellscript"});
    let mut reports = vec![];
    for (mode, item) in ["developer", "architect"].into_iter().zip(items) {
        input["artifacts"] = if native { json!([item]) } else { json!([]) };
        let path = work.join(format!("{name}-{mode}.json"));
        write(&path, &input);
        let check = |p: &Path| {
            if mode == "developer" { check_compiled_protocol_bundle_file(p) } else { check_protocol_bundle_file(p) }
        };
        let admission = check(&path);
        if !native {
            let err = admission.unwrap_err();
            assert!(err.message.contains("ProtocolBundle must contain between 1 and"), "{err:?}");
            result[mode] = json!({"admitted":false,"reason":err.message});
            continue;
        }
        let report = admission.unwrap();
        assert_eq!(report.status, "ok", "{:?}", report.conflicts);
        assert_eq!(report.evidence.metadata_transaction_validation["unique"].status, "ok");
        // The physical input and output cells stay fixed during these controls.
        let probe = work.join("changed.json");
        let mut changed = input.clone();
        let mut signature = decode(&slots[0]["lock_bytes"]);
        signature[0] ^= 1;
        changed["transaction"]["witnesses"][0]["lock_bytes"] = json!(bytes(&signature));
        write(&probe, &changed);
        let error = check(&probe).unwrap_err();
        assert!(error.message.contains("witness[0].lock_bytes does not match"), "{error:?}");
        let mut changed = input.clone();
        changed["transaction"]["cell_deps"].as_array_mut().unwrap().swap(0, 1);
        write(&probe, &changed);
        let conflicts = check(&probe).unwrap().conflicts;
        assert!(conflicts.iter().any(|c| c.code == "PB203"));

        reports.push(report);
    }
    if !native {
        return result;
    }
    let [developer, architect] = reports.as_slice() else { unreachable!() };
    plan.check_compiled_projection(&developer.bundle).unwrap();
    plan.check_bundle(&architect.bundle).unwrap();
    let mut wrong = recipe.clone();
    // The legacy record in a mixed transaction is distinct from this native group.
    wrong["actions"][name]["entry"]["port"] = json!(if name == "mixed" { "legacy" } else { "change" });
    let misplaced = parse(wrong);
    assert!(misplaced.check_compiled_projection(&developer.bundle).is_err());
    assert!(misplaced.check_bundle(&architect.bundle).is_err());
    let dev = serde_json::to_vec(&developer).unwrap();
    let arch = serde_json::to_vec(&architect).unwrap();
    assert_ne!(developer.bundle_hash, architect.bundle_hash);
    assert!(materialize_protocol_bundle_report(&dev).is_err());
    assert!(materialize_compiled_protocol_bundle_report(&dev, &architect.bundle_hash).is_err());
    let (a, da) = materialize_compiled_protocol_bundle_report(&dev, &developer.bundle_hash).unwrap();
    let (b, db) = materialize_protocol_bundle_report(&arch).unwrap();
    assert_eq!(da.script_groups, db.script_groups);
    assert_eq!(da.script_groups.len(), 1);
    assert_eq!(da.artifact_assurance, "compiled-source");
    assert_eq!(db.artifact_assurance, "independent");
    for (mode, tx, ev) in [("developer", a, da), ("architect", b, db)] {
        assert_eq!(tx.data().as_slice(), original.as_slice());
        assert_eq!(ev.raw_transaction_hash, receipt["tx_hash"]);
        assert_eq!(ev.network_chain_id, network["chain_id"]);
        assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
        assert_eq!(ev.fee_shannons, 100_000_000);
        assert_eq!(ev.script_groups[0].script_hash, script_hash(unique));
        assert_eq!(ev.script_groups[0].script_role, "type");
        assert!(ev.script_groups[0].input_indexes.is_empty());
        assert_eq!(ev.script_groups[0].output_indexes.iter().map(|v| v.global_index as usize).collect::<Vec<_>>(), [head]);
        result[mode] = json!({"admitted":true,"assurance":ev.artifact_assurance,
            "fee_shannons":ev.fee_shannons,"materialized_group":ev.script_groups[0]});
    }

    result["controls"] =
        json!({"stale_signature_commitment":true,"cell_dep_order":"PB203","wrong_recipe_port":true,"assurance_mixing":true});
    result
}
