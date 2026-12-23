# ClownMDEmu

Digamma vendors ClownMDEmu Core at commit `f6af78d392f0068f4fb5ac066a7df0c1fb081e48` under GNU AGPL version 3 or later. The source tree includes each upstream license. The vendored source has no local changes. [ClownMDEmu source](https://github.com/Clownacy/clownmdemu-core/tree/f6af78d392f0068f4fb5ac066a7df0c1fb081e48)

The bundled submodules are Clown68000 at `d1fc5e36e47cf2e288d8eda4e82a1e500e8a0f92`, ClownZ80 at `8217d3ff41dc180e10d38f9902ff13ba71000d61` and their shared ClownCommon dependency at `db1bb0cfd4399e734687dd95b16183301bba828f`.

`genesis.c` loads raw Genesis and Mega Drive cartridges, translates the six-button controller and scanline colors, and exposes SRAM declared as nonvolatile. Run `test.py` with the LLVM clang path to build the portable smoke test and generate its original cartridge fixture.
