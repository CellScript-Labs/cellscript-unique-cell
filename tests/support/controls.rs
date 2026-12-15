// SPDX-License-Identifier: MIT
//! One change per run. Every measurement repeats the same 54 primary Type groups.
use super::*;
use camino::Utf8Path;
use cellscript::{CompilerDiagnostics, OptimizationPass};

const SOURCE: &str = include_str!("../../src/unique.cell");

fn replace_section(start: &str, end: &str, replacement: &str) -> String {
    let (prefix, rest) = SOURCE.split_once(start).unwrap();
    let (_, suffix) = rest.split_once(end).unwrap();
    format!("{prefix}{replacement}{end}{suffix}")
}

#[test]
fn optimization_controls() {
    let counted = replace_section(
        "    // The group has exactly one output.",
        "    require valid_id(i)",
        r#"    let count = ckb::cell_count(source::output(0));
    let mut i: u64 = 0;
    while i < count {
        let output = source::output(i);
        if ckb::cell_has_type(output) && ckb::cell_type_hash(output) == identity { break; }
        i += 1;
    }
    require i != count else IdError::Encoding;
"#,
    );
    let rebuilt = replace_section(
        "    return present_type_args_equal(",
        "}\n\npub action",
        r#"    let cell = source::output(index);
    let args: [u8; 20] = [
        id[0], id[1], id[2], id[3], id[4], id[5], id[6], id[7], id[8], id[9],
        id[10], id[11], id[12], id[13], id[14], id[15], id[16], id[17], id[18], id[19],
    ];
    let expected = script::new(ckb::cell_type_code_hash(cell), ckb::cell_type_hash_type(cell), script::args(args));
    return script::hash(expected) == ckb::script_hash(ckb::current_script_hash());
"#,
    );
    let frozen: Value = serde_json::from_slice(&fs::read("docs/results.json").unwrap()).unwrap();
    let reference = Program::new(fs::read("target/reference/unique-type").unwrap().into(), true);
    let mut summary = json!({});
    for (label, src) in [("counted", counted.as_str()), ("rebuilt", rebuilt.as_str()), ("no-inline", SOURCE)] {
        let dir = Utf8Path::new("target/controls").join(label);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("unique.cell");
        fs::write(&path, src).unwrap();
        fs::copy("src/checked.cell", dir.join("checked.cell")).unwrap();
        let mut options = CompilerDiagnostics::default();
        if label == "no-inline" {
            options = options.without(OptimizationPass::Inlining);
        }
        let build = cellscript_unique_cell::compile(path.as_str(), &dir, options);
        let candidate = Program::new(fs::read(dir.join("unique.elf")).unwrap().into(), false);
        let mut rows = vec![];
        for (i, (name, case, exit)) in cases().into_iter().enumerate() {
            let (fixture, measured) = execute(&case, exit, &candidate, &reference, &candidate);
            assert_eq!(name, frozen["rows"][i]["case"]);
            assert_eq!(fixture, frozen["rows"][i]["fixture"]);
            rows.push(measured);
        }
        assert_eq!(rows.len(), 54);
        let costs = |field: &str| rows.iter().map(move |row| row[field].as_u64().unwrap()).collect::<Vec<_>>();
        let bytes = serde_json::to_vec(&rows).unwrap();
        fs::write(dir.join("rows.json"), &bytes).unwrap();
        summary[label] = json!({
            "elf_bytes":build["elf_bytes"],"elf_sha256":build["elf_sha256"],"source_sha256":build["source_sha256"],
            "proof_records":build["proof_records"],"strict_issues":build["strict_issues"],
            "context_reads":build["effects"]["context_reads"].as_array().unwrap().len(),
            "cycles":costs("group_cycles").iter().sum::<u64>(),
            "first_cycles":rows[0]["group_cycles"],"output_256_cycles":rows[10]["group_cycles"],
            "peak_stack":costs("stack_bytes").iter().max(),"peak_touched":costs("touched_bytes").iter().max(),
            "rows_sha256":sha(&bytes)
        });
    }
    snapshot("controls", &summary);
}
