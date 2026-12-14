// SPDX-License-Identifier: MIT
//! Inspect the signed reader group on the same resolved transaction used
//! by the ordinary verifier. This fixture has exactly two output Types.
use super::*;
use ckb_vm::{CoreMachine, Memory};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, rc::Rc};

#[allow(dead_code)]
#[path = "cost_measurement.rs"]
mod cost_measurement;
#[allow(dead_code)]
#[path = "cost_trace.rs"]
mod cost_trace;

const LOAD_CELL_BY_FIELD: u64 = 2081;
const LOAD_CELL_DATA: u64 = 2092;
const OUTPUT: u64 = 2;
const TYPE: u64 = 4;
const TYPE_HASH: u64 = 5;

struct Load {
    pc: u64,
    dest: u64,
    length: u64,
    offset: u64,
    requested: u64,
    slot: usize,
    kind: &'static str,
    bytes: Bytes,
}

pub(super) fn observe(vm: &Vm, tx: &TransactionView, dir: &Path) -> Result<()> {
    let producer = tx.output(0).context("producer")?.type_().to_opt().context("missing producer Type")?;
    let reader = tx.output(1).context("reader")?.type_().to_opt().context("missing reader Type")?;
    let types = [producer.clone(), reader.clone()];
    let data = tx.outputs_data();
    let observed = Rc::new(RefCell::new(Vec::new()));
    let log = observed.clone();
    let mut pending: Option<Load> = None;
    let trace = cost_trace::with_root_observer(
        Box::new(move |machine, pc| {
            let r: [u64; 32] = machine.registers().try_into().unwrap();
            if let Some(load) = pending.take() {
                assert_eq!(pc, load.pc + 4);
                assert_eq!(r[10], 0, "output load failed");
                let length = machine.memory_mut().load_bytes(load.length, 8).unwrap();
                let remaining = u64::from_le_bytes(length.as_ref().try_into().unwrap());
                let start = load.offset.min(load.bytes.len() as u64) as usize;
                let tail = &load.bytes[start..];
                assert_eq!(remaining, tail.len() as u64);
                let copied = remaining.min(load.requested);
                if copied > 0 {
                    let actual = machine.memory_mut().load_bytes(load.dest, copied).unwrap();
                    assert_eq!(actual.as_ref(), &tail[..copied as usize]);
                    log.borrow_mut().push(json!({
                        "pc":load.pc,"kind":load.kind,"index":load.slot,"offset":load.offset,
                        "requested":load.requested,"remaining":remaining,"bytes":hex0x(&actual),
                    }));
                }
            }
            if r[14] != OUTPUT
                || !matches!(r[17], LOAD_CELL_DATA | LOAD_CELL_BY_FIELD)
                || machine.memory_mut().load_bytes(pc, 4).unwrap().as_ref() != 0x73u32.to_le_bytes()
            {
                return;
            }
            let slot = usize::try_from(r[13]).unwrap();
            let (kind, bytes) = match (r[17], r[15]) {
                (LOAD_CELL_DATA, _) => ("data", data.get(slot).unwrap().raw_data()),
                (LOAD_CELL_BY_FIELD, TYPE_HASH) => ("type-hash", types[slot].calc_script_hash().as_bytes()),
                (LOAD_CELL_BY_FIELD, TYPE) => ("type", types[slot].as_bytes()),
                _ => return,
            };
            let length = machine.memory_mut().load_bytes(r[11], 8).unwrap();
            let requested = u64::from_le_bytes(length.as_ref().try_into().unwrap());
            pending = Some(Load { pc, dest: r[10], length: r[11], offset: r[12], requested, slot, kind, bytes });
        }),
        || cost_trace::measure(vm, tx, &reader, ScriptGroupType::Type, LIMIT),
    );
    ensure!(trace.status == "measured" && trace.exit_code == Some(0));
    ensure!(trace.authoritative_cycles.is_some() && trace.authoritative_cycles == trace.stepped_cycles);
    let [root] = trace.vms.as_slice() else { bail!("expected a single reader VM") };
    let elf = fs::read(dir.join("accept.elf"))?;
    ensure!(root.program_sha256 == hex::encode(Sha256::digest(&elf)));
    ensure!(reader.code_hash().as_slice() == ckb_hash(&elf));
    let payload = tx.outputs_data().get(0).context("result data")?.raw_data();
    let report = json!({
        "schema":"unique-cell-result-reads-v1",
        "transaction":hex0x(tx.hash().as_slice()),
        "packed_hash":ckb_hash_hex(tx.data().as_slice()),
        "producer":hex0x(producer.calc_script_hash().as_slice()),
        "reader":hex0x(reader.calc_script_hash().as_slice()),
        "reader_type":hex0x(reader.as_slice()),
        "data_hash":ckb_hash_hex(&payload),
        "reader_sha256":root.program_sha256,
        "cycles":trace.authoritative_cycles,
        "loads":Rc::into_inner(observed).unwrap().into_inner(),
    });
    fs::write(dir.join("reads.json"), serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}
