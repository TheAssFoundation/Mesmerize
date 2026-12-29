# mesmerize-edid-type7 (Linux 7.4 EDID patch)

What it fixes: some HDMI 2.1 TVs list their top refresh modes only in a CTA-861 Type VII video timing block
(CTA extended tag 34). Linux 7.4 skips that block, so the TV's best modes never reach the desktop. With this
patch a TV that lists 3840x2160 @ 144 Hz only there gets it; the same TV also offers 1920x1080 @ 288 Hz.
Without the patch the highest mode on such a TV is 120 Hz.

## What is in the package

- `/usr/share/mesmerize/kernel-patches/linux-7.4/0001-drm-edid-parse-the-CTA-861-Type-VII-video-timing-block.patch`
  the patch (sha256 4f7111cc7685fabec14d157e343f29e51869033042902fb1955ffd1fa54a3fd8), against kernel.org Linux 7.4
- this README

## How to apply it to a Linux 7.4 source tree

    cd linux-7.4
    patch -Np1 --dry-run < /usr/share/mesmerize/kernel-patches/linux-7.4/0001-*.patch
    patch -Np1 < /usr/share/mesmerize/kernel-patches/linux-7.4/0001-*.patch

The kernel package `linux-tv-144hz` (in the Mesmerize repository, packaging/linux-tv-144hz) applies the same
patch and builds kernel 7.4.0-tv-144hz. It is not a replacement for the stock Arch kernel: it installs beside it.

## What was tested

- Kernel 7.4.0-stock-144 (kernel.org 7.4 with this patch) on the owner's TV: the mode list contains
  3840x2160 @ 144.00 Hz (current, 140 % scale, VRR automatic).
- The same kernel's mode list also contains 1920x1080 @ 288.00 Hz and 2560x1440 @ 288.00 Hz.
- 1920x1080 @ 288 Hz was switched on for 20 seconds and back to 3840x2160 @ 144 Hz (both changes exit 0). The
  owner watched the screen: a smooth picture at 288 Hz, fast response (the picture is large at 1080p on 4K
  panels, as expected).

## Upstream status (not sent)

The patch is a draft; nothing has been sent to the Linux kernel mailing lists. A competing patch by Arun Iyengar
(v1, 19 Nov 2026, "drm/edid: Add the modes of CTA Type VII video timing data blocks") is on dri-devel; check it
before sending anything. The cover letter's Signed-off-by is typed by the owner, never added by a tool.
Declared AI assistance: the patch and its notes were written with AI assistance (disclosed in the cover letter).

## Licence

GPL-2.0-only, like the Linux kernel.
