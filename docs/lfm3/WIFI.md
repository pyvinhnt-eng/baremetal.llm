# Wi-Fi on the POCO F3: a study

No code was written for this. It says what is in the phone, what a driver
needs, and what would have to be decided first.

## The chip

Qualcomm QCA6390, on PCI Express as `17cb:1101`. The phone's own device tree
names it (`qcom,cnss-qca6390`), on root complex 0. It has Bluetooth too, on a
serial port, which this does not need.

It is a computer of its own: it runs 3.6 MB of firmware that the driver must
load, and does the timing of the radio itself.

## What a driver needs, from the bottom up

| Part | In Linux 6.12 | Lines | Licence |
|---|---|---|---|
| Power: five supplies, an enable pin | device tree, regulators | | |
| PCIe controller and its PHY | `pcie-qcom`, `pcie-designware*`, `phy-qcom-qmp-pcie` | 8,467 | GPL-2.0 |
| Transport to the chip | `drivers/bus/mhi/host` | 5,087 | GPL-2.0 |
| Messages to its firmware | `qmi_interface`, `net/qrtr` | 2,365 | GPL-2.0 |
| The Wi-Fi driver | `ath11k` (25 of its files) | 60,849 | BSD-3-Clause-Clear |
| Joining a network | `mac80211` (two of its files) | 11,724 | GPL-2.0-only |
| Passwords, WPA2 and WPA3 | `wpa_supplicant`, not in the kernel | not counted | not checked |

Lines are of the whole files, for every chip they support. One chip in one mode
needs a small part of them; how small is not known before trying.

Android's own driver for this phone is `qcacld-3.0`, with `cnss2` for power,
PCIe and firmware (LineageOS 22.1's kernel for this chip). `qcacld-3.0` has an
ISC-style licence, which allows use; one of its files alone has 18,183 lines.
`cnss2` is GPL-2.0-only. It is the only one of the two drivers written for this
phone's supplies, so it is what step 1 below would be checked against.

## Licences

Only `ath11k` and `qcacld-3.0` can be used as sources here. The parts under it and the joining
code are GPL-2.0, which this project cannot copy from: they would be written
anew from their described behaviour, as was done for USB and the GPU.

The firmware is Qualcomm's: "Redistributable", under
`LICENSE.QualcommAtheros-ath10k`. As with the GPU's, it would stay out of the
repository and be read from the phone or given by the user.

## What is known to be hard

1. **Power.** The supplies are the phone's own regulators, and two of the five
   are the same one. A wrong voltage can harm the chip or what shares them.
2. **Memory protection.** The chip reads and writes the phone's memory by
   itself. It must be held to its own buffers by the SMMU, or a fault of its
   firmware could damage anything. The GPU work has code for one SMMU; the PCIe
   side is another.
3. **Calibration data.** Each phone model has its own board file. The public one
   (`board-2.bin`) lists the Xiaomi Pad 5 Pro and a generic entry, not this
   phone. Android's own file would have to be read from the phone.
4. **Law.** Which channels and powers are allowed depends on the country. The
   firmware enforces a table that the driver chooses.
5. **An open door.** On USB only the computer at the other end can reach the
   page. On Wi-Fi everyone on the network can. A six-digit code over plain HTTP
   is not enough then: it needs encryption and a real password.

## Steps, each of use by itself

1. Power up the chip and read its identity over PCIe. No firmware, no radio.
2. Load the firmware and get its "ready" message.
3. Scan, and list the networks nearby.
4. Join an open test network, then WPA2 with a password typed on the phone.
5. The existing web page over it, with encryption.

Step 1 shows whether the rest is realistic and is the cheapest one. Steps 2 and
4 are the largest.

## Recommendation

Do step 1 alone if Wi-Fi is wanted, and decide again after it. The page over
USB already does everything the page over Wi-Fi would, but for the cable.

## Not checked

Whether Wi-Fi works on this phone with a mainline Linux. Our own capability
notes say so of other people's builds; it was not tried here.

Sources: the phone's device tree; Linux v6.12 at
<https://github.com/torvalds/linux/tree/v6.12>;
<https://github.com/LineageOS/android_kernel_xiaomi_sm8250>; `WHENCE` and
`ath11k/QCA6390/hw2.0` in <https://gitlab.com/kernel-firmware/linux-firmware>;
the board file for the Xiaomi Pad 5 Pro,
<https://lists.infradead.org/pipermail/ath11k/2024-October/006394.html>.
