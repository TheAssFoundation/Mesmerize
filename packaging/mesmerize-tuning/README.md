# mesmerize-tuning

System settings Mesmerize relies on when it runs on plain Arch: compressed swap in RAM, memory and disk behaviour,
NTSYNC for games, file limits (Steam/Proton need the high one), out-of-memory handling and audio priorities.

The choice of values follows [CachyOS-Settings](https://github.com/CachyOS/CachyOS-Settings) (credit to its authors);
the files here are written for Mesmerize and leave out what this desktop does not use: NVIDIA, laptop audio power
saving, the Wi-Fi region helper, ananicy and the helper commands.
Steam that starts at login starts in the tray (`steam -silent`), through a systemd drop-in for its autostart entry.
It conflicts with `cachyos-settings`: install one or the other.

## The desktop goes first during a compile

Every part of the desktop, the compositor, the moving wallpaper and sound get ten shares of the processor (`CPUWeight=1000`)
where other programs get one. That only counts while all threads are busy. Measured on 8 cores with 16 compilers running and a
program that draws 144 pictures a second (28 Dec 2026, 20 seconds each):

| | pictures missed | wakes up late (middle) | files compiled |
|---|---|---|---|
| without | 0.7 to 1.2 % | 0.5 ms | 333 to 353 |
| two cores kept free for the desktop | 0.10 % | 0.06 ms | 127 |
| the desktop first | 0.00 % | 0.06 ms | 313 |

A game gets the same share, and cores of its own where there are two kinds, from `mesmer-mode`.

## Split locks

`kernel.split_lock_mitigate = 0`: the kernel slows programs down on purpose that lock memory across two cache lines, to protect the users
of a shared server from each other. Some Windows games do that and stutter. It still writes a line in the log.
