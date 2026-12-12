// SPDX-License-Identifier: MIT
//! Recover wallet signatures, rebuild commitments and replay every signed path.
//! Adapted from the MIT iCKB local replay utilities, see NOTICE.md.
use super::*;
use cost_measurement::{CycleObservation, measure_group};
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};

pub(super) fn verify_signature(receipt: &Value, index: usize, source: &Value, output: usize) -> Result<()> {
    let tx = &receipt["tx"];
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(tx["inputs"][index]["previous_output"] == out_point(committed_transaction_hash(source)?, output as u64));
    ensure!(packed.raw().inputs().len() == packed.witnesses().len());
    let witness_args = packed::WitnessArgs::from_slice(&packed.witnesses().get(index).unwrap().raw_data())?;
    let bytes = witness_args.lock().to_opt().context("signature missing")?.raw_data();
    ensure!(bytes.len() == 65 && witness_args.as_slice() == witness(&bytes));
    let sig = RecoverableSignature::from_compact(&bytes[..64], RecoveryId::try_from(i32::from(bytes[64]))?)?;
    let placeholder = witness(&[0; 65]);
    let mut data = packed.calc_tx_hash().as_slice().to_vec();
    data.extend((placeholder.len() as u64).to_le_bytes());
    data.extend(placeholder);
    let digest = Message::from_digest(ckb_hash(&data));
    let public = Secp256k1::new().recover_ecdsa(&digest, &sig)?;
    let lock = &source["tx"]["outputs"][output]["lock"];
    ensure!(lock["hash_type"] == "data");
    ensure!(lock["args"] == hex0x(&ckb_hash(&public.serialize())[..20]));
    ensure!(lock["code_hash"] == "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649");
    Ok(())
}

pub(super) fn unpack(raw: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(raw.clone())?.into())
}

pub(super) fn insert(vm: &mut Vm, raw: &Value, receipt: &Value) -> Result<packed::Transaction> {
    let tx = unpack(raw)?;
    let hash = tx.calc_tx_hash();
    ensure!(receipt["tx_hash"] == hex0x(hash.as_slice()));
    for (i, cell) in tx.raw().outputs().into_iter().enumerate() {
        let out = packed::OutPoint::new(hash.clone(), u32::try_from(i)?);
        ensure!(vm.get_cell(&out).is_none());
        let data = tx.raw().outputs_data().get(i).context("output data")?.raw_data();
        vm.create_cell_with_out_point(out, cell, data);
    }
    Ok(tx)
}

use ckb_testtool::{ckb_chain_spec::ChainSpec, ckb_script::ScriptGroupType, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis =
        ChainSpec::load_from(&resource).and_then(|spec| spec.build_genesis()).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}

fn replay_groups(vm: &Vm, name: &str, receipt: &Value, tx: &TransactionView) -> Result<()> {
    let total = vm.verify_tx(tx, LIMIT)?;
    ensure!(receipt["cycles"] == format!("0x{total:x}"));
    let mut costs = Vec::new();
    let mut inputs = Vec::new();
    let mut locks = Vec::new();
    for input in tx.inputs() {
        let cell = vm.get_cell(&input.previous_output()).context("parent cell")?.0;
        if !locks.contains(&cell.lock()) {
            locks.push(cell.lock());
        }
        inputs.push(cell);
    }
    let mut types = Vec::new();
    for cell in inputs.into_iter().chain(tx.outputs()) {
        if let Some(script) = cell.type_().to_opt()
            && !types.contains(&script)
        {
            types.push(script);
        }
    }
    let groups = locks.iter().map(|s| (s, ScriptGroupType::Lock)).chain(types.iter().map(|s| (s, ScriptGroupType::Type)));
    for (script, role) in groups {
        let measured = measure_group(vm, tx, script, role, LIMIT);
        let CycleObservation::Measured { cycles, exit_code: 0 } = measured.observation else {
            bail!("unexpected {name} group result {measured:?}");
        };
        costs.push(cycles);
    }
    ensure!(costs.iter().sum::<u64>() == total);
    eprintln!("{name} {} {costs:?} = {total}", receipt["tx_hash"]);
    Ok(())
}

fn matches_body(tx: &Value, mut expected: Value) -> Result<()> {
    expected["witnesses"] = tx["witnesses"].clone();
    ensure!(*tx == expected, "unexpected transaction body");
    Ok(())
}

fn verify_rejections(
    hashes: &[String; 2],
    vm: &Vm,
    deployment: &Value,
    groups: &str,
    slot: usize,
    programs: &[usize],
    trial: &Value,
) -> Result<()> {
    let signed = &trial["creation"];
    let fresh = creation(hashes, deployment, groups, slot, programs)?;
    let last = programs.len();
    let mut checks = vec![
        ("missing signature", fresh.clone(), -2i8),
        ("wrong index", stale_id(hashes, &fresh, deployment, slot, programs)?, 6),
    ];
    if last == 1 {
        checks.push(("duplicate", duplicate(&fresh), 8));
        checks.push(("cross-deployment spend", successor(hashes, deployment, groups, signed, 1 - programs[0])?, 4));
    }
    let records = trial["rejections"].as_array().context("rejections")?;
    ensure!(records.len() == checks.len());
    for (receipt, (label, expected, exit)) in records.iter().zip(checks) {
        ensure!(receipt["label"] == label && receipt["status"] == "rejected" && receipt["matched_expected"] == true);
        ensure!(receipt["expected_exit"] == exit && receipt["expected"]["error_code"] == exit);
        let tx = &receipt["tx"];
        matches_body(tx, expected.clone())?;
        let transaction = unpack(tx)?.into_view();
        let role = if exit == -2 { ScriptGroupType::Lock } else { ScriptGroupType::Type };
        let (source, script) = match exit {
            -2 => {
                ensure!(*tx == expected);
                (
                    "Inputs[0].Lock".into(),
                    vm.get_cell(&transaction.inputs().get(0).unwrap().previous_output()).context("wallet")?.0.lock(),
                )
            }
            4 => {
                verify_signature(receipt, 0, signed, 1)?;
                let cell =
                    vm.get_cell(&transaction.inputs().get(0).unwrap().previous_output()).context("immutable parent")?.0;
                let successor = transaction.outputs().get(0).unwrap().type_().to_opt().context("successor Type")?;
                let group = measure_group(vm, &transaction, &successor, ScriptGroupType::Type, LIMIT);
                ensure!(matches!(group.observation, CycleObservation::Measured { exit_code: 0, .. }));
                ("Inputs[0].Type".into(), cell.type_().to_opt().context("parent Type")?)
            }
            _ => {
                verify_signature(receipt, 0, deployment, slot)?;
                (
                    format!("Outputs[{last}].Type"),
                    transaction.outputs().get(last).unwrap().type_().to_opt().context("invalid Type")?,
                )
            }
        };
        let code = hex0x(script.code_hash().as_slice());
        ensure!(receipt["expected"]["source"] == source && receipt["expected"]["data_hash"] == code);
        let reason = receipt["reason"].as_str().context("rejection reason")?;
        ensure!(reason.contains(&source) && reason.contains(&code[2..]) && reason.contains(&format!("error code {exit} ")));
        let group = measure_group(vm, &transaction, &script, role, LIMIT);
        ensure!(matches!(group.observation,CycleObservation::Measured{exit_code,..} if exit_code==exit));
        ensure!(vm.verify_tx(&transaction, LIMIT).is_err());
    }
    Ok(())
}

fn replay(report: &Value, research: bool) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let run = &report["run"];
    let revision = include_str!("../ckb.rev").trim();
    ensure!(
        report["revision"] == revision
            && report["ckb"].as_str().context("version")?.starts_with(&format!("ckb 0.207.0 ({} ", &revision[..7]))
    );
    ensure!(decode_hex(report["binary_sha256"].as_str().context("binary identity")?)?.len() == 32);
    let mut vm = genesis(root, &report["network"], run)?;
    let groups = run["genesis_dep_groups"].as_str().context("dep groups")?;
    let code = binaries(root, research)?;
    let hashes = code.each_ref().map(|v| ckb_hash_hex(v));
    let deployment = &run["deployment"];
    let mut raw = deployment["tx"].clone();
    for (i, elf) in code.iter().enumerate() {
        ensure!(raw["outputs_data"][i] == json!({"sha256":sha256_hex(elf)}));
        raw["outputs_data"][i] = json!(hex0x(elf));
        ensure!(raw["outputs"][i] == output((elf.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
    }
    let wallet = &raw["outputs"][2]["lock"];
    ensure!(wallet["code_hash"] == SECP && wallet["hash_type"] == "data");
    for index in 2..5 {
        ensure!(raw["outputs"][index] == output(FUND, wallet));
    }
    let mut height = block(deployment, &insert(&mut vm, &raw, deployment)?.into_view())?.number();
    ensure!(run["trials"].as_object().context("trials")?.len() == 3);
    for (offset, (name, programs)) in MODES.iter().copied().enumerate() {
        let slot = offset + 2;
        let trial = &run["trials"][name];
        let receipt = &trial["creation"];
        matches_body(&receipt["tx"], creation(&hashes, deployment, groups, slot, programs)?)?;
        verify_signature(receipt, 0, deployment, slot)?;
        let tx = insert(&mut vm, &receipt["tx"], receipt)?.into_view();
        let header = block(receipt, &tx)?;
        ensure!(header.number() > height);
        height = header.number();
        replay_groups(&vm, name, receipt, &tx)?;
        verify_rejections(&hashes, &vm, deployment, groups, slot, programs, trial)?;
    }
    Ok(())
}

fn archived() -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/signed.json"))?)?)
}

#[test]
fn published_receipts() -> Result<()> {
    replay(&archived()?, false)
}

#[test]
fn reject_changed_evidence() -> Result<()> {
    let saved = archived()?;
    for path in [
        "/run/deployment/tx/outputs_data/0/sha256",
        "/run/trials/original/creation/header/hash",
        "/run/trials/cellscript/creation/tx/witnesses/0",
        "/run/trials/mixed/creation/tx/outputs/2/type/args",
        "/run/trials/original/rejections/3/expected/error_code",
    ] {
        let mut altered = saved.clone();
        *altered.pointer_mut(path).context("expected receipt field")? = json!("0x00");
        ensure!(replay(&altered, false).is_err(), "accepted altered field {path}");
    }
    Ok(())
}

#[test]
#[ignore = "local node run"]
fn replay_fresh_chain() -> Result<()> {
    let run = std::env::var("RUN_DIR")?;
    replay(
        &serde_json::from_slice(&fs::read(Path::new(&run).join("signed.json"))?)?,
        std::env::var_os("UNIQUE_RESEARCH").is_some(),
    )
}
