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

pub(super) fn run(repo: PathBuf, binary: PathBuf, dir: PathBuf, version: &str, pin: &str) -> Result<()> {
    let bytes = compile(&dir, "notice", include_str!("notice.cell"))?;
    let producer = json!({"hash_type":"data2","code_hash":ckb_hash_hex(&bytes),"args":hex0x(b"notice/v1")});
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(producer.clone())?.into();
    let hash = script.calc_script_hash();
    let source = include_str!("accept.cell.in").replace("@PRODUCER@", &format!("{:?}", hash.as_slice()));
    let accept = compile(&dir, "accept", &source)?;
    let reader = json!({"hash_type":"data2","code_hash":ckb_hash_hex(&accept),"args":"0x"});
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
    let mut rejections = json!({});
    for name in ["absent", "domain", "stale", "duplicate", "substitute"] {
        let mut bad = tx.clone();
        match name {
            "absent" => bad["outputs"][0]["type"] = Value::Null,
            "domain" => bad["outputs"][0]["type"]["args"] = json!(hex0x(b"notice/v2")),
            "stale" => bad["outputs_data"][0] = json!(hex0x(&2u64.to_le_bytes())),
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
            "stale" => (0, 0, 3),
            "duplicate" => (1, 1, 11),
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
        "physical":physical,"deployment":deployment,"notice":receipt,"rejections":rejections});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&record)? + "\n")?;
    Ok(())
}
