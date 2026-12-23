"""Integration flags for the LakeSnes core used by Digamma."""

from pathlib import Path


def sources():
    prefix = "cores/snes"
    core = Path(__file__).resolve().parent / "upstream/snes"
    return [(f"{prefix}/adapter.c", [])] + [
        (f"{prefix}/upstream/snes/{path.name}", ["-fno-strict-aliasing"])
        for path in sorted(core.glob("*.c"))
    ]
