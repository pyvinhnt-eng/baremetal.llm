# alioth bare-metal stage 2 over USB CDC-ACM — 2026-12-16

- Kernel: `main` 95396ae; boot image sha256 `02641dd6eb5c80f1…`, RAM-only `fastboot boot` 02:37:57Z.
- Cmdline: `bmllm.stage=2 bmllm.mode=infer bmllm.usb=acm bmllm.smmu=dump bmllm.smmu=usb-bypass`.
- Host: macOS enumerated `BMLLM alioth CDC-ACM` (VID:PID 1209:0001) as
  `/dev/tty.usbmodem1101` 25 s after the boot command; enumeration on the
  device took 81 events, 0 errors.
- `serial.log`: raw bytes read from the tty (5203 B). It starts at
  `INIT OK` because the TX ring is filled only after the driver is up;
  earlier lines were screen-only.
- Inference: stories15M q4_0, `INFER PASS` (reference-identical tokens),
  prefill 78.06 / decode 21.49 tok/s, 1 Silver core at ABL clocks, thermal
  not sampled.
