# Exact 20-byte comparison

The only caller selects an output with a Type Script and the expected script hash before calling the helper. The helper requires a present Type Script. It checks the exact encoded size before comparing the first 20 digest bytes. An arbitrary output needs the [general status check](../source/src/checked.cell).

All 54 exits, group cycles, instruction counts, touched bytes and observed peak stack values matched the control per case. The sums were 1,247,202 group cycles and 308,848 instructions, with a maximum observed stack of 2,448 bytes. The ELF length matched and the code hash changed. This changes deployment and transaction identity.

A general width with a runtime guard still cost up to 32 more cycles and 16 more stack bytes in the best measured guarded variant. The result here relies on the constant width and a preceding presence check.

## Replay

Use the [same pinned compilers and dependencies](../README.md), set both `CELLC` and `OLD_CELLC` to absolute paths and run `./replay.sh`. The driver uses the parent archive's checker and VM instrumentation in a temporary directory. It compares the rebuilt [artifact](entries.json) and [VM observations](vm.json) against the recorded results. It requires no signing keys. These are repeat measurements on the original cases. Independent protocol coverage, signed node acceptance and production equivalence remain open.
