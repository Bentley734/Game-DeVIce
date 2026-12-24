"""Recreate the r11.1 community bundle from verified GitHub release assets."""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RELEASE = "Game-DeVIce-0.5.1-r11.1"
CHECKSUMS = {
    RELEASE + "-Setup.exe": "3fbf0c178552036eb937f0b623d2a4dedf6123722671dfc3ad32c13e35e8bdbf",
    RELEASE + "-VODKA-LMB.zip": "44b429e4a5b8e372e418c60b68df0ce64bd2d23b539adb8a01c5024ac67e7c88",
    RELEASE + "-VODKA-LMB-source.zip": "21cb683f7bcee11d80901b447116820c820b54e2ece4cc55a15d64e17aa645f6",
}


def docs(path, eol=b"\r\n"):
    return path.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", eol)


def bundle(directory):
    # Explicit allowlist. Never include a local launcher, profile or game archive.
    contents = {"START HERE.txt": docs(HERE / "START HERE.txt")}
    for name, digest in CHECKSUMS.items():
        data = (directory / name).read_bytes()
        if sha256(data).hexdigest() != digest:
            raise ValueError(f"Expected the published r11.1 version of {name}")
        contents[name] = data
    contents["SHA256SUMS.txt"] = "".join(
        f"{digest}  {name}\n" for name, digest in CHECKSUMS.items()
    ).encode("ascii")
    contents["WINDOWS.md"] = docs(ROOT / "WINDOWS.md")
    contents["LICENSE"] = docs(ROOT / "LICENSE")
    contents["NOTICE.txt"] = docs(ROOT / "NOTICE.txt", b"\n")
    return contents


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="folder containing all three release assets")
    args = parser.parse_args()
    files = bundle(args.directory)
    out = ROOT / "target" / "GameDeVIce-Windows-0.5.1-r11.1.zip"
    out.parent.mkdir(exist_ok=True)
    with ZipFile(out, "x") as z:
        for name, data in files.items():
            entry = ZipInfo(name, (2026, 12, 24, 9, 48, 22))
            entry.create_system = 0
            z.writestr(entry, data, compress_type=ZIP_DEFLATED, compresslevel=6)
    with ZipFile(out) as z:
        if z.namelist() != list(files) or any(z.read(n) != b for n, b in files.items()):
            raise ValueError("Community archive failed verification")
    print(sha256(out.read_bytes()).hexdigest(), out)


if __name__ == "__main__":
    main()
