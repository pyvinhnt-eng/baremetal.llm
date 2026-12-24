# What each hardware step depends on

Facts and pins: the hardware documents in this directory.

| Need | For | State |
|---|---|---|
| Owner approval per phone session | every device step | not requested yet |
| Mesa ir3 built on the Mac | all GPU kernels | in work (26C) |
| `a650_gmu.bin`, `a650_sqe.fw`, `a650_zap.*` from the owner's own phone | bare-metal GPU | not supplied; never committed |
| Secure world accepts ZAP from our boot state | bare-metal GPU | unknown, possible hard stop, no bypass |
| Usable GPU SMMU context banks | bare-metal GPU | unknown |
| `cdsp.*` firmware and DSP shell | bare-metal DSP | not supplied |
| Licence decision on `crates/qcom-ipc` | publishing DSP support | owner |
