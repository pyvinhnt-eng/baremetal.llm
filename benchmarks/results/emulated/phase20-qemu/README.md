# Phase 20 QEMU evidence (EMULATED)

* `qemu-disk-model-7eb07c8.log`: `tools/qemu-disk-model.sh` at commit 7eb07c8
  (SmolLM2-135M Q4_0 from a FAT32 virtio-blk image). Line
  `BMLLM: MODEL_LOAD ... bytes=77570592 ms=1555 mib_s=47.5 mount_ms=2
  read_verify_ms=1553 integrity=verified`; 64/64 parity tokens PASS.
* `qemu-qwen35-ab.sh` + `qemu-ab-{pre,post}-{1,2}.log`: two alternating rounds
  of `tools/qemu-qwen35.sh`, pre = pre-wave-4 tree `b0baf18`, post = wave-4
  tree `3e025e4`, host load ~5.5. **All four runs FAILED** the stage: decode
  was stopped by the 30 s no-sensor emulated time budget
  (`THERMAL STOP reason=TimeBudget`), pre-wave-4 included. The summary file's
  `final=PASS` column is wrong: the script matched the text `INFER PASS`
  inside the failure message `missing BMLLM: INFER PASS`. The
  per-layer-call times in the summary are taken from each run's
  `BMLLM: PROFILE` line (sum of `layer_ns` / sum of `layer_calls`; prefill
  plus the decoded tokens before the stop). The raw `target/qemu-qwen35/qemu.log`
  of each run was overwritten by the next run and is not retained; the
  harness logs here contain the stage output.
