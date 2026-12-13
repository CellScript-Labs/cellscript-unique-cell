// SPDX-License-Identifier: MIT
#[test]
fn notice_groups() -> Result<()> {
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let record: Value = serde_json::from_slice(&fs::read(dir.join("signed.json"))?)?;
    let deploy = &record["deployment"];
    let signed = &record["notice"];
    let run = json!({
        "genesis_cellbase":deploy["tx"]["cell_deps"][0]["out_point"]["tx_hash"],
        "genesis_dep_groups":signed["tx"]["cell_deps"][0]["out_point"]["tx_hash"]
    });
    let mut vm = genesis(&Path::new("..").canonicalize()?, &record["network"], &run)?;
    let deployed = insert(&mut vm, &deploy["tx"], deploy)?.into_view();
    block(deploy, &deployed)?;
    let tx = insert(&mut vm, &signed["tx"], signed)?.into_view();
    block(signed, &tx)?;
    ensure!(tx.inputs().len() == 1 && tx.outputs().len() == 2);
    ensure!(tx.cell_deps().len() == 3);
    let original = producer::reference(&Path::new("..").canonicalize()?)?;
    let accept = producer::compile(&dir, "accept", include_str!("accept.cell"))?;
    let script = tx.output(0).unwrap().type_().to_opt().unwrap();
    let mut bytes = tx.inputs().get(0).unwrap().as_slice().to_vec();
    bytes.extend(0u64.to_le_bytes());
    ensure!(script.args().raw_data().as_ref() == &ckb_hash(&bytes)[..20]);
    ensure!(
        tx.output(1).unwrap().type_().to_opt().unwrap().args().raw_data().as_ref() == script.calc_script_hash().as_slice()
    );
    for (i, bytes) in [original, accept].into_iter().enumerate() {
        ensure!(deployed.outputs_data().get(i).unwrap().raw_data() == bytes);
        ensure!(tx.cell_deps().get(i + 1).unwrap().out_point() == packed::OutPoint::new(deployed.hash(), i as u32));
        ensure!(tx.output(i).unwrap().type_().to_opt().unwrap().code_hash().as_slice() == ckb_hash(&bytes));
    }
    verify_signature(signed, 0, deploy, 2)?;
    replay_groups(&vm, "notice", signed, &tx)?;
    let alternate = &record["unconstrained_data"];
    verify_signature(alternate, 0, deploy, 2)?;
    let changed = unpack(&alternate["tx"])?.into_view();
    let mut expected = signed["tx"].clone();
    expected["outputs_data"][0] = json!(hex0x(&2u64.to_le_bytes()));
    expected["witnesses"] = alternate["tx"]["witnesses"].clone();
    ensure!(expected == alternate["tx"]);
    ensure!(
        vm.verify_tx(&changed, LIMIT)?
            == u64::from_str_radix(alternate["cycles"].as_str().context("cycles")?.trim_start_matches("0x"), 16)?
    );
    for (name, slot, exit) in
        [("absent", 1, 12), ("domain", 1, 13), ("stale", 0, 6), ("duplicate", 0, 8), ("substitute", 0, 13)]
    {
        let case = &record["rejections"][name];
        verify_signature(case, 0, deploy, 2)?;
        let bad = unpack(&case["tx"])?.into_view();
        ensure!(
            bad.inputs().as_slice() == tx.inputs().as_slice() && bad.cell_deps().as_slice() == tx.cell_deps().as_slice()
        );
        let script = bad.output(slot).unwrap().type_().to_opt().context("Type")?;
        let group = measure_group(&vm, &bad, &script, ScriptGroupType::Type, LIMIT);
        ensure!(matches!(group.observation,CycleObservation::Measured{exit_code,..} if exit_code==exit));
        ensure!(vm.verify_tx(&bad, LIMIT).is_err());
        let reason = case["rejection"]["reason"].as_str().context("reason")?;
        ensure!(
            reason.contains(&format!("Outputs[{slot}].Type"))
                && reason.contains(&hex0x(script.code_hash().as_slice())[2..])
                && reason.contains(&format!("error code {exit} "))
        );
    }
    Ok(())
}
