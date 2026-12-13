// SPDX-License-Identifier: MIT
//! Two independent Type groups share one notice. The standard Lock signs the whole transaction.
use super::*;
use std::path::PathBuf;

pub(super) fn compile(dir: &Path, name: &str, source: &str) -> Result<Vec<u8>> {
    let file = dir.join(format!("{name}.cell"));
    let elf = dir.join(format!("{name}.elf"));
    fs::write(&file, source)?;
    let compiler = std::env::var("CELLC")?;
    ensure!(
        Command::new(&compiler)
            .arg(&file)
            .args(["--target", "riscv64-elf", "--target-profile", "ckb", "--artifact-assurance", "independent", "-o"])
            .arg(&elf)
            .status()?
            .success(),
        "compile {name}"
    );
    ensure!(Command::new(&compiler).arg("verify-artifact").arg(&elf).status()?.success(), "artifact {name}");
    Ok(fs::read(elf)?)
}

pub(super) fn reference(repo: &Path) -> Result<Vec<u8>> {
    let path = repo.join(".deps/upstream/deloyments/mainnet/deloyments/2024-04-03-info.json");
    let deployment: Value = serde_json::from_slice(&fs::read(path)?)?;
    let bytes = decode_hex(deployment["cell_tx"]["outputs_data"][0].as_str().context("published code")?)?;
    ensure!(ckb_hash_hex(&bytes) == "0x2c8c11c985da60b0a330c61a85507416d6382c130ba67f0c47ab071e00aec628");
    Ok(bytes)
}

pub(super) fn run(repo: PathBuf, binary: PathBuf, dir: PathBuf, version: &str, pin: &str) -> Result<()> {
    let bytes = reference(Path::new("."))?;
    let accept = compile(&dir, "accept", include_str!("accept.cell"))?;
    let hashes = [ckb_hash_hex(&bytes), ckb_hash_hex(&accept)];
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let first = &genesis["transactions"][0];
    let base = first["hash"].as_str().context("cellbase")?;
    ensure!(ckb_hash_hex(&decode_hex(first["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let groups = genesis["transactions"][1]["hash"].as_str().context("dep group")?;
    let (key, wallet) = user()?;
    let deployment = deploy(&mut net, base, &[bytes, accept], &wallet)?;
    let producer = type_script(&hashes, &deployment, 2, 0, 0)?;
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(producer.clone())?.into();
    let reader = json!({"hash_type":"data2","code_hash":hashes[1],"args":hex0x(script.calc_script_hash().as_slice())});
    let mut a = output(RECORD, &wallet);
    a["type"] = producer;
    let mut b = output(FUND - RECORD - SHANNONS, &wallet);
    b["type"] = reader;
    let mut tx = transaction(
        &[input(&deployment, 2)],
        vec![a, b],
        vec![hex0x(&1u64.to_le_bytes()), "0x".into()],
        dependencies(&deployment, groups, &[0, 1])?,
        vec!["0x".into()],
        vec![],
    )?;
    sign(&mut tx, 0, &key)?;
    net.dry_run(&tx).context("notice with both groups")?;
    let mut uncoupled = tx.clone();
    uncoupled["outputs_data"][0] = json!(hex0x(&2u64.to_le_bytes()));
    sign(&mut uncoupled, 0, &key)?;
    let alternate = net.dry_run(&uncoupled).context("data is not a derived ID")?;
    let mut rejections = json!({});
    for name in ["absent", "domain", "stale", "duplicate", "substitute"] {
        let mut bad = tx.clone();
        match name {
            "absent" => bad["outputs"][0]["type"] = Value::Null,
            "domain" => bad["outputs"][1]["type"]["args"] = json!(hex0x(&[0; 32])),
            "stale" => {
                let wrong = type_script(&hashes, &deployment, 2, 1, 0)?;
                let stale: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(wrong.clone())?.into();
                bad["outputs"][0]["type"] = wrong;
                bad["outputs"][1]["type"]["args"] = json!(hex0x(stale.calc_script_hash().as_slice()));
            }
            "substitute" => bad["outputs"][0]["type"] = bad["outputs"][1]["type"].clone(),
            "duplicate" => {
                let copy = bad["outputs"][0].clone();
                bad["outputs"][1]["capacity"] = json!(format!("0x{:x}", FUND - 2 * RECORD - SHANNONS));
                bad["outputs"].as_array_mut().unwrap().push(copy);
                bad["outputs_data"].as_array_mut().unwrap().push(json!(hex0x(&1u64.to_le_bytes())));
            }
            _ => unreachable!(),
        }
        sign(&mut bad, 0, &key)?;
        let (slot, artifact, code) = match name {
            "absent" => (1, 1, 12),
            "domain" => (1, 1, 13),
            "stale" => (0, 0, 6),
            "duplicate" => (0, 0, 8),
            "substitute" => (0, 1, 13),
            _ => unreachable!(),
        };
        let source = format!("Outputs[{slot}].Type");
        let expected = tx["outputs"][artifact]["type"]["code_hash"].as_str().context("hash")?;
        let failure = net.dry_run_rejects(&bad, name, Some(&source), Some(expected), Some(code))?;
        rejections[name] = json!({"tx":bad,"rejection":failure});
    }
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    let mut commitments = Vec::new();
    let mut occupied = 0;
    for (o, d) in packed.raw().outputs().into_iter().zip(packed.raw().outputs_data().into_iter()) {
        commitments.push(ckb_hash_hex(&[o.as_slice(), d.as_slice()].concat()));
        let cap = o.occupied_capacity(ckb_types::core::Capacity::bytes(d.raw_data().len())?)?.as_u64();
        ensure!(cap <= u64::from(o.capacity()));
        occupied += cap;
    }
    let input: packed::CellOutput =
        serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(deployment["tx"]["outputs"][2].clone())?.into();
    let w = packed::WitnessArgs::from_slice(&packed.witnesses().get(0).context("witness")?.raw_data())?;
    let lock = w.lock().to_opt().context("lock")?.raw_data();
    ensure!(witness(&lock) == packed.witnesses().get(0).unwrap().raw_data());
    let physical = json!({
         "outputs":commitments, "input":ckb_hash_hex(&[input.as_slice(),packed::Bytes::default().as_slice()].concat()),
         "tx_size_bytes":packed.as_slice().len(),"occupied_capacity_shannons":occupied,
         "lock":ckb_hash_hex(&lock),"lock_bytes":hex0x(&lock),
         "fee_policy_hash":ckb_hash_hex(b"fee:100000000"),"change_policy_hash":ckb_hash_hex(b"change:output-1")
    });
    let receipt = commit(&net, &tx, "publish and read notice")?;
    let record = json!({"ckb":version,"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),
        "network":{"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]},
        "physical":physical,"deployment":deployment,"notice":receipt,"unconstrained_data":{"tx":uncoupled,"cycles":alternate["cycles"]},"rejections":rejections});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&record)? + "\n")?;
    Ok(())
}
