# Recovery: getting back to Android

This guide is for someone who RAM-booted the bare-metal image on the alioth
POCO F3 and wants the phone back in normal Android. **Nothing is flashed or
written to storage by the RAM-only path**, so Android on the phone remains
untouched and recovery is always a reboot back into the normal Android slot
(`_a`).

## The short version

* If the screen is stuck on the **BMLLM ALIOTH STAGE 1** screen, a stage-2
  screen, or anything unrecognisable: **hold Power for about 10–15 seconds**
  until the phone turns off/resets, then let it boot normally into Android.
* If the phone is sitting in **fastboot** (the bootloader screen or
  `fastboot devices` shows it): run `fastboot reboot`; if that does not work,
  unplug it and hold Power for about 10–15 seconds.
* **Never run `fastboot flash`, `fastboot erase`, `fastboot format`,
  `fastboot --set-active`, or any other flashing/wiping/partition command as
  a recovery step.** Those change the phone. This project's deployment path
  is RAM-only on purpose.

## Why a Power hold works

`fastboot boot <image>` sends the kernel image into RAM and jumps to it. It
does not write the boot partition or any other storage. The Android system
and its boot image are still there, unchanged.

Stage 1 deliberately stays in a `wfe` loop forever and never exits or
resets itself. It does not configure the watchdog. So on the stage-1 screen
the correct way to leave is the Power-button hold (10–15 seconds), which
forces a reset; the phone then boots Android normally.

If a custom kernel hangs, the screen is black or the USB device does not
come back, do the same **Power hold for about 10–15 seconds**, then power on
normally. Do not wait for a watchdog or an automatic exit.

Do not hold Volume-Down during recovery unless you actually want to enter
fastboot again. You do not need fastboot to get back to Android.

## If the phone is stuck in fastboot

1. If the host can see it, run:

   ```sh
   fastboot reboot
   ```

2. If `fastboot reboot` does not work, unplug the USB cable and hold **Power
   for about 10–15 seconds** to reset the phone, then let it boot normally.
3. If `fastboot boot` failed silently twice in a row (no USB disconnect),
   stop and investigate instead of trying other boot modes. Never escalate to
   flashing.

`fastboot boot` normally shows a USB disconnect a few seconds after the
command if the bootloader actually jumped to the kernel; `OKAY` followed by
no USB disconnect can mean the load failed.

## Failsafe bootargs for unattended runs

The boot image can carry optional `bmllm.*` cmdline tokens (appended to the
`--cmdline` argument of `tools/alioth-bootimg.sh`). The three failsafe
bootargs are **off in the kernel unless passed**, so the image builder refuses
a stage-2 image that lacks any of them. `--no-failsafe` overrides this; a crash
or hang then needs a Power-button hold. Images built before 2026-12-22 or with
other tools are not checked.

| Bootarg | What it does when enabled |
|---|---|
| `bmllm.failsafe=reset` | On a panic or unexpected exception: report, wait 3 s, then request `PSCI SYSTEM_RESET` |
| `bmllm.deadline=<s>` | Request reset if the run has not reached its final hold within `<s>` seconds (catches infinite loops) |
| `bmllm.wdt=on` | Enable the APSS watchdog with a 13 s bite, petted at 100 Hz (catches IRQ-masked hangs) |

With all three enabled, the failsafe drills verified on the phone
(`bmllm.mode=test-panic`, `test-loop`, `test-hang`) all returned to Android
unaided (about 36 s, 53 s and 67 s). Only a failure **before** stage-2
failsafe setup (for example stage 1, MMU or DTB parse failure) still needs
the Power-button hold.

Example of a safe unattended command line (see `docs/deployment.md` for the
full procedure):

```sh
tools/alioth-bootimg.sh --dtb <your-alioth.dtb> --out target/alioth/run.img \
  --cmdline 'bmllm.stage=2 bmllm.mode=infer bmllm.usb=acm bmllm.smmu=usb-bypass bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=300'
tools/alioth-run.sh target/alioth/run.img
```

`tools/alioth-run.sh` without `--hold` tries to return the phone to Android
automatically: it sends `reboot` over the USB serial console if the kernel is
holding, then waits for Android or fastboot. With `--hold` it leaves the
kernel running on purpose; use the Power hold (or send `reboot` over the
serial console) when you are done.

## Quick symptom table

| What you see | What to do |
|---|---|
| Stage-1 colour bars, or the kernel holds after a run | Hold Power 10–15 s; let Android boot |
| Black screen, unrecognisable screen, or USB does not return | Hold Power 10–15 s; power on normally |
| Stuck in fastboot | `fastboot reboot`; otherwise unplug and hold Power 10–15 s |
| A failsafe-enabled run panicked, looped or hung | Wait for the automatic reset (about 36–67 s in the verified drills); if it does not reset, hold Power 10–15 s |
| Run never reached stage 2 (stage 1/MMU/DTB failure) | Hold Power 10–15 s; failsafe was not set up yet |

## After recovery

Once Android is back, `adb devices` should show the phone again. Nothing
was flashed, so there is no Android reinstall or backup restore to do.
Ramoops/pstore may be empty after a Power-hold reset because the reset is a
cold boot; that is expected and does not mean anything was damaged (see
`docs/deployment.md` §6).

For the full build and RAM-only deployment procedure, read
`docs/deployment.md`. For what the safety checks do and do not detect, read
`docs/phase23/deployment-safety.md`.
