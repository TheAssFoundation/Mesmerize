# mesmerize-tuning

System settings Mesmerize relies on when it runs on plain Arch: compressed swap in RAM, memory and disk behaviour,
NTSYNC for games, file limits (Steam/Proton need the high one), out-of-memory handling and audio priorities.

The choice of values follows [CachyOS-Settings](https://github.com/CachyOS/CachyOS-Settings) (credit to its authors);
the files here are written for Mesmerize and leave out what this desktop does not use: NVIDIA, laptop audio power
saving, the Wi-Fi region helper, ananicy and the helper commands.
Steam that starts at login starts in the tray (`steam -silent`), through a systemd drop-in for its autostart entry.
It conflicts with `cachyos-settings`: install one or the other.
