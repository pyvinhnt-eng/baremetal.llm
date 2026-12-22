# alioth device inventory (this phone, read-only)

Date: 2026-12-15. Device: Xiaomi POCO F3 (alioth, model `M2012K11AG`), connected over USB ADB.
All reads were read-only (`adb shell su -c '<read-only shell>'`, `adb exec-out su -c 'cat /sys/firmware/fdt'`,
`head -c 4096 /dev/block/by-name/...`). Nothing was written, no reboot, no fastboot, no block-device write.
Device serial, `androidboot.serialno`, `androidboot.cpuid`, `androidboot.oled_wp`, IMEI and
network/account identifiers are omitted from this document and from `docs/hardware/raw/`.

Raw sanitized dumps: `docs/hardware/raw/` (see index at the bottom). The live FDT binary and its full
1.4 MB decoded dts were kept in scratch only; extracted key nodes are in `raw/dt-key-facts.txt`.

## 1. Identity and software

| Item | Value read from this unit |
|---|---|
| Product / device | `alioth`, `alioth_global`, model `M2012K11AG` (POCO F3 Global) |
| Build fingerprint | `POCO/alioth_global/alioth:13/TKQ1.221114.001/V816.0.3.0.TKHMIXM:user/release-keys` (spoofed stock MIUI fingerprint on a custom build) |
| Android userspace | `ro.build.version.release=17`, `ro.build.id=CP2A.260605.016` (cross-checked against OpenUnifiedNPU's record of the same fingerprint/build) |
| Kernel | `4.19.325-cip135-st19-perf-g2fbe35cee4e6`, built by `ci@PixelOS-CI`, `#1 SMP PREEMPT Tue Sep 22 17:03:44 CEST 2026 aarch64` |
| Active slot | `ro.boot.slot_suffix=_a`; `androidboot.slot_suffix=_a` in live cmdline |
| Boot state | live cmdline: `androidboot.verifiedbootstate=orange`, `androidboot.secureboot=1`, `androidboot.hwlevel=MP`, `hwc=GLOBAL`, `hwversion=9.19.0`; getprop reports `ro.boot.verifiedbootstate=green` (spoofed). Bootloader is unlocked as stated by the task. |
| Hardware SKU | cmdline `androidboot.product.hardware.sku=pro`; getprop `ro.boot.product.hardware.sku=nfc` (both reported; not a contradiction for this audit) |
| Fingerprint vendor | `persist.vendor.sys.fp.vendor=fpc`; input devices include `uinput-fpc`; DTB has both `fingerprint_fpc` and `fingerprint_goodix` nodes, FPC is the bound one |
| SELinux / root | Enforcing; Magisk `su` gives `uid=0(root) context=u:r:magisk:s0` |

Evidence: `raw/device-properties.sanitized.txt`, `raw/cmdline.sanitized.txt`.

## 2. Live FDT identity and board IDs

Read from `/sys/firmware/fdt` (843,107-byte DTB v17), decoded with `dtc`:

```
model = "Qualcomm Technologies, Inc. xiaomi alioth";
compatible = "qcom,kona-mtp", "qcom,kona", "qcom,mtp";
qcom,msm-id = <0x164 0x20001>;   /* 356, 0x20001 = SM8250 v2.1 */
qcom,board-id = <0x2c 0x00>;     /* 44, subtype 0 */
```

Memory (`memory/reg`): `0x80000000` size `0x3bb00000` and `0xc0000000` size `0x1c0000000`
(two banks, 8 GiB physical). `/proc/meminfo`: `MemTotal: 7777068 kB`.

Evidence: `raw/dt-key-facts.txt`, `raw/proc-iomem.txt`.

## 3. CPU, PSCI, GIC, timer

| Item | Value |
|---|---|
| `/proc/cpuinfo` | CPUs 0-3: implementer `0x51` variant `0xd` part `0x805`; CPUs 4-7: implementer `0x41` variant `0x1` part `0xd0d` (Cortex-A77); features include `fp asimd evtstrm aes pmull sha1 sha2 crc32 atomics fphp asimdhp cpuid asimdrdm lrcpc dcpop asimddp` |
| CPU topology | `cpu-map`: cluster0 = CPUs 0-3, cluster1 = CPUs 4-6, cluster2 = CPU 7; CPU regs `0x0,0x100,...,0x700`; `enable-method="psci"`; `cpu-release-addr=<0x90000000>` |
| cpufreq policies | policy0 (0-3): 300 MHz - 1.8048 GHz; policy4 (4-6): 710.4 MHz - 2.4192 GHz; policy7 (7): 844.8 MHz - 3.1872 GHz; governor `schedutil`; all 8 online |
| PSCI DT | `compatible="arm,psci-1.0"`, `method="smc"`; no PSCI node version property |
| GIC DT | `compatible="arm,gic-v3"`, reg `<0x17a00000 0x10000 0x17a60000 0x100000>`, `#redistributor-regions=<1>`, `redistributor-stride=<0 0x20000>` |
| Timer DT | `compatible="arm,armv8-timer"`, `clock-frequency=<0x124f800>` = 19,200,000 Hz; PPI interrupts 13,14,11,12; `armv7-timer-mem@17c20000` also 19,200,000 Hz |
| Watchdog DT | `qcom,msm-watchdog@17c10000`, reg `0x17c10000` size `0x1000`, GIC SPI 0/1, `bark-time=0x4e20` (20000 ms), `pet-time=0x3a98` (15000 ms), `qcom,wakeup-enable`, `qcom,ipi-ping` |

Evidence: `raw/proc-cpuinfo.txt`, `raw/sysfs-cpu-cpufreq.txt`, `raw/dt-key-facts.txt`,
`raw/proc-interrupts.txt` (`GICv3` lines; `apps_wdog_bark` IRQ 14 at GICv3 32).

## 4. Display and panel (this unit)

| Item | Value |
|---|---|
| DRM connector | `card0-DSI-1` present, `enabled`, `status=connected`, `dpms=On` |
| Modes | `1080x2400x60x183357cmd`, `1080x2400x120x183357cmd`, `1080x2400x90x183362cmd` |
| Panel identity | `/sys/class/drm/card0-DSI-1/panel_info`: `panel_name=mdss_dsi_k11a_38_08_0a_dsc_cmd`; EDID text `xiaomi 38 08`; cmdline `msm_drm.dsi_display0=qcom,mdss_dsi_k11a_38_08_0a_dsc_cmd:` |
| Panel DT | `qcom,mdss_dsi_k11a_38_08_0a_dsc_cmd`: `dsi_cmd_mode`, 24 bpp, 4 lanes, DSC compression (slice 540x8, 8 bpc/8 bpp), physical 70x155 mm, reset GPIO 12, TE GPIO 66, supplies `vddio` (pm8150_l14 1.8 V) + `vci` (pm8150a_l11 3.0 V) + `lab`/`ibb` PM8150L AMOLED rails, backlight `bl_ctrl_dcs`, min 1, max 0xfff |
| Backlight sysfs | `panel0-backlight`: `max_brightness=4095`, `brightness=385`, `actual_brightness=0` at read time |
| Display hw | `mdss_mdp@ae00000` (`qcom,sde-kms`), `mdss_dsi_ctrl0@ae94000` (`qcom,dsi-ctrl-hw-v2.4`), `mdss_dsi_phy0@ae94400` (`qcom,dsi-phy-v4.1`), `mdss_dsi_pll@ae94900` (`qcom,mdss_dsi_pll_7nm_v4_1`) |
| Splash region | DT `cont_splash_region@9c000000`, reg `<0x9c000000 0x2300000>`, label `cont_splash_region` |

Evidence: `raw/sysfs-display.txt`, `raw/dt-key-facts.txt`, `raw/cmdline.sanitized.txt`.

## 5. Touchscreen (this unit)

| Item | Value |
|---|---|
| Driver / bus | `spi1.0` (`/soc/spi@990000/focaltech@0`), DRIVER=`fts_ts`, compatible `focaltech,fts`; QUPv3 wrapper 0 SE4 `0x990000`, SPI mode 0, max 6 MHz (DT `0x5b8d80`, sysfs `max_freq:6000000`) |
| Input device | `fts_ts`, `/dev/input/event2`, bus `001c` |
| IRQ | `/proc/interrupts` line 395: `msmgpio 39 Edge fts_ts`; driver reports irq 395, int gpio 1139 (= GPIO 39) |
| Reset | driver reports reset gpio 1133 (= GPIO 33) |
| Pins | DT: `reset-gpio = <&tlmm 33 0>`, `irq-gpio = <&tlmm 39 0x2008>`; SPI pins GPIO 8/9/10 function `qup4`; CS GPIO 11 function `qup4` |
| Supplies | `vdd-supply = pm8150a_l10` (min/init 3.0 V, max 3.3 V), `vcc_i2c-supply = pm8150a_l1` (1.8 V) |
| Chip ID / FW | vendor sysfs: `IC ID:0x5652`, `FW Ver:0x1d`, `Vendor ID:0x8d`, `Driver Ver:Focaltech V3.2 20200422`, max 10 touches, resolution `(0,0)~(8640,19200)`; `fts_lockdown_info=0x48,0x38,0x32,0x05,0x75,0x11,0x31,0x00`; `fts_boot_mode=tp is in boot mode` (vendor string; app FW is running and answering ID/FW registers) |
| Firmware files | no FocalTech firmware file found under `/vendor` (only unrelated `/vendor/lib/libacdb-fts.so`); mainline/HakiOS projects also run this part without loading a firmware file |

Evidence: `raw/sysfs-touch.txt`, `raw/proc-bus-input-devices.txt`, `raw/dt-key-facts.txt`.

## 6. USB, storage, partitions

| Item | Value |
|---|---|
| USB controller | DT `usb0: ssusb@a600000` (`qcom,dwc-usb3-msm`, reg `<0xa600000 0x100000>`), child `dwc3@a600000` (`snps,dwc3`, reg `<0xa600000 0xd93c>`), `dr_mode="drd"`, `maximum-speed="high-speed"` (USB 2.0) |
| Gadget | `/sys/class/udc/a600000.dwc3`: `state=configured`, `function=g1`, `current_speed=high-speed` |
| Type-C | `/sys/class/typec/port0`: `port_type=[dual] source sink`, `data_role=host [device]`, `power_role=source [sink]`, `preferred_role=sink`, PD rev 3, Type-C rev 1.3 |
| UFS | `ufshc@1d84000` (`qcom,ufshc`, reg `0x1d84000+0x3000`, ICE `0x1d90000+0x8000`, 2 lanes/direction, IRQ GIC SPI 0x109); PFU `MT256GARAT4U31` (Micron, 256 GB class), `/sys/block/sda/size` = 495,042,560 512-byte sectors (~253.5 GB); an external mainline log on a 128 GB WDC alioth unit shows 4096-byte logical blocks |
| Slot | active `_a`; `boot_a=sde12`, `dtbo_a=sde18`, `vendor_boot_a=sde25`; spare `_b`: `boot_b=sde37`, `dtbo_b=sde43`, `vendor_boot_b=sde49` |
| Boot images | `boot_a` header v3 (kernel 49,231,896 B, ramdisk 44,832,479 B, header_size 1580, empty cmdline); `vendor_boot_a` header v3 (page 4096, kernel_addr 0x8000, ramdisk_addr 0x01000000, tags 0x100, dtb_size 1,425,070 @0x01f00000, vendor ramdisk 20,348,011 B) |
| Other partitions | `super=sda30`, `userdata=sda35`, `metadata=sda18`, `oops=sda15`, `logdump=sda25`, `splash=sda20`, `logo=sde63`, `xbl_a=sdb1`, `xbl_b=sdc1`, `abl_a=sde9`, `abl_b=sde34`, `hyp_a=sde4`, `hyp_b=sde29`, `tz_a=sde3`, `tz_b=sde28`; full list in `raw/block-by-name.txt` |
| Logical sizes | `/sys/block/sda` is LUN 0; `sdb`/`sdc` 16 MiB xbl, `sdd` 32 MiB, `sde` ~2.13 GiB (most boot/firmware partitions), `sdf` 64 MiB |

Evidence: `raw/dt-key-facts.txt`, `raw/sysfs-misc.txt`, `raw/block-by-name.txt`, `raw/boot-image-headers.txt`.

## 7. Memory / reserved regions and pstore

Visible in `/proc/iomem` and the live FDT (full list in `raw/dt-key-facts.txt` and `raw/proc-iomem.txt`):

* RAM banks: `0x80000000..0xbbb...` and `0xc0000000..0x27fffffff`; kernel/firmware carveouts include
  `0x9c000000..0x9e2fffff` (cont_splash), `0xa0080000..` kernel code/data on Android, `0xb0000000..0xb03fffff` reserved (ramoops).
* Static reserved-memory nodes: `hyp_mem` `0x80000000+6 MiB`, `xbl_aop` `0x80700000+0x260000`, `cmd_db`
  `0x80860000+0x20000`, `xbl_uefi_log` `0x80880000+0x14000`, `smem` `0x80900000+2 MiB`, `removed`
  `0x80b00000+0x5300000`, `pil_camera` `0x86200000+5 MiB`, `pil_wlan_fw` `0x86700000+1 MiB`,
  `pil_ipa_fw` `0x86800000+64 KiB`, `pil_ipa_gsi` `0x86810000+40 KiB`, `pil_gpu` `0x8681a000+8 KiB`,
  `pil_npu` `0x86900000+5 MiB`, `pil_video` `0x86e00000+5 MiB`, `pil_cvp` `0x87300000+5 MiB`,
  `pil_cdsp` `0x87800000+20 MiB`, `pil_slpi` `0x88c00000+0x2f00000`, `pil_adsp` `0x8bb00000+0x2500000`,
  `pil_spss` `0x8e000000+1 MiB`, `cdsp_secure_heap` `0x8e100000+0x4600000`, `cont_splash` `0x9c000000+0x2300000`,
  `disp_rdump` `0xb0400000+16 MiB`, `dfps_data` `0x9e300000+1 MiB`, plus dynamic `shared-dma-pool` regions.
* Ramoops (Android runtime, not in the live FDT reserved-memory): `/sys/module/ramoops/parameters`:
  `mem_address=2952790016` = `0xB0000000`, `mem_size=4194304` (4 MiB), `console_size=2097152`,
  `pmsg_size=2097152`, `record_size=0`, `ecc=0`, `dump_oops=1`. `/proc/iomem` shows
  `b0000000-b03fffff : reserved`. `/sys/fs/pstore/` was empty at read time. Cmdline also carries
  `ramoops_memreserve=4M`, `block2mtd.block2mtd=/dev/block/sda15,2097152`, `mtdoops.*`, `printk.always_kmsg_dump=1`.
  `mtd0` = `"block2mtd: /dev/block/sda15"` (16 MiB MTD view of the 2 MiB `oops` partition).

Evidence: `raw/sysfs-ramoops-pstore.txt`, `raw/proc-iomem.txt`, `raw/cmdline.sanitized.txt`.

## 8. Battery / thermal / sensors

| Item | Value |
|---|---|
| Battery | `capacity=100`, `status=Full`, `voltage_now=4384998` µV, `current_now=2929` µA, `temp=322` (32.2 C), `health=Good`, `charge_full=3446000` µAh, `charge_full_design=4520000` µAh, `cycle_count=11`, `technology=Li-poly`, `constant_charge_current_max=6000000` µA, `voltage_max=4460000` µV |
| USB power supply | `online=1`, `voltage_now=5083908` µV, `type=USB_PD` |
| Charger / gauge DT | `qcom,chg-enable-k11a`; `qcom,qpnp-smb5` charger; `qcom,fg-gen4` gauge; `ti,bq2597x-standalone@66` charge pump; battery profiles `K11A_FMT_4520mah`, `K11A_GY_4520mah` |
| Thermal | 93 `thermal_zone*` devices. Live samples: `battery` 32.2 C, `bms` 32.2 C, `charger_therm0` 32.36 C, `cpu-0-0-usr` 34.5 C, `cpu-1-7-usr` 32.9 C, `cpu_therm` 32.56 C, `cpuss-0-usr` 32.9 C, `ddr-usr` 31.8 C, `gpuss-0-usr` 30.6 C, `gpuss-1-usr` 31.8 C, `conn_therm` 31.575 C |
| Other | 4 IIO devices (PM8150/PM8150B/PM8150L ADC + ultrasonic proximity), 10+ `i2c` clients (CS35L41 x2, AW8697 haptic, NQ NFC, SMB1390, FSA4480, BQ25970, PM8008 x2, IDTP9415, LN8282, RX1619), SPI0 IR LED, SPI1 FocalTech touch |

Evidence: `raw/sysfs-battery-thermal.txt`, `raw/dt-key-facts.txt`, `raw/sysfs-misc.txt`, `/sys/bus/i2c/devices` listing in
`raw/` notes (collected during audit).

## 9. Index of sanitized raw dumps

| File | Contents |
|---|---|
| `raw/cmdline.sanitized.txt` | `/proc/cmdline` with serial/cpuid/oled_wp redacted |
| `raw/device-properties.sanitized.txt` | selected properties, identifiers redacted |
| `raw/proc-cpuinfo.txt`, `raw/proc-interrupts.txt`, `raw/proc-iomem.txt` | kernel process/sysfs text |
| `raw/proc-bus-input-devices.txt` | `/proc/bus/input/devices` |
| `raw/block-by-name.txt` | `ls -l /dev/block/by-name` |
| `raw/boot-image-headers.txt` | parsed `boot_a` / `vendor_boot_a` headers and live FDT ids |
| `raw/sysfs-display.txt`, `raw/sysfs-touch.txt`, `raw/sysfs-watchdog.txt`, `raw/sysfs-ramoops-pstore.txt` | relevant sysfs/DT facts |
| `raw/sysfs-cpu-cpufreq.txt`, `raw/sysfs-battery-thermal.txt`, `raw/sysfs-misc.txt` | clocks, battery, thermal excerpt, UFS/USB/Type-C facts |
| `raw/dt-key-facts.txt` | key nodes extracted from the live FDT |
