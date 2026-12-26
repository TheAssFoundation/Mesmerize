# Desktop widgets

Clock, calendar, weather and quick controls (network, Bluetooth, HDR, quiet, wallpaper, volume, tray) as two glass cards on the
desktop, drawn by [eww](https://github.com/elkowar/eww). They have no background of their own: the Mesmerize compositor draws the glass.

```sh
mkdir -p ~/.config/eww ~/.config/mesmerize && cp -r widgets/eww ~/.config/eww/mesmerize-test
echo "40.71 -74.01" > ~/.config/mesmerize/weather-location     # your place; stays on your computer
install -Dm644 widgets/eww/mesmerize-widgets.service -t ~/.config/systemd/user
systemctl --user enable --now mesmerize-widgets.service
```

Needs eww, python-gobject, curl, wireplumber, pulseaudio-utils (`pactl`). The wallpaper button talks to Flux, the HDR button to `cosmic-hdr`.
