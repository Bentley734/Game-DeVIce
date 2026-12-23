# FCEUmm

Digamma vendors the FCEUmm core at commit `fb919fb6fa881aaa6279b765d480220579e5c606`. The core files carry GNU GPL version 2 or later notices. The license and author list are in `upstream/Copying` and `upstream/Authors`. The vendored source has no local changes. [FCEUmm source](https://github.com/libretro/libretro-fceumm/tree/fb919fb6fa881aaa6279b765d480220579e5c606)

`nes.c` loads raw iNES and NES 2.0 cartridges in memory, presents player-one input, converts video to RGBA and exposes the core's primary battery RAM. The build omits HD packs and the NTSC filter. Run `test.py` with the LLVM clang path to build the portable smoke test and generate its original NROM fixture.
