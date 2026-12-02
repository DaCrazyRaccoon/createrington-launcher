# Third-party notices

The launcher's schematic viewer draws the blocks of several Minecraft mods the way those mods draw them. A mod draws many of its blocks in code, so the viewer's tables and shapes for them were written from the source code of those mods. Those parts are listed here with their copyright holders and licenses. The terms of [LICENSE](LICENSE) do not apply to them: their own license does.

No model and no texture of any mod is part of this repository or of the launcher. The viewer reads them from the mod files a player has installed.

The source of the launcher, with every part named here, is published at <https://github.com/matejhozlar/createrington-launcher>, and the source of a release at the tag of its version. This file, [LICENSE](LICENSE) and the texts in `LICENSES/` come with every installer of the launcher, next to the program.

The libraries the launcher is built with are not listed here. Their licenses come with them through `Cargo.lock` and `pnpm-lock.yaml`.

## Create

- **Source:** <https://github.com/Creators-of-Create/Create>
- **License:** MIT, for the code. Create's assets are all rights reserved and none of them is used here.
- **Where:** in `crates/schematics/src/`, the files `belts.rs`, `flaps.rs` and `frogports.rs`, and Create's own bogeys in `bogeys.rs`.

```text
MIT License

Copyright (c) The Create Team / The Creators of Create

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

## Create: Copycats+

- **Source:** <https://github.com/copycats-plus/copycats>
- **Authors:** Lysine, Bennyboy1695, Redcat_XVIII
- **License:** none. Create: Copycats+ is all rights reserved.
- **Where:** the folder `src/lib/schematic/copycats/`, except the two shapes named below under other mods.

The shapes in that folder are a translation of the model code of Create: Copycats+. They are part of the launcher with the written permission of the mod's author. That permission was given for this launcher: it gives nobody else a right to this code, and neither does any file of this repository.

## Create: More Girder

- **Source:** <https://github.com/Agent772/Create-More-Girder>
- **License:** MIT
- **Where:** in `crates/schematics/src/`, the files `girders.rs`, `mimic.rs` and `struts.rs` and the folder `struts/`.

```text
MIT License

Copyright (c) 2025 Agent772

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

===============================================================================

This project incorporates code patterns and models from Create: Diesel Generators
by jesz (https://github.com/george8188625/Create-Diesel-Generators),
which is also licensed under the MIT License.

The original Create: Diesel Generators mod is Copyright (c) jesz.
```

## Strut Your Stuff

- **Author:** Cake
- **License:** MIT, as the mod declares in its own metadata. The text is the MIT License as printed above, with the copyright line `Copyright (c) Cake`.
- **Where:** `crates/schematics/src/struts.rs` and the folder `crates/schematics/src/struts/`, which draw the struts of this library (the ones Create Bits 'n' Bobs places) and those of Create: More Girder with one piece of code.

## Copycats+ Additions

- **Author:** Agent772
- **License:** MIT, as the mod declares in its own metadata. The text is the MIT License as printed above, with the copyright line `Copyright (c) Agent772`.
- **Where:** the shape `advancedSlopeLayer` in `src/lib/schematic/copycats/slopes.ts`.

## Steam 'n' Rails

- **Source:** <https://github.com/Layers-of-Railways/Railway>, and its port to NeoForge 1.21.1, <https://github.com/Porters-of-Railways/Railway-1.21.1>
- **Copyright:** the authors of Steam 'n' Rails
- **License:** GNU Lesser General Public License, version 3
- **Where:** the bogeys of Steam 'n' Rails in `crates/schematics/src/bogeys.rs`, and the copycat headstock in `src/lib/schematic/copycats/mechanical.ts`.

## Create: Blocks & Bogies

- **Source:** <https://github.com/WeidosOddities/Blocks-And-Bogies>
- **Copyright:** Copyright (c) 2026 Weido's Oddities, t\_\_cup.
- **License:** GNU Lesser General Public License, version 3, for the code. Its assets are under another license and none of them is used here.
- **Where:** `crates/schematics/src/blocks_bogies.rs` and the folder `crates/schematics/src/blocks_bogies/`.

## The parts under the GNU Lesser General Public License

The parts taken from Steam 'n' Rails and from Create: Blocks & Bogies are free software: you can redistribute them and modify them under the terms of the GNU Lesser General Public License, version 3, as published by the Free Software Foundation. They are distributed in the hope that they will be useful, but without any warranty.

The license is in [LICENSES/LGPL-3.0.txt](LICENSES/LGPL-3.0.txt), and the GNU General Public License it builds on in [LICENSES/GPL-3.0.txt](LICENSES/GPL-3.0.txt).

The launcher as a whole is a work that uses these parts. [LICENSE](LICENSE) allows you to change them, to build the launcher with your changed version for your own use, and to reverse engineer the launcher to debug such a change.
