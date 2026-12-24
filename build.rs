//! Compiles Digamma's emulator cores (upstream C, unchanged) with the same file lists and flags as
//! its own build scripts (build_pc.py, cores/*/build.py). Three files are compiled through `src/access`, which includes
//! them as they are and adds a way into the Game Boy's memory, a cartridge clock that keeps real time, and a way to set
//! the clocks.
fn base() -> cc::Build {
    let mut b = cc::Build::new();
    b.include("upstream").std("gnu11").opt_level(2).warnings(false).pic(true);
    for d in ["DIGAMMA_HAVE_GBA", "DIGAMMA_HAVE_NES", "DIGAMMA_HAVE_SNES", "DIGAMMA_HAVE_GENESIS"] {
        b.define(d, None);
    }
    b.define("_GNU_SOURCE", None);
    b
}

fn dir(path: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .map(|p| p.to_str().unwrap().to_owned())
        .collect();
    v.sort();
    v
}

fn main() {
    for path in ["build.rs", "upstream", "src/access"] {
        println!("cargo:rerun-if-changed={path}");
    }

    // Frontend glue + Game Boy (binjgb). Linked first, so it goes in first.
    let mut common = base();
    for f in ["upstream/emulation.c", "src/access/gb_core_memory.c", "upstream/rom_library.c", "upstream/save_file.c",
              "upstream/vendor/binjgb/common.c", "src/access/binjgb_memory.c", "upstream/vendor/binjgb/memory.c"] {
        common.file(f);
    }
    common.compile("digamma_common");

    // Game Boy Advance (mGBA, GBA only)
    let up = "upstream/cores/gba/mgba-0.10.5";
    let mut gba = base();
    gba.include(format!("{up}/include")).include(format!("{up}/src"))
        .flag("-include").flag("upstream/cores/gba/platform.h");
    for d in ["M_CORE_GBA", "DISABLE_THREADING", "MGBA_STANDALONE", "USE_VFS_FILE", "HAVE_STRDUP"] {
        gba.define(d, None);
    }
    gba.define("MINIMAL_CORE", "2");
    gba.file("src/access/gba_clock.c").file("upstream/cores/gba/version.c");
    let lists = [
        ("arm", "arm decoder-arm decoder decoder-thumb isa-arm isa-thumb"),
        ("core", "bitmap-cache cache-set cheats config core interface log map-cache mem-search serialize sync tile-cache timing"),
        ("gba", "audio bios cart/ereader cart/gpio cart/matrix cart/vfame cheats cheats/codebreaker cheats/gameshark \
                 cheats/parv3 core dma gba hle-bios input io memory overrides renderers/cache-set renderers/common \
                 renderers/software-bg renderers/software-mode0 renderers/software-obj renderers/video-software \
                 savedata serialize sharkport sio sio/gbp sio/joybus timer video"),
        ("util", "circle-buffer configuration crc32 formatting gbk-table hash memory patch patch-fast patch-ips \
                  patch-ups ring-fifo string table text-codec vfs vfs/vfs-file vfs/vfs-mem"),
    ];
    for (cat, names) in lists {
        for n in names.split_whitespace() {
            gba.file(format!("{up}/src/{cat}/{n}.c"));
        }
    }
    for f in ["gb/audio.c", "third-party/blip_buf/blip_buf.c", "third-party/inih/ini.c"] {
        gba.file(format!("{up}/src/{f}"));
    }
    gba.compile("digamma_gba");

    // NES (FCEUmm)
    let src = "upstream/cores/nes/upstream/src";
    let driver = format!("{src}/drivers/libretro");
    let common_dir = format!("{driver}/libretro-common");
    let nes_includes = [driver.clone(), format!("{common_dir}/include"), src.to_owned(),
                        format!("{src}/input"), format!("{src}/boards")];
    let nes_build = || {
        let mut b = base();
        for i in &nes_includes {
            b.include(i);
        }
        b.flag("-include").flag("upstream/cores/nes/namespace.h");
        b
    };
    let mut nes_shim = nes_build();
    nes_shim.file("upstream/cores/nes/nes.c");
    nes_shim.compile("digamma_nes_shim");
    let mut nes = nes_build();
    nes.define("__LIBRETRO__", None).define("FCEU_VERSION_NUMERIC", "9900")
        .define("FRONTEND_SUPPORTS_RGB888", None).define("NDEBUG", None);
    for n in "cart cheat crc32 fceu-endian fceu-memory fceu fds fds_apu file filter general input md5 nsf palette ppu \
              sound state video vsuni ines unif x6502".split_whitespace() {
        nes.file(format!("{src}/{n}.c"));
    }
    nes.file(format!("{driver}/libretro.c")).file(format!("{driver}/libretro_dipswitch.c"));
    for n in "compat/compat_posix_string compat/compat_snprintf compat/compat_strcasestr compat/compat_strl \
              compat/fopen_utf8 encodings/encoding_utf file/file_path file/file_path_io streams/file_stream \
              streams/file_stream_transforms string/stdstring time/rtime vfs/vfs_implementation".split_whitespace() {
        nes.file(format!("{common_dir}/{n}.c"));
    }
    nes.files(dir(&format!("{src}/boards"))).files(dir(&format!("{src}/input")));
    nes.compile("digamma_nes");

    // SNES (LakeSnes)
    let mut snes = base();
    snes.flag("-fno-strict-aliasing").file("upstream/cores/snes/adapter.c").files(dir("upstream/cores/snes/upstream/snes"));
    snes.compile("digamma_snes");

    // Genesis (ClownMDEmu)
    let mut gen_ = base();
    gen_.define("NDEBUG", None).file("upstream/cores/genesis/genesis.c").file("upstream/cores/genesis/vendor/unity.c");
    gen_.compile("digamma_genesis");

    println!("cargo:rustc-link-lib=m");
    // Every symbol must resolve when the mod is built, not when the game loads it.
    println!("cargo:rustc-cdylib-link-arg=-Wl,--no-undefined");
}
