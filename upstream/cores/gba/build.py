"""Build the mGBA GBA-only software core without desktop dependencies."""

UPSTREAM = "cores/gba/mgba-0.10.5"

ARM = "arm decoder-arm decoder decoder-thumb isa-arm isa-thumb"
CORE = """
    bitmap-cache cache-set cheats config core interface log map-cache
    mem-search serialize sync tile-cache timing
"""
GBA = """
    audio bios cart/ereader cart/gpio cart/matrix cart/vfame
    cheats cheats/codebreaker cheats/gameshark cheats/parv3 core dma gba
    hle-bios input io memory overrides renderers/cache-set renderers/common
    renderers/software-bg renderers/software-mode0 renderers/software-obj
    renderers/video-software savedata serialize sharkport sio sio/gbp sio/joybus
    timer video
"""
UTIL = """
    circle-buffer configuration crc32 formatting gbk-table hash memory patch
    patch-fast patch-ips patch-ups ring-fifo string table text-codec vfs
    vfs/vfs-file vfs/vfs-mem
"""


def sources():
    flags = [
        "-I", ".", "-I", f"{UPSTREAM}/include", "-I", f"{UPSTREAM}/src",
        "-include", "cores/gba/platform.h",
        "-DM_CORE_GBA", "-DMINIMAL_CORE=2", "-DDISABLE_THREADING",
        "-DMGBA_STANDALONE", "-DUSE_VFS_FILE", "-DHAVE_STRDUP",
    ]
    upstream_sources = [
        f"{category}/{name}.c"
        for category, files in (("arm", ARM), ("core", CORE), ("gba", GBA), ("util", UTIL))
        for name in files.split()
    ]
    upstream_sources += ["gb/audio.c", "third-party/blip_buf/blip_buf.c", "third-party/inih/ini.c"]
    return [
        ("cores/gba/gba.c", flags),
        ("cores/gba/version.c", flags),
        *((f"{UPSTREAM}/src/{path}", flags) for path in upstream_sources),
    ]
