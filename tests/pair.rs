// SPDX-License-Identifier: MIT
//! Compare the archived mainnet Data1 installation with a fresh Data2 deployment.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
#[path = "support/controls.rs"]
mod controls;

use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_hash::new_blake2b,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{Capacity, ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs};

const MAX_CYCLES: u64 = 10_000_000;
const CODE_HASH: &str = "2c8c11c985da60b0a330c61a85507416d6382c130ba67f0c47ab071e00aec628";
const CODE_TX: &str = "67524c01c0cb5492e499c7c7e406f2f9d823e162d6b0cf432eacde0c9808c2ad";
const ORIGINAL_SHA: &str = "c196688793c80c25dc4988b9e88678cbc1902c7acffb5b93a1899dd4a69965c3";

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[derive(Clone, Copy, Default)]
enum Id {
    #[default]
    Correct,
    Corrupt(usize),
    Resize(usize),
    Since,
    OutpointHash,
    OutpointIndex,
    SecondInput,
    GroupIndex,
    BigEndian,
    U32,
}
#[derive(Clone, Copy, Default)]
enum Other {
    #[default]
    None,
    SameArgs,
    Legacy(u32),
}

#[derive(Default)]
struct Case {
    index: u32,
    since: u64,
    previous: u32,
    id: Id,
    data: Vec<u8>,
    witnesses: Vec<Vec<u8>>,
    consume: bool,
    destroy: bool,
    duplicate: bool,
    other: Other,
}

fn cases() -> Vec<(String, Case, i8)> {
    use Id::*;
    let mut list = vec![];
    let mut push = |name: &str, case: Case, exit: i8| list.push((name.to_string(), case, exit));
    let basic = Case::default;
    push("empty", basic(), 0);
    push("token-info", Case { data: b"\x08\x07Bitcoin\x03BTC".to_vec(), ..basic() }, 0);
    push("opaque-data", Case { data: vec![0xff; 4097], ..basic() }, 0);
    push("raw-witnesses", Case { witnesses: vec![vec![0xde, 0xad], vec![], vec![0xaa; 4097]], ..basic() }, 0);
    push("relative-since", Case { since: 0x8000_0000_0000_0001, ..basic() }, 0);
    push("high-outpoint-index", Case { previous: u32::MAX - 1, ..basic() }, 0);
    for index in [1, 2, 17, 255, 256] {
        push(&format!("absolute-output-{index}"), Case { index, ..basic() }, 0);
    }
    push("unrelated-type-same-args", Case { index: 1, other: Other::SameArgs, ..basic() }, 0);
    push("legacy-first", Case { index: 1, other: Other::Legacy(0), ..basic() }, 0);
    push("legacy-last", Case { other: Other::Legacy(1), ..basic() }, 0);
    push("legacy-valid-new-invalid", Case { index: 1, other: Other::Legacy(0), id: Corrupt(9), ..basic() }, 6);
    for (name, id) in [
        ("since", Since),
        ("tx-hash", OutpointHash),
        ("outpoint-index", OutpointIndex),
        ("second-input", SecondInput),
        ("group-index", GroupIndex),
        ("big-endian-output", BigEndian),
        ("narrow-output", U32),
    ] {
        push(&format!("wrong-{name}"), Case { index: 1, id, ..basic() }, 6);
    }
    for n in [0, 1, 19, 21, 32, 256, 4097] {
        push(&format!("args-length-{n}"), Case { id: Resize(n), ..basic() }, 6);
    }
    for i in 0..20 {
        push(&format!("flip-byte-{i}"), Case { id: Corrupt(i), ..basic() }, 6);
    }
    push("duplicate", Case { duplicate: true, ..basic() }, 8);
    push("destroy", Case { consume: true, destroy: true, ..basic() }, 4);
    push("forbidden-input", Case { consume: true, ..basic() }, 7);
    push("invalid-id-before-input", Case { consume: true, id: Corrupt(3), ..basic() }, 6);
    push("duplicate-before-id-and-input", Case { consume: true, duplicate: true, id: Corrupt(3), ..basic() }, 8);
    list
}

fn identifier(inputs: &[packed::CellInput], index: u32, id: Id) -> Bytes {
    let mut input = inputs[0].as_slice().to_vec();
    assert_eq!(input.len(), 44);
    let mut suffix = u64::from(index).to_le_bytes().to_vec();
    match id {
        Id::Since => input[0] ^= 1,
        Id::OutpointHash => input[8] ^= 1,
        Id::OutpointIndex => input[40] ^= 1,
        Id::SecondInput => input = inputs[1].as_slice().to_vec(),
        Id::GroupIndex => suffix.fill(0),
        Id::BigEndian => suffix.reverse(),
        Id::U32 => suffix.truncate(4),
        _ => {}
    }
    let mut state = new_blake2b();
    state.update(&input);
    state.update(&suffix);
    let mut hash = [0; 32];
    state.finalize(&mut hash);
    let mut args = hash[..20].to_vec();
    match id {
        Id::Corrupt(i) => args[i] ^= 1,
        Id::Resize(size) => args.resize(size, 0),
        _ => {}
    }
    args.into()
}

fn cell(lock: &packed::Script, ty: Option<packed::Script>, data: usize) -> packed::CellOutput {
    let output = packed::CellOutput::new_builder().lock(lock.clone()).type_(ty.pack()).build();
    let capacity = output.occupied_capacity(Capacity::bytes(data).unwrap()).unwrap().as_u64();
    output.as_builder().capacity(capacity).build()
}

struct Program {
    bytes: Bytes,
    outpoint: packed::OutPoint,
    hash_type: ScriptHashType,
}
impl Program {
    fn new(elf: Bytes, reference: bool) -> Self {
        let (outpoint, hash_type) = if reference {
            assert_eq!(sha(&elf), ORIGINAL_SHA);
            assert_eq!(hex::encode(packed::CellOutput::calc_data_hash(&elf).as_slice()), CODE_HASH);
            (
                packed::OutPoint::new(packed::Byte32::from_slice(&hex::decode(CODE_TX).unwrap()).unwrap(), 0),
                ScriptHashType::Data1,
            )
        } else {
            (packed::OutPoint::new([0x72; 32].pack(), 0), ScriptHashType::Data2)
        };
        Self { bytes: elf, outpoint, hash_type }
    }

    fn code_cell(&self) -> packed::CellOutput {
        // Match the archived deployment's 20-byte secp Lock on both installations.
        let lock = packed::Script::new_builder()
            .code_hash(
                packed::Byte32::from_slice(
                    &hex::decode("9bd7e06f3ecf4be0f2fcd2188b23f1b9fcc88e5d4b65a8637b17723bbda3cce8").unwrap(),
                )
                .unwrap(),
            )
            .hash_type(ScriptHashType::Type)
            .args(Bytes::from(hex::decode("fd851647600858c78221ccb880252c11813b35bb").unwrap()).pack())
            .build();
        cell(&lock, None, self.bytes.len())
    }

    fn install(&self, ctx: &mut Context) {
        ctx.create_cell_with_out_point(self.outpoint.clone(), self.code_cell(), self.bytes.clone());
    }

    fn script(&self, ctx: &mut Context, args: Bytes) -> packed::Script {
        ctx.build_script_with_hash_type(&self.outpoint, self.hash_type, args).unwrap()
    }
    fn facts(&self) -> Value {
        let shannons = u64::from(self.code_cell().capacity());
        assert_eq!(shannons, (self.bytes.len() as u64 + 61) * 100_000_000);
        json!({"elf_bytes":self.bytes.len(),"elf_sha256":sha(&self.bytes),"hash_type":format!("{:?}",self.hash_type),
            "code_hash":hex::encode(packed::CellOutput::calc_data_hash(&self.bytes).as_slice()),"code_cell_shannons":shannons})
    }
}

// Hash transaction fields, witnesses and resolved inputs after removing only
// the tested deployment. The ordinary and legacy script identities stay intact.
fn fixture_hash(ctx: &Context, tx: &TransactionView, selected: &packed::Script, code: Option<&packed::OutPoint>) -> String {
    let neutral = |output: packed::CellOutput| {
        if output.type_().to_opt().as_ref() != Some(selected) {
            return output;
        }
        let ty = packed::Script::new_builder().args(selected.args()).build();
        output.as_builder().type_(Some(ty).pack()).build()
    };
    let outputs = tx.outputs().into_iter().map(neutral).collect();
    let deps = tx
        .cell_deps_iter()
        .map(|dep| {
            if Some(&dep.out_point()) == code {
                dep.as_builder().out_point(packed::OutPoint::default()).build()
            } else {
                dep
            }
        })
        .collect();
    let normalized = tx.as_advanced_builder().set_outputs(outputs).set_cell_deps(deps).build();
    let mut digests = vec![sha(normalized.data().as_slice())];
    for point in tx.input_pts_iter() {
        let (input, data) = ctx.get_cell(&point).unwrap();
        digests.push(sha(neutral(input).as_slice()));
        digests.push(sha(&data));
    }
    sha(digests.concat().as_bytes())
}

fn measure(ctx: &Context, tx: &TransactionView, ty: &packed::Script, program: &Program, exit: i8) -> Value {
    let trace = cost_trace::measure(ctx, tx, ty, ScriptGroupType::Type, MAX_CYCLES);
    assert_eq!(trace.status, "measured", "{:?}", trace.unavailable_reason);
    assert_eq!(trace.exit_code, Some(exit));
    let [vm] = trace.vms.as_slice() else { panic!("expected one VM") };
    assert_eq!(vm.program_sha256, sha(&program.bytes));
    assert_eq!(vm.vm_version, if program.hash_type == ScriptHashType::Data1 { 1 } else { 2 });
    assert_eq!(trace.authoritative_cycles, trace.stepped_cycles);
    json!({"group_cycles":trace.authoritative_cycles.unwrap(),"exit":exit,
        "stack_bytes":vm.observed_stack_bytes, "touched_bytes":vm.touched_guest_page_bytes,
        "script_hash":hex::encode(ty.calc_script_hash().as_slice())})
}

fn execute(case: &Case, exit: i8, program: &Program, reference: &Program, native: &Program) -> (Value, Value) {
    let mut ctx = Context::new_with_deterministic_rng();
    let always = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let lock = ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, Bytes::new()).unwrap();
    let mixed = matches!(case.other, Other::Legacy(_));
    if mixed {
        reference.install(&mut ctx);
        native.install(&mut ctx);
    } else {
        program.install(&mut ctx);
    }
    let inputs = [(1, case.previous, case.since), (2, 0, 0)].map(|(tag, index, since)| {
        packed::CellInput::new_builder().previous_output(packed::OutPoint::new([tag; 32].pack(), index)).since(since).build()
    });
    let args = identifier(&inputs, case.index, case.id);
    let selected = program.script(&mut ctx, args.clone());
    let mut builder = TransactionBuilder::default();
    let mut balance = 0u64;
    for (i, input) in inputs.iter().enumerate() {
        let ty = (i == 1 && case.consume).then(|| selected.clone());
        let mut source = cell(&lock, ty, 0);
        if i == 0 {
            source = source.as_builder().capacity(100_000 * 100_000_000u64).build();
        }
        balance += u64::from(source.capacity());
        ctx.create_cell_with_out_point(input.previous_output(), source, Bytes::new());
        builder = builder.input(input.clone());
    }
    // Mixed fixtures include the same two code dependencies on both sides.
    // Only the primary output's deployment changes. The second stays Data1.
    if mixed {
        for code in [reference, native] {
            builder = builder.cell_dep(packed::CellDep::new_builder().out_point(code.outpoint.clone()).build());
        }
    }
    let mut legacy = None;
    let last = match case.other {
        Other::Legacy(index) => index.max(case.index),
        _ => case.index + u32::from(case.duplicate),
    };
    if !case.destroy {
        for i in 0..=last {
            let (ty, data) = if i == case.index || case.duplicate {
                (Some(selected.clone()), Bytes::copy_from_slice(&case.data))
            } else {
                let other = match case.other {
                    Other::SameArgs => ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, args.clone()),
                    Other::Legacy(index) if index == i => {
                        legacy = Some(reference.script(&mut ctx, identifier(&inputs, i, Id::Correct)));
                        legacy.clone()
                    }
                    _ => None,
                };
                (other, Bytes::new())
            };
            let output = cell(&lock, ty, data.len());
            balance = balance.checked_sub(output.capacity().unpack()).unwrap();
            builder = builder.output(output).output_data(data.pack());
        }
    }
    let change = cell(&lock, None, 0).as_builder().capacity(balance - 10_000).build();
    assert!(u64::from(change.capacity()) >= u64::from(cell(&lock, None, 0).capacity()));
    builder = builder.output(change).output_data(Bytes::new().pack());
    for w in &case.witnesses {
        builder = builder.witness(Bytes::copy_from_slice(w).pack());
    }
    let tx = ctx.complete_tx(builder.build());
    let whole = ctx.verify_tx(&tx, MAX_CYCLES);
    assert_eq!(whole.is_ok(), exit == 0, "{whole:?}");
    let mut result = measure(&ctx, &tx, &selected, program, exit);
    result["transaction_cycles"] = json!(whole.ok());
    let secondary = legacy.map(|ty| measure(&ctx, &tx, &ty, reference, 0));
    let normalized = fixture_hash(&ctx, &tx, &selected, (!mixed).then_some(&program.outpoint));
    if let Some(group) = secondary {
        result["legacy_group"] = group;
    }
    let common = json!({"fixture_sha256":normalized,"tx_bytes":tx.data().as_slice().len(),
        "args_bytes":args.len(),"args_sha256":sha(&args)});
    (common, result)
}

#[test]
fn paired_execution() {
    let reference = Program::new(fs::read("target/reference/unique-type").unwrap().into(), true);
    let native = Program::new(fs::read("target/artifacts/unique.elf").unwrap().into(), false);
    assert_ne!(native.bytes, reference.bytes);
    let control =
        Program { bytes: reference.bytes.clone(), outpoint: reference.outpoint.clone(), hash_type: ScriptHashType::Data2 };
    let mut seen = BTreeSet::new();
    let mut rows = vec![];
    for (name, case, exit) in cases() {
        eprintln!("{name}");
        let (common, upstream) = execute(&case, exit, &reference, &reference, &native);
        let (other, cellscript) = execute(&case, exit, &native, &reference, &native);
        let (same_vm, rust_data2) = execute(&case, exit, &control, &reference, &native);
        assert_eq!(common, same_vm, "{name}");
        assert_eq!(common, other, "{name}");
        assert_eq!(upstream["legacy_group"]["script_hash"], cellscript["legacy_group"]["script_hash"]);
        assert!(seen.insert(common["fixture_sha256"].as_str().unwrap().to_owned()), "repeated {name}");
        rows.push(json!({"case":name,"fixture":common,"upstream":upstream,"cellscript":cellscript,"rust_data2":rust_data2}));
    }
    assert_eq!(rows.len(), 54);
    let results = json!({"upstream":reference.facts(),"rust_data2":control.facts(),"cellscript":native.facts(),"rows":rows});
    snapshot("results", &results);
}

fn snapshot(name: &str, results: &Value) {
    let actual = serde_json::to_string_pretty(results).unwrap() + "\n";
    fs::write(format!("target/{name}.json"), &actual).unwrap();
    let expected = fs::read(format!("docs/{name}.json")).expect("missing frozen file");
    assert_eq!(sha(actual.as_bytes()), sha(&expected), "inspect target/{name}.json for changes");
}
// The legacy input here is a real output of a previous verified fixture.
// Recomputing an ID for the new deployment cannot retire the old cell.
#[test]
fn legacy_creation_and_spend() {
    let reference = Program::new(fs::read("target/reference/unique-type").unwrap().into(), true);
    let native = Program::new(fs::read("target/artifacts/unique.elf").unwrap().into(), false);
    let mut ctx = Context::new_with_deterministic_rng();
    reference.install(&mut ctx);
    native.install(&mut ctx);
    let always = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let lock = ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, Bytes::new()).unwrap();
    let funding = packed::OutPoint::new([0x20; 32].pack(), 0);
    let budget = 1000 * 100_000_000u64;
    let fee = 10_000;
    let cash = cell(&lock, None, 0).as_builder().capacity(budget).build();
    ctx.create_cell_with_out_point(funding.clone(), cash, Bytes::new());
    let input = packed::CellInput::new_builder().previous_output(funding).build();
    let old_id = identifier(std::slice::from_ref(&input), 0, Id::Correct);
    let old_type = reference.script(&mut ctx, old_id.clone());
    let payload = Bytes::from_static(b"opaque record");
    let output = cell(&lock, Some(old_type.clone()), payload.len()).as_builder().capacity(budget - fee).build();
    let creation = ctx
        .complete_tx(TransactionBuilder::default().input(input).output(output.clone()).output_data(payload.pack()).build());
    let creation_cycles = ctx.verify_tx(&creation, MAX_CYCLES).unwrap();
    let verified = measure(&ctx, &creation, &old_type, &reference, 0);
    let outpoint = packed::OutPoint::new(creation.hash(), 0);
    ctx.create_cell_with_out_point(outpoint.clone(), output, payload.clone());
    let spend = packed::CellInput::new_builder().previous_output(outpoint).build();
    let new_id = identifier(std::slice::from_ref(&spend), 0, Id::Correct);
    assert_ne!(old_id, new_id);
    let mut attempts = vec![];
    for (mode, args, exit) in [("reuse", old_id, 6), ("recompute", new_id, 0)] {
        let new_type = native.script(&mut ctx, args);
        let successor = cell(&lock, Some(new_type.clone()), payload.len()).as_builder().capacity(budget - 2 * fee).build();
        let tx = ctx.complete_tx(
            TransactionBuilder::default().input(spend.clone()).output(successor).output_data(payload.pack()).build(),
        );
        assert!(ctx.verify_tx(&tx, MAX_CYCLES).is_err());
        attempts.push(json!({"id":mode,"tx_sha256":sha(tx.data().as_slice()),"whole_accepted":false,
            "old_input":measure(&ctx,&tx,&old_type,&reference,4),
            "new_output":measure(&ctx,&tx,&new_type,&native,exit)}));
    }
    snapshot(
        "legacy",
        &json!({"creation":{"tx_sha256":sha(creation.data().as_slice()),"transaction_cycles":creation_cycles,"group":verified},
        "spends":attempts}),
    );
}
