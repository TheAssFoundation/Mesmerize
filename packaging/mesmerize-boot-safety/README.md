# mesmerize-boot-safety

Snapshots cover the system, not the boot partition (it is a separate FAT partition). This package closes that gap.
Limine stays the boot loader and is not changed. No snapshot is ever deleted.

## What it does

| When | What |
| --- | --- |
| Before an update that touches kernel, boot image or boot loader | The boot partition is copied to `/.bootbackup`, before the snapshot is taken, so every snapshot has its own copy inside. If the copy fails, the update does not begin. |
| After such an update | The kernel that was running (so: known to work) stays in the menu as **Previous kernel**. The new boot partition is copied too. |
| Every day | Every snapshot is checked: drives and subvolumes in its fstab, kernel, boot image, checksums, menu entry. One that would not start gets `WON'T START: reason` in the snapshot list and in the boot menu. |
| Always | The fallback loader (`EFI/BOOT/BOOTX64.EFI`) has a menu of its own, for when the normal menu file is damaged. |
| Boot menu, **Rescue** | A small system in one file. It puts the boot partition back from the last copy, from a snapshot's copy, or from the bup backup drive. |

## Commands

    mesmerize-boot status            is there a way back right now?
    mesmerize-boot check [--mark]    would each snapshot start today?
    mesmerize-boot save              copy the boot partition now
    mesmerize-boot restore [NUMBER]  put it back, from the last copy or that snapshot's
    mesmerize-boot stay              started "Previous kernel": make it the normal one again
    mesmerize-boot rescue            build the rescue image again
    mesmerize-boot usb [/dev/sdX]    make a rescue USB stick (erases it, asks first); on a big drive the rest is for files

## When the computer does not start

1. The normal entry fails: choose **Previous kernel**, or an older entry under **Snapshots**.
2. None of them starts: choose **Rescue**, then 1.
3. The menu itself is broken or empty: open the firmware's boot menu and choose the disk or "UEFI OS". That is the
   fallback menu, it has Rescue too.
4. The boot partition is gone: start from the rescue USB stick, then 1 (this computer) or 2 (backup drive).

## Backup drive

Rescue looks on every other drive for a bup repository in a folder called `MesmerizeBoot` (at most four folders deep),
branch `boot`, holding `/.bootbackup`. `/.bootbackup` can be read by the group `wheel`, so a normal user's backup run
can include it.

## Limits

- An update started while a snapshot is running does not write the boot partition's copy (the snapshot is not the
  installed system; restore it first).
- Rescue repairs the boot partition. A damaged system partition is what snapshots and backups are for.
- The rescue image is not signed: with Secure Boot on, sign it like the kernel.
- Only btrfs with snapper and Limine.

## Tests

`tests/all.sh` builds a complete test computer (UEFI firmware, Limine, btrfs, snapper) in QEMU, breaks it in the ways
above and recovers it with real key presses. Nothing touches the real system.

GPL-3.0-only. Uses Limine, limine-entry-tool, limine-snapper-sync, snapper, snap-pac, bup, rsync and mkinitcpio, all unchanged.
