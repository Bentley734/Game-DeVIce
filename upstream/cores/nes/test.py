"""Build the core for desktop execution and check a generated NROM demo.

Pass --sdk to compile the same sources for PS5, without a desktop test run.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess


def demo():
    """Hand-assembled 6502 program, with the universal color controlled by A."""
    prg = bytearray([0xEA]) * 16384
    program = bytes.fromhex("""
        78 D8 A2 FF 9A E8 8E 00 20 8E 01 20 8E 10 40
        2C 02 20 10 FB 2C 02 20 10 FB
        2C 02 20 10 FB
        A9 01 8D 16 40 4A 8D 16 40 AD 16 40 29 01 F0 05
        A2 2A 4C 35 80 A2 16
        A9 3F 8D 06 20 A9 00 8D 06 20 8E 07 20
        8D 06 20 8D 06 20 4C 19 80
    """)
    prg[:len(program)] = program
    prg[-6:] = bytes.fromhex("00 80 00 80 00 80")
    return b"NES\x1a" + bytes((1, 1)) + bytes(10) + prg + bytes(8192)


def main():
    from build import NES, ROOT, sources

    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--clang", type=Path, required=True)
    options.add_argument("--sdk", type=Path)
    args = options.parse_args()
    clang = args.clang.resolve()
    out = ROOT / NES / "build"
    out.mkdir(exist_ok=True)
    (out / "Digamma-NES-demo.nes").write_bytes(demo())
    compiler = [clang, "-std=gnu11", "-O2"]
    flags = []
    if args.sdk:
        sdk = args.sdk.resolve()
        flags += ["--no-default-config", "-target", "x86_64-sie-ps5", "-isysroot", sdk,
                  "-isystem", sdk / "target/include", "-fno-stack-protector", "-fno-plt",
                  "-femulated-tls", "-fvisibility-nodllstorageclass=default"]

    def compile_source(item):
        index, (source, extra) = item
        obj = out / f"{'ps5' if args.sdk else 'host'}-{index}.o"
        cmd = [*compiler, *flags, *extra, "-c", source, "-o", obj]
        subprocess.run(cmd, cwd=ROOT, check=True)
        return obj

    with ThreadPoolExecutor(max_workers=4) as pool:
        objects = list(pool.map(compile_source, enumerate(sources())))
    if args.sdk:
        print(f"Compiled {len(objects)} FCEUmm objects for PS5")
    else:
        executable = out / "test.exe"
        subprocess.run([clang, NES / "test.c", *(p.relative_to(ROOT) for p in objects),
                        "-o", executable], cwd=ROOT, check=True)
        subprocess.run([executable, out / "Digamma-NES-demo.nes"], check=True)


if __name__ == "__main__":
    main()
