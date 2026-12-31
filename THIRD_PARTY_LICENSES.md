# Third-party licenses

Mesmerize itself is GPL-3.0-only ([LICENSE](LICENSE)). Parts built on other people's work keep their own licenses.
Desktop components, icons, themes and wallpapers are credited in [names, logos and credits](packaging/mesmerize-branding/README.md).

## AMD FidelityFX SDK 2.4.0 (FSR 4 library)

**Not included in this repository or in Mesmerize packages.** `mesmerize-fsr-setup` downloads
`amd_fidelityfx_upscaler_vk.dll` from AMD's own repository, unmodified, after you accept
[AMD's terms](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/v2.4.0/Kits/FidelityFX/docs/license.md),
and saves a copy of them beside it. Those terms are AMD's, not MIT and not GPL.

AMD, FidelityFX and FSR are trademarks of Advanced Micro Devices, Inc. Mesmerize is not endorsed by AMD.

## MIT-licensed code in this repository

| Path | Copyright |
|---|---|
| `auto-fsr/` ([LICENSE](auto-fsr/LICENSE)) | 2026 The Ass Foundation and fsr4-unreal-linux contributors |
| `extras/gamescope-desktop/` ([LICENSE](extras/gamescope-desktop/LICENSE)) | 2026 Gamescope Desktop contributors |
| `packaging/mesmerize-switcher/`: following and copying windows, icon lookup, text, from [Pivot](https://github.com/Sigma-studios/pivot) ([LICENSE.pivot](packaging/mesmerize-switcher/LICENSE.pivot)); the rest is GPL-3.0-only | 2026 Sigma Studios |

## ffx-vk-linux (built into the `mesmerize-auto-fsr` package)

<https://github.com/DuIslingr/ffx-vk-linux>, commit `e1d5a41`, with patches applied at build time.

```
MIT License

Copyright (c) 2026 DuIslingr

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
