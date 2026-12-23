"""Build the Genesis adapter and check original controller, SRAM and audio code.

Pass --sdk to link the same objects into a PS5 ELF and stop before execution.
"""

import argparse
from pathlib import Path
import struct
import subprocess


ROOT = Path(__file__).resolve().parents[2]
HERE = Path("cores/genesis")


def demo(audio=False):
    cart = bytearray(0x8000)
    struct.pack_into(">2I", cart, 0, 0xFFFF00, 0x200)
    cart[0x100:0x110] = b"SEGA MEGA DRIVE "
    cart[0x120:0x180] = b"Digamma Controller Demo".ljust(48) * 2
    cart[0x190:0x1A0] = b"J".ljust(16)
    struct.pack_into(">4I", cart, 0x1A0, 0, len(cart) - 1, 0xFF0000, 0xFFFFFF)
    struct.pack_into(">2sHII", cart, 0x1B0, b"RA", 0xF820, 0x200001, 0x200FFF)
    cart[0x1F0:0x200] = b"JUE".ljust(16)
    pc = 0x200

    def emit(*words):
        nonlocal pc
        struct.pack_into(f">{len(words)}H", cart, pc, *words)
        pc += len(words) * 2

    def branch(opcode, target):
        delta = target - (pc + 2)
        assert -128 <= delta <= 127 and delta != 0
        emit(opcode | (delta & 255))

    emit(0x46FC, 0x2700)                          # mask interrupts
    emit(0x33FC, 0x8004, 0x00C0, 0x0004)          # configure VDP
    emit(0x33FC, 0x8144, 0x00C0, 0x0004)          # enable display in Mode 5
    emit(0x33FC, 0x8C81, 0x00C0, 0x0004)          # use 320 pixels per scanline
    emit(0x13FC, 0x0040, 0x00A1, 0x0009)          # make controller TH an output
    if audio:
        emit(0x13FC, 0x0080, 0x00C0, 0x0011)      # PSG tone 0, period 128
        emit(0x13FC, 0x0008, 0x00C0, 0x0011)
        emit(0x13FC, 0x0092, 0x00C0, 0x0011)      # turn up tone 0
        emit(0x33FC, 0x0100, 0x00A1, 0x1100)      # request the Z80 bus
        emit(0x33FC, 0x0100, 0x00A1, 0x1200)      # release Z80 reset
        emit(0x13FC, 0x00B6, 0x00A0, 0x4002)      # FM channel 6, pan right
        emit(0x13FC, 0x0040, 0x00A0, 0x4003)
        emit(0x13FC, 0x002B, 0x00A0, 0x4000)      # enable YM2612 DAC on channel 6
        emit(0x13FC, 0x0080, 0x00A0, 0x4001)
        emit(0x13FC, 0x002A, 0x00A0, 0x4000)      # select DAC data register
    loop = pc
    emit(0x13FC, 0x0000, 0x00A1, 0x0003)          # select buttons A and Start
    emit(0x1039, 0x00A1, 0x0003, 0x0800, 0x0004)  # read controller A bit (active low)
    not_pressed_branch = pc
    emit(0x6600)                                  # BNE when A is released
    emit(0x23FC, 0xC000, 0x0000, 0x00C0, 0x0004)  # address background palette entry
    emit(0x33FC, 0x00E0, 0x00C0, 0x0000)          # green while pressed
    emit(0x13FC, 0x00A5, 0x0020, 0x0001)          # mark that A was pressed in battery RAM
    if audio:
        emit(0x13FC, 0x0010, 0x00A0, 0x4001)      # negative DAC level with A held
    branch(0x6000, loop)
    cart[not_pressed_branch + 1] = pc - (not_pressed_branch + 2)
    emit(0x23FC, 0xC000, 0x0000, 0x00C0, 0x0004)
    emit(0x33FC, 0x0E00, 0x00C0, 0x0000)          # blue while released
    if audio:
        emit(0x13FC, 0x00F0, 0x00A0, 0x4001)      # positive DAC level otherwise
    branch(0x6000, loop)
    struct.pack_into(">H", cart, 0x18E, sum(x for (x,) in struct.iter_unpack(">H", cart[0x200:])) & 0xFFFF)
    return bytes(cart)


def main():
    from build import sources

    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--clang", type=Path, required=True)
    options.add_argument("--sdk", type=Path)
    args = options.parse_args()
    clang = args.clang.resolve()
    out = ROOT / HERE / "build"
    out.mkdir(exist_ok=True)
    rom = out / "Digamma-Genesis-demo.md"
    rom.write_bytes(demo())
    flags = ["-std=gnu11", "-O2"]
    if args.sdk:
        sdk = args.sdk.resolve()
        flags += ["--no-default-config", "-target", "x86_64-sie-ps5", "-isysroot", sdk,
                  "-isystem", sdk / "target/include", "-fno-stack-protector", "-fno-plt",
                  "-femulated-tls", "-fvisibility-nodllstorageclass=default"]

    def run(args):
        subprocess.run(args, cwd=ROOT, check=True)

    objects = []
    for i, (source, extra) in enumerate(sources()):
        obj = out / f"{'ps5' if args.sdk else 'host'}-{i}.o"
        run([clang, *flags, *extra, "-c", source, "-o", obj])
        objects.append(obj)
    if args.sdk:
        main_source = out / "main.c"
        main_source.write_text("int main(void) { return 0; }\n")
        main_obj = out / "main.o"
        run([clang, *flags, "-c", main_source, "-o", main_obj])
        run([clang.parent / "ld.lld.exe", "-m", "elf_x86_64", "-pie", "-T", sdk / "ldscripts/elf_x86_64.x",
             "--eh-frame-hdr", "-z", "max-page-size=0x4000", "-mllvm", "-emulated-tls",
             "-o", out / "test.elf", *objects, main_obj, sdk / "target/lib/crt1.o", "-L", sdk / "target/lib",
             "-L", sdk / "target/user/homebrew/lib", "-lSceSystemService", "-lSceUserService", "-lkernel_web",
             "-lc", "-lSceLibcInternal", "-lSceNet"])
        print("Built Genesis PS5 test ELF")
    else:
        audio_rom = out / "Genesis-audio-fixture.md"
        audio_rom.write_bytes(demo(audio=True))
        exe = out / "test.exe"
        run([clang, HERE / "test.c", *objects, "-o", exe])
        run([exe, audio_rom])


if __name__ == "__main__":
    main()
