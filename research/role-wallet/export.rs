    // Record the exact packed transaction whose signature was just recovered.
    use std::io::Write as _;
    let dir = std::path::PathBuf::from(std::env::var("RUN_DIR")?);
    let saved: Value = serde_json::from_slice(&fs::read(dir.join("signed.json"))?)?;
    let label = if &saved["notice"] == receipt {
        "notice"
    } else if &saved["unconstrained_data"] == receipt {
        "unconstrained_data"
    } else {
        saved["rejections"].as_object().context("missing controls")?.iter()
            .find(|(_, value)| *value == receipt).context("unknown transaction")?.0.as_str()
    };
    let cell: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(
        source["tx"]["outputs"][output].clone()
    )?.into();
    ensure!(output == 2 && source["tx"]["outputs_data"][output] == "0x");
    let mut file = fs::OpenOptions::new().create(true).append(true).open(dir.join("wallet.jsonl"))?;
    writeln!(file, "{}", json!({
        "case":label,"packed":hex0x(packed.as_slice()),"digest":hex0x(&ckb_hash(&data)),
        "lock_hash":hex0x(cell.lock().calc_script_hash().as_slice()),
        "out_point":hex0x(packed.raw().inputs().get(index).unwrap().previous_output().as_slice()),
        "output":hex0x(cell.as_slice()),"data":"0x"
    }))?;
