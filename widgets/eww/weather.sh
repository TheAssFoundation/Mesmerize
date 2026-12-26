#!/usr/bin/env bash
# Where: one line "LATITUDE LONGITUDE" in ~/.config/mesmerize/weather-location (not part of the repository: it is private).
read -r lat lon < "${XDG_CONFIG_HOME:-$HOME/.config}/mesmerize/weather-location" 2>/dev/null
[[ ${lat:-} =~ ^-?[0-9.]+$ && ${lon:-} =~ ^-?[0-9.]+$ ]] || { printf -- '--\nNo place set for the weather\n'; exit; }
curl -fsS --max-time 15 \
  "https://api.open-meteo.com/v1/forecast?latitude=$lat&longitude=$lon&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code&temperature_unit=fahrenheit&timezone=auto" |
python3 -c 'import json, sys
now = json.load(sys.stdin)["current"]
print("%d°F\nFeels like %d°F\nHumidity %d%%" % (round(now["temperature_2m"]),
      round(now["apparent_temperature"]), now["relative_humidity_2m"]))' 2>/dev/null \
  || printf -- '--\nWeather unavailable\n'
