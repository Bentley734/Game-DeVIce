# mGBA in Digamma

The Game Boy Advance adapter uses the GBA core from mGBA 0.10.5, commit `26b7884bc25a5933960f3cdcd98bac1ae14d42e2`. Upstream source is available from the [mGBA 0.10.5 release](https://github.com/mgba-emu/mgba/releases/tag/0.10.5). The corresponding GitHub ZIP has SHA-256 `c8cecb3d2e2f8f5d2e67c8c986863a53bf5efeaca75cebbd69ba9100bd732eca`.

mGBA is distributed under the Mozilla Public License 2.0. Its license, copyright notices and third-party notices for blip_buf and inih are in `mgba-0.10.5/LICENSE`, `mgba-0.10.5/README.md` and `mgba-0.10.5/res/licenses/`. Digamma builds the software renderer and simulated BIOS with the `MINIMAL_CORE=2` configuration. The vendored source also contains small allocation checks on GBA core creation and ROM mapping, and a portable time-offset log format.

`test_build.py` builds and runs the original GBA demo with LLVM for Windows. Passing `--sdk` instead builds a standalone PS5 test ELF. The demo changes color while holding L or R and uses the A button to write a value to the cartridge's SRAM. On the next load, the saved value changes the backdrop from red to blue.
