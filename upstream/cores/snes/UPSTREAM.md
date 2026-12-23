# LakeSnes

Digamma uses [LakeSnes by angelo-wf and contributors](https://github.com/dinkc64/LakeSnes/tree/048a0d72568668f74e0cdf371dcd9e8efd614965) from the dinkc64 fork at commit `048a0d72568668f74e0cdf371dcd9e8efd614965`. The vendored source includes the emulator portion and its MIT license. The desktop frontend and its SDL dependency are omitted.

Digamma modifies the core to validate cartridge metadata, handle allocation failures, compact the access-time table, and emit RGBA pixels directly. It supports standard LoROM, HiROM and ExHiROM cartridges, plus the CX4 enhancement chip. Other enhancement chips are outside this core’s compatibility. Audio output and save states are outside the Digamma preview.

The original SNES Color Sample is built by `tests/snes_test.c` with `--write-rom`. Hold SNES B to change the screen from blue to red and release it to return to blue. The demo is covered by Digamma’s license.
