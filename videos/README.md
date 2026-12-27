# Videos for the desktop

Six short loops in 4K at 60 pictures a second, made for Mesmerize: silk, northern lights, glass, a nebula, rain on a window, the sea at
night. Each is one shader in `scenes/` and starts again without a visible seam. HEVC with 10 bits, because soft gradients show steps with
8. Together they are about 60 MB. They and the shaders are CC0-1.0: do with them what you like. Written with AI assistance (Claude).

```sh
python3 render.py silk silk.mp4             # the film (minutes; needs moderngl, numpy, ffmpeg and a GPU)
python3 render.py silk silk.png 0.3         # one picture, 0 to 1 is the way through the loop
```

A new scene is a function `scene(vec2 p, float t)`: `t` goes from 0 to 1 and may only appear in whole turns (`turn(t, radius)` for noise).

The package is `packaging/mesmerize-videos`. It brings Kron Shuffle too (`kron-shuffle/`), which hands Flux one video after the other.
`plays.json` says how often each one plays first; the desktop's right-click menu (Live wallpaper) or `kron-shuffle plays NAME N` changes it.
