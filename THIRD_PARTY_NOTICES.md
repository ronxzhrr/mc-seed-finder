# Third-Party Notices

`mc-seed-finder` is licensed under the MIT License (see `LICENSE`).
Several modules port algorithms and lookup tables from MIT-licensed open-source projects, whose copyright and permission notices are preserved below.

## Minecraft / Mojang Disclaimer

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
Optional server-verification helpers under `tools/stagec/` do not bundle, fetch, or distribute any Minecraft server `.jar` files; users supply their own server binary locally and must explicitly pass `--accept-eula`.

---

## Cubitect/cubiomes

Ported modules (reference commit `c46948910d`):
- `crates/mcrng/src/xoroshiro.rs`, `crates/mcrng/src/noise.rs` (cubiomes noise mode)
- `crates/biome/` (Overworld climate noise, splines, and versioned biome trees)
- `crates/nether/` (Nether biome sampling and fortress piece generation)
- `crates/lowy/src/veins.rs` (1.18+ ore vein placement)
- `crates/engine/src/monument.rs`, `crates/engine/src/geode.rs`, `crates/engine/src/trial.rs`

```text
MIT License

Copyright (c) 2020 Cubitect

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

---

## M33Galaxy/LowYSwampHutFinderBase

Ported modules (reference commit `89df28b`):
- `crates/mcrng/src/noise.rs` (Java 1.21 noise mode)
- `crates/lowy/` (phase-1 cave-entrance filter and phase-2 1.21.x terrain/carver/aquifer evaluation)

```text
MIT License

Copyright (c) 2026 M33Galaxy, SunnySlopes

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

---

## macOS app bundle (`SeedFinder.app`)

The macOS disk image embeds an unmodified CPython build from [python-build-standalone](https://github.com/astral-sh/python-build-standalone) (MPL-2.0 build scripts; the binaries keep their upstream licenses). CPython's license ships inside the app at `Contents/Resources/python/lib/python3.*/LICENSE.txt`.

| Component | License |
|---|---|
| CPython | PSF License 2.0 (`python/lib/python3.*/LICENSE.txt`) |
| Tcl/Tk | Tcl/Tk license (BSD-style) |
| OpenSSL | Apache-2.0 |
| SQLite | Public domain |
| libffi, expat, ncurses | MIT |
| libedit, mpdecimal, bzip2 | BSD-style |
| xz | 0BSD |
| zlib | zlib license |
