#!/usr/bin/env python3
"""Explicit device selection and alioth identity checks for phone tools.

Safety rules (Phase 23C):
* No built-in serial default. The serial comes from `--serial` or
  `ANDROID_SERIAL`. If neither is set, exactly one device may be visible, and
  the tool still refuses with instructions instead of auto-picking it.
* Before any reboot, install or RAM boot, confirm the device is alioth.
  Android: `ro.product.device` is `alioth` (or `aliothin`, the Mi 11X India
  alias for the same alioth board documented in
  docs/hardware/alioth-capability-matrix.md). Fastboot: `getvar product` is
  `alioth`.

Used by tools/alioth-run.sh, tools/bench-harness.sh and tools/bench-android.sh,
and by the mocked tests in tests/deploy/run.sh. This module only runs adb/
fastboot listing/query commands; it never runs flash/erase/reboot.
"""
import subprocess
import sys


ANDROID_ACCEPTED_PRODUCTS = ("alioth", "aliothin")


class DeviceError(RuntimeError):
    pass


def _run(cmd):
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True)
    except FileNotFoundError:
        return 127, "", f"{cmd[0]} not found"
    return proc.returncode, proc.stdout or "", proc.stderr or ""


def _parse_adb_devices(text):
    devices = []
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("*") or line.startswith("List of devices"):
            continue
        parts = line.split()
        if len(parts) >= 2:
            devices.append(parts[0])
    return devices


def _parse_fastboot_devices(text):
    devices = []
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("?"):
            continue
        parts = line.split()
        if parts:
            devices.append(parts[0])
    return devices


def enumerate_devices():
    """Return sorted unique serials visible to `adb devices` and `fastboot devices`."""
    sources = {}
    rc, out, _ = _run(["adb", "devices"])
    if rc == 0:
        for serial in _parse_adb_devices(out):
            sources.setdefault(serial, set()).add("adb")
    rc, out, _ = _run(["fastboot", "devices"])
    if rc == 0:
        for serial in _parse_fastboot_devices(out):
            sources.setdefault(serial, set()).add("fastboot")
    return [(serial, "+".join(sorted(sources[serial]))) for serial in sorted(sources)]


def _how_to_pass(serial=None):
    if serial:
        return f"Pass --serial {serial} or set ANDROID_SERIAL={serial}."
    return "Pass --serial <serial> or set ANDROID_SERIAL=<serial>."


def resolve_serial(explicit, tool):
    """Return an explicit serial, or refuse even if exactly one device is visible."""
    serial = (explicit or "").strip()
    if serial:
        return serial
    devices = enumerate_devices()
    if len(devices) == 1:
        only = devices[0][0]
        raise DeviceError(
            f"{tool}: no --serial or ANDROID_SERIAL set; refusing to auto-pick the only "
            f"visible device ({only!r}, seen in {devices[0][1]}). {_how_to_pass(only)}"
        )
    if not devices:
        raise DeviceError(
            f"{tool}: no --serial or ANDROID_SERIAL set and no device is visible in "
            f"`adb devices` or `fastboot devices`. {_how_to_pass()}"
        )
    listed = ", ".join(f"{s} ({src})" for s, src in devices)
    raise DeviceError(
        f"{tool}: no --serial or ANDROID_SERIAL set and {len(devices)} devices are visible "
        f"({listed}); refusing to guess. {_how_to_pass()}"
    )


def verify_android_device(serial, tool):
    """Confirm `ro.product.device` is alioth (or the documented aliothin alias)."""
    rc, out, err = _run(["adb", "-s", serial, "shell", "getprop", "ro.product.device"])
    value = out.strip()
    if rc != 0 or not value:
        detail = (err or out or "empty output").strip()
        raise DeviceError(
            f"{tool}: refusing device {serial!r}: cannot read Android ro.product.device "
            f"({detail}). Check `adb devices`, unplug other phones, or recover: hold Power "
            "10-15 s, boot Android, and re-check."
        )
    if value not in ANDROID_ACCEPTED_PRODUCTS:
        raise DeviceError(
            f"{tool}: refusing device {serial!r}: Android ro.product.device is {value!r}, "
            "expected 'alioth' (or 'aliothin' for the Mi 11X India, documented as the same "
            "alioth board). Check `adb devices` and unplug other phones; if this is not a "
            "POCO F3 / Redmi K40 / Mi 11X (alioth), do not deploy. Recovery: hold Power "
            "10-15 s to reset and boot Android."
        )
    return value


def verify_fastboot_product(serial, tool):
    """Confirm `getvar product` reports alioth; fastboot may write it to stderr."""
    rc, out, err = _run(["fastboot", "-s", serial, "getvar", "product"])
    combined = f"{out}\n{err}"
    product = None
    for line in combined.splitlines():
        line = line.strip()
        if line.lower().startswith("product:"):
            product = line.split(":", 1)[1].strip()
            break
    observed = product if product is not None else (combined.strip() or "no output")
    if product != "alioth":
        raise DeviceError(
            f"{tool}: refusing device {serial!r}: fastboot getvar product reported "
            f"{observed!r} (exit {rc}), expected 'alioth'. Check `fastboot devices`, unplug "
            "other phones, and run `fastboot -s " + serial + " getvar product` by hand. "
            "Recovery: `fastboot reboot` or hold Power 10-15 s to return to Android; never "
            "flash or erase."
        )
    return product


def main(argv):
    """Tiny CLI for shell callers (alioth-run.sh)."""
    tool = "device_guard"
    if not argv:
        print("usage: device_guard.py <resolve-serial|check-android|check-fastboot> ...", file=sys.stderr)
        return 2
    sub, rest = argv[0], argv[1:]
    explicit = None
    serial = None
    i = 0
    while i < len(rest):
        a = rest[i]
        if a == "--tool" and i + 1 < len(rest):
            tool = rest[i + 1]
            i += 2
        elif a == "--serial" and i + 1 < len(rest):
            serial = rest[i + 1]
            explicit = serial
            i += 2
        elif a == "--explicit" and i + 1 < len(rest):
            explicit = rest[i + 1]
            i += 2
        else:
            print(f"device_guard.py: unknown argument: {a}", file=sys.stderr)
            return 2
    try:
        if sub == "resolve-serial":
            print(resolve_serial(explicit, tool))
        elif sub == "check-android":
            if not serial:
                raise DeviceError(f"{tool}: --serial is required for check-android")
            verify_android_device(serial, tool)
        elif sub == "check-fastboot":
            if not serial:
                raise DeviceError(f"{tool}: --serial is required for check-fastboot")
            verify_fastboot_product(serial, tool)
        else:
            print(f"device_guard.py: unknown subcommand: {sub}", file=sys.stderr)
            return 2
    except DeviceError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
