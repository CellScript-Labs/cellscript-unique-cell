// SPDX-License-Identifier: MIT
//! Isolated local CKB transactions. Shared signing and node helpers adapted
//! from the MIT CellScript iCKB research harness, see NOTICE.md.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

fn user() -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":SECP,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

fn witness(signature: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder().lock(Some(Bytes::copy_from_slice(signature)).pack()).build().as_slice().to_vec()
}

// Each signed transaction has one secp input in its group and no extra witnesses.
fn sign(tx: &mut Value, index: usize, key: &SecretKey) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    ensure!(rpc.inputs.len() == 1 && rpc.witnesses.len() == 1 && index == 0);
    let packed: packed::Transaction = rpc.into();
    let empty = witness(&[0; 65]);
    let mut preimage = packed.calc_tx_hash().as_slice().to_vec();
    preimage.extend((empty.len() as u64).to_le_bytes());
    preimage.extend(empty);
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, bytes) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut sig = bytes.to_vec();
    sig.push(i32::from(id) as u8);
    tx["witnesses"][index] = json!(hex0x(&witness(&sig)));
    Ok(())
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn build(inputs: &[Value], outputs: Vec<Value>, deps: Vec<Value>) -> Result<Value> {
    let data = vec!["0x".into(); outputs.len()];
    transaction(inputs, outputs, data, deps, vec!["0x".into(); inputs.len()], vec![])
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            let block = net.get_block(state["block_hash"].as_str().context("block hash")?)?;
            let txs = block["transactions"].as_array().context("transactions")?;
            ensure!(txs.len() == 2 && txs[1]["hash"] == hash);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx,
                "header":block["header"],"cellbase":txs[0]}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
const HASHES: [&str; 2] = [
    "0x2c8c11c985da60b0a330c61a85507416d6382c130ba67f0c47ab071e00aec628",
    "0x35ee8fa7b82f72bc509080cf0729610ac78ffee312d5493ce0f4f1f3f0975235",
];
const FUND: u64 = 1001 * SHANNONS;
const RECORD: u64 = 200 * SHANNONS;
const DATA: &str = "0x0807426974636f696e03425443";
const MODES: [(&str, &[usize]); 3] = [("original", &[0]), ("cellscript", &[1]), ("mixed", &[0, 1])];

fn binaries(root: &Path, research: bool) -> Result<[Vec<u8>; 2]> {
    let file = if research { "target/admission-review/unique.elf" } else { "target/artifacts/unique.elf" };
    let code = [fs::read(root.join("target/reference/unique-type"))?, fs::read(root.join(file))?];
    ensure!(ckb_hash_hex(&code[0]) == HASHES[0]);
    if research {
        ensure!(sha256_hex(&code[1]) == "0x4e3fb7401b7378995a2978dedfc4be3aea7a1619d5b20bb00215e0465755e5a5");
    } else {
        ensure!(ckb_hash_hex(&code[1]) == HASHES[1]);
    }
    Ok(code)
}

fn deploy(net: &mut CkbDevnet, base: &str, code: &[Vec<u8>; 2], wallet: &Value) -> Result<Value> {
    let always = always_success_lock("0x");
    let caps = code.each_ref().map(|v| (v.len() as u64 + 100) * SHANNONS);
    let need = caps.iter().sum::<u64>() + 3 * FUND;
    let funding = net.collect_spendable(need + 1000 * SHANNONS)?;
    let mut outputs = caps.map(|cap| output(cap, &always)).to_vec();
    outputs.extend(vec![output(FUND, wallet); 3]);
    outputs.push(output(funding["total_capacity"].as_u64().context("funding")? - need, &always));
    let mut tx = build(funding_cells(&funding), outputs, vec![always_success_dep(base)])?;
    for (i, bytes) in code.iter().enumerate() {
        tx["outputs_data"][i] = json!(hex0x(bytes));
    }
    commit(net, &tx, "deploy both programs and fund three wallet inputs")
}

fn type_script(hashes: &[String; 2], parent: &Value, input_index: u64, output_index: u64, program: usize) -> Result<Value> {
    let point: packed::OutPoint =
        serde_json::from_value::<ckb_jsonrpc_types::OutPoint>(out_point(committed_transaction_hash(parent)?, input_index))?
            .into();
    let first = packed::CellInput::new_builder().previous_output(point).build();
    let mut preimage = first.as_slice().to_vec();
    preimage.extend(output_index.to_le_bytes());
    let args = hex0x(&ckb_hash(&preimage)[..20]);
    Ok(json!({"code_hash":hashes[program],"hash_type":(["data1","data2"][program]),"args":args}))
}

fn dependencies(deploy: &Value, groups: &str, programs: &[usize]) -> Result<Vec<Value>> {
    let mut deps = vec![json!({"dep_type":"dep_group","out_point":out_point(groups,0)})];
    for i in programs {
        deps.push(json!({"dep_type":"code","out_point":out_point(committed_transaction_hash(deploy)?,*i as u64)}));
    }
    Ok(deps)
}

fn creation(hashes: &[String; 2], deploy: &Value, groups: &str, slot: usize, programs: &[usize]) -> Result<Value> {
    let owner = &deploy["tx"]["outputs"][slot]["lock"];
    let mut outputs = vec![output(FUND - SHANNONS - RECORD * programs.len() as u64, owner)];
    let mut data = vec!["0x".to_string()];
    for (i, program) in programs.iter().enumerate() {
        let mut item = output(RECORD, owner);
        item["type"] = type_script(hashes, deploy, slot as u64, (i + 1) as u64, *program)?;
        outputs.push(item);
        data.push(DATA.into());
    }
    transaction(
        &[input(deploy, slot as u64)],
        outputs,
        data,
        dependencies(deploy, groups, programs)?,
        vec!["0x".into()],
        vec![],
    )
}

fn stale_id(hashes: &[String; 2], unsigned: &Value, deploy: &Value, slot: usize, programs: &[usize]) -> Result<Value> {
    let mut tx = unsigned.clone();
    let last = programs.len();
    // The index zero preimage would be correct only at absolute index zero.
    tx["outputs"][last]["type"] = type_script(hashes, deploy, slot as u64, 0, programs[last - 1])?;
    Ok(tx)
}

fn duplicate(unsigned: &Value) -> Value {
    let mut tx = unsigned.clone();
    tx["outputs"][0]["capacity"] = json!(format!("0x{:x}", FUND - SHANNONS - 2 * RECORD));
    tx["outputs"].as_array_mut().unwrap().push(unsigned["outputs"][1].clone());
    tx["outputs_data"].as_array_mut().unwrap().push(json!(DATA));
    tx
}

fn successor(hashes: &[String; 2], deploy: &Value, groups: &str, parent: &Value, destination: usize) -> Result<Value> {
    let owner = &parent["tx"]["outputs"][1]["lock"];
    let mut output = output(RECORD - SHANNONS, owner);
    output["type"] = type_script(hashes, parent, 1, 0, destination)?;
    transaction(
        &[input(parent, 1)],
        vec![output],
        vec![DATA.into()],
        dependencies(deploy, groups, &[0, 1])?,
        vec!["0x".into()],
        vec![],
    )
}

fn reject(net: &CkbDevnet, tx: &Value, label: &str, source: &str, code: &str, exit: i64) -> Result<Value> {
    let mut record = net.dry_run_rejects(tx, label, Some(source), Some(code), Some(exit))?;
    record["tx"] = tx.clone();
    record["expected_exit"] = json!(exit);
    Ok(record)
}

fn run(net: &mut CkbDevnet, genesis: &Value, code: &[Vec<u8>; 2]) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let cellbase = base["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("dep group")?;
    ensure!(ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let (key, wallet) = user()?;
    let mut deployment = deploy(net, cellbase, code, &wallet)?;
    let hashes = code.each_ref().map(|v| ckb_hash_hex(v));
    let mut rows = json!({});
    for (offset, (name, programs)) in MODES.iter().copied().enumerate() {
        let slot = 2 + offset;
        let mut tx = creation(&hashes, &deployment, groups, slot, programs)?;
        let mut denied = vec![reject(net, &tx, "missing signature", "Inputs[0].Lock", SECP, -2)?];
        let mut bad = stale_id(&hashes, &tx, &deployment, slot, programs)?;
        sign(&mut bad, 0, &key)?;
        let last = programs.len();
        denied.push(reject(net, &bad, "wrong index", &format!("Outputs[{last}].Type"), &hashes[programs[last - 1]], 6)?);
        if last == 1 {
            let mut duplicated = duplicate(&tx);
            sign(&mut duplicated, 0, &key)?;
            denied.push(reject(net, &duplicated, "duplicate", "Outputs[1].Type", &hashes[programs[0]], 8)?);
        }
        sign(&mut tx, 0, &key)?;
        let receipt = commit(net, &tx, name)?;
        if last == 1 {
            let mut spend = successor(&hashes, &deployment, groups, &receipt, 1 - programs[0])?;
            sign(&mut spend, 0, &key)?;
            denied.push(reject(net, &spend, "cross-deployment spend", "Inputs[0].Type", &hashes[programs[0]], 4)?);
            net.wait_live_cell(committed_transaction_hash(&receipt)?, 1)?;
        }
        rows[name] = json!({"creation":receipt,"rejections":denied});
    }
    // Reinsert these exact bytes from the checked local programs on replay.
    for (i, elf) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(elf)});
    }
    Ok(json!({"deployment":deployment,"genesis_cellbase":cellbase,"genesis_dep_groups":groups,"trials":rows}))
}

fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "wrong version");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let research = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--admission") => true,
        _ => bail!("unknown deployment"),
    };
    let code = binaries(Path::new("."), research)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let run = run(&mut net, &genesis, &code)?;
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),"network":network,"run":run});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;
