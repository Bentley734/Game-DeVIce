"""Exercise original GBA homebrew natively and link the PS5 core test ELF."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess

from build import sources


CORE = Path(__file__).resolve().parent
ROOT = CORE.parent.parent


def run(*args):
    subprocess.run([str(arg) for arg in args], cwd=ROOT, check=True)


def build_test(llvm, sdk, output):
    driver = next(p for p in llvm.glob("clang-*.exe") if p.stem.split("-")[-1].isdigit())
    ps5 = sdk is not None
    output.mkdir(parents=True, exist_ok=True)
    flags = ["-std=gnu11", "-O2"]
    if ps5:
        flags += [
            "--no-default-config", "-target", "x86_64-sie-ps5", "-isysroot", sdk,
            "-isystem", sdk / "target/include", "-fno-stack-protector", "-fno-plt",
            "-femulated-tls", "-fvisibility-nodllstorageclass=default",
        ]
    else:
        driver = llvm / "x86_64-w64-mingw32-clang.exe"

    def compile_source(item):
        index, (name, extra) = item
        obj = output / f"{index:03d}-{Path(name).stem}.o"
        run(driver, *flags, *extra, "-c", name, "-o", obj)
        return obj

    with ThreadPoolExecutor(max_workers=8) as pool:
        objects = list(pool.map(compile_source, enumerate([
            *sources(), ("cores/gba/test_core.c", ["-I", "."]),
        ])))

    if ps5:
        run(
            llvm / "ld.lld.exe", "-m", "elf_x86_64", "-pie", "-T", sdk / "ldscripts/elf_x86_64.x",
            "--eh-frame-hdr", "-z", "max-page-size=0x4000", "-mllvm", "-emulated-tls",
            "--hash-style=gnu", "-o", output / "gba_test.elf", *objects, sdk / "target/lib/crt1.o",
            "-L", sdk / "target/lib", "-lkernel_web", "-lc", "-lSceLibcInternal",
        )
    else:
        executable = output / "gba_test.exe"
        run(driver, "-o", executable, *objects, "-lshlwapi", "-lshell32")
        guest_obj = output / "test_guest.o"
        guest_elf = output / "test_guest.elf"
        guest_rom = output / "Digamma-GBA-demo.gba"
        run(llvm / "clang.exe", "--target=armv4t-none-eabi", "-c", CORE / "test_guest.s", "-o", guest_obj)
        run(llvm / "ld.lld.exe", "-Ttext=0x08000000", "-e", "_start", guest_obj, "-o", guest_elf)
        run(llvm / "llvm-objcopy.exe", "-O", "binary", "-j", ".text", guest_elf, guest_rom)
        run(executable, guest_rom)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--llvm", type=Path, required=True)
    parser.add_argument("--sdk", type=Path)
    options = parser.parse_args()
    build_test(options.llvm.resolve(), options.sdk.resolve() if options.sdk else None,
               CORE / "test-build" / ("ps5" if options.sdk else "native"))
