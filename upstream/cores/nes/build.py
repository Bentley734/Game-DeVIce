"""FCEUmm build inputs for Digamma's static PS5 build."""

from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
NES = Path("cores/nes")
SRC = NES / "upstream/src"
DRIVER = SRC / "drivers/libretro"
COMMON = DRIVER / "libretro-common"

CORE_FILES = """
cart cheat crc32 fceu-endian fceu-memory fceu fds fds_apu file filter general
input md5 nsf palette ppu sound state video vsuni ines unif x6502
""".split()

COMMON_FILES = """
compat/compat_posix_string compat/compat_snprintf compat/compat_strcasestr
compat/compat_strl compat/fopen_utf8 encodings/encoding_utf file/file_path
file/file_path_io streams/file_stream streams/file_stream_transforms
string/stdstring time/rtime vfs/vfs_implementation
""".split()


def sources():
    includes = [f"-I{p.as_posix()}" for p in (DRIVER, COMMON / "include", SRC, SRC / "input", SRC / "boards")]
    namespace = ["-include", (NES / "namespace.h").as_posix()]
    core_flags = [*includes, *namespace, "-D__LIBRETRO__", "-DFCEU_VERSION_NUMERIC=9900",
                  "-DFRONTEND_SUPPORTS_RGB888", "-DNDEBUG"]
    paths = [SRC / f"{name}.c" for name in CORE_FILES]
    paths += [DRIVER / "libretro.c", DRIVER / "libretro_dipswitch.c"]
    paths += [COMMON / f"{name}.c" for name in COMMON_FILES]
    for directory in ("boards", "input"):
        paths += sorted(p.relative_to(ROOT) for p in (ROOT / SRC / directory).glob("*.c"))
    return [(str(NES / "nes.c"), [*includes, *namespace]),
            *((str(path), core_flags) for path in paths)]
