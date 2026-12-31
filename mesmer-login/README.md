# mesmer-login

The glass clock of the Mesmerize desktop, and a login screen that turns into the desktop.

* `mesmer-login clock` puts the time in the top middle of every screen (digits only, as before). It draws only the
  *shape* of the digits; Mesmerize's compositor turns it into glass of the material chosen in Settings, over whatever is
  behind it. 12 or 24 hours follow the clock in the panel.
* **The Clock widget of Mesmer Widgets is this clock.** When the desktop's widgets file (`~/.config/mesmerize/widgets.json`,
  the `clock` entry) is there, the clock is where it says, the size it says, with its settings: 12 or 24 hours, seconds,
  a date line, a city (`Time in` and the city name). Edit mode moves and resizes it; the file is read again about once a
  second. No `clock` entry means no clock. The login screen gets a copy of that one entry (`prepare`, as root), so the
  clock there is where the desktop's is.
* **Login screen** (`mesmer-login-sddm-theme` for SDDM): the last user's video wallpaper and the same clock, drawn by the
  same compositor as the desktop, with the form of sddm-astronaut-theme on top.
* **After the password** the form fades, the picture stays, the desktop's compositor takes over the display with the
  same video at the same place and the same clock. Over it lies one pane of glass, the glass of a window in the chosen
  theme, which has been there since the first picture; it slides off to the right in one second and leaves the desktop.

## On and off

    sudo mesmer-login on      # this login screen, from the next logout or restart on
    sudo mesmer-login off     # the previous one; nothing of it was changed

`on` puts one file in `/etc/sddm.conf.d`, `off` removes it.

It switches itself off when it does not work: at once if the compositor ends within 8 s or SDDM gives up, and after two
starts of the computer without a login (nothing but black, say). By hand from a text console (Ctrl+Alt+F3):
`sudo mesmer-login off && sudo systemctl restart sddm`.

## How the picture stays

SDDM gives the session a terminal of its own and asks the login screen to stop. The login screen notes the moment and
the position of the video, lets go of the display without clearing it, and lives on for four more seconds. The new
compositor sees the note, waits with its first frame until the video (which skips ahead to that position) and the clock
are drawn, and shows everything else only where the pane has already left. Between the two the video stands still for a moment:
there is no program at that time that could draw it.

## When it does not start

A compositor that ends at once gives the previous login screen back (`mesmer-login-fallback.service`), and so do two
starts of the computer without a login. Without a display (the television is off, or lost power together with the
computer) nothing is broken: the service waits, and the login screen starts when a display is there.

## What the login screen may see

Homes are closed to it. `prepare` (root, before each login screen) reads the few settings listed in `src/main.rs` and
opens the video, the picture and the pointer theme **with the user's own rights**, and shows them read only below
`/run/mesmer-login` (memory, gone at shutdown). The video must be readable by others (`chmod o+r`); its folders need not
be. A polkit rule lets the user `sddm` start `prepare` and `fallback`, nothing else.

## Credits

Form, icons and layout: [sddm-astronaut-theme](https://github.com/Keyitdev/sddm-astronaut-theme) by Keyitdev, based on
[sddm-sugar-dark](https://github.com/MarianArlt/sddm-sugar-dark) by MarianArlt (GPL-3.0-or-later, `theme/LICENSE`).
Video: [Flux](https://github.com/franz-net/cosmic-ext-flux) by franz-net. Glass: Mineral Glass (Mesmerize).
Written with the help of an AI (Claude).
