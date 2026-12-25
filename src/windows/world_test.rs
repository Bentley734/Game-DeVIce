//! No game or host DLL. Only the mock address range below is readable.
use super::{Host, World, phoneswap};
use std::cell::RefCell;
use std::time::{Duration, Instant};

#[test]
fn sticks_exposure_tracks_the_camera_and_restores_close_up_immediately() {
    let mut exposure = super::ViewExposure::default();
    let start = Instant::now();
    let mut tick = |ms, free, light| exposure.update(free, light, start + Duration::from_millis(ms));
    assert_eq!(tick(0, false, Some(0.1)), 0);
    assert_eq!(tick(600, false, Some(60.)), 0);
    assert_eq!(tick(610, true, Some(60.)), 10);
    // Four times as much camera gain needs two stops of compensation.
    for i in 1..=15 {
        let shade = tick(610 + i * 100, true, Some(15.));
        assert!((11..=16).contains(&shade));
    }
    assert_eq!(tick(2150, true, Some(15.)), 16);
    assert_eq!(tick(2200, false, Some(15.)), 0);
    // A quick menu visit must not take the gameplay exposure as a new reference.
    assert_eq!(tick(2250, true, Some(15.)), 10);
    for i in 1..=15 {
        tick(2250 + i * 100, true, Some(0.01));
    }
    assert_eq!(tick(3800, true, Some(0.01)), 24);
    assert_eq!(tick(3810, false, None), 0);
}

#[test]
fn sticks_exposure_handles_direct_resume_and_missing_or_stale_readings() {
    let mut exposure = super::ViewExposure::default();
    let mut time = Instant::now();
    for reading in [Some(25.), None, Some(f32::NAN), Some(0.), Some(f32::INFINITY)] {
        time += Duration::from_secs(1);
        assert_eq!(exposure.update(true, reading, time), 10);
    }
    assert_eq!(exposure.update(false, Some(25.), time), 0);
    time += Duration::from_secs(1);
    assert_eq!(exposure.update(false, Some(25.), time), 0);
    for _ in 0..20 {
        time += Duration::from_millis(100);
        exposure.update(true, Some(100.), time);
    }
    assert_eq!(exposure.update(true, Some(100.), time), 6);
    assert_eq!(exposure.update(false, None, time), 0);
}

const START: usize = 0x1000_0000;
const PHONE: usize = START + 0x100;
const HANDLER: usize = START + 0x200;
const SHAPE: usize = START + 0x400;
const BUFFERS: usize = START + 0x1000;
const SCREEN: usize = START + 0x2000;
const PANEL: usize = START + 0x2200;
const STORAGE: usize = START + 0x2400;
const POOL: usize = START + 0x2600;

thread_local! {
    static BYTES: RefCell<[u8; 0x3000]> = const { RefCell::new([0; 0x3000]) };
}

fn put(at: usize, value: usize) {
    BYTES.with_borrow_mut(|b| b[at - START..][..8].copy_from_slice(&value.to_le_bytes()));
}

extern "C" fn read(dst: usize, src: usize, len: usize) -> i32 {
    BYTES.with_borrow(|b| {
        let Some(src) = b.get(src.wrapping_sub(START)..).and_then(|b| b.get(..len)) else {
            return 0;
        };
        // SAFETY: Host::read lends a writable output slice for this synchronous call.
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst as *mut u8, len) };
        1
    })
}

pub(super) fn host() -> Host {
    extern "C" fn invoke(_: usize, _: u64, _: *const u64, _: usize, _: *mut u64, _: usize) -> i32 {
        0
    }
    extern "C" fn game_call(_: usize, _: *const u64, _: usize, _: *mut u64) -> i32 {
        0
    }
    extern "C" fn pose(_: extern "C" fn(usize), _: usize) -> i32 {
        0
    }
    extern "C" fn log(_: usize, _: i32, _: *const u8, _: usize) {}
    extern "C" fn hook(_: usize, _: usize, _: *const u8, _: usize, _: usize, _: *mut usize) -> u64 {
        0
    }
    extern "C" fn unhook(_: usize, _: u64) -> i32 {
        0
    }
    extern "C" fn sync(_: usize, _: usize, _: usize, _: i32) -> i32 {
        0
    }
    Host {
        api: 0,
        base: START - 0x0ABB_E810,
        size: 184995840,
        invoke,
        transfer: read,
        game_call,
        pose,
        log,
        hook,
        unhook,
        sync,
    }
}

#[test]
fn shared_buffers_checks_each_lod_and_the_attached_screen() {
    let h = host();
    let mut phone = phoneswap::Swap::default();
    phone.phone = Some(PHONE);
    let check = || phone.shared_buffers(&h, HANDLER);
    let counts = [
        (9, 1026, 991),
        (2, 208, 171),
        (1, 2, 4),
        (5, 328, 517),
        (1, 66, 74),
        (1, 2, 4),
        (1, 64, 101),
        (1, 2, 4),
    ];
    put(HANDLER + 8, HANDLER + 0x40);
    put(HANDLER + 0x50, SHAPE);
    let mut buffers = vec![PANEL];
    for (i, (meshlets, tris, places)) in counts.into_iter().enumerate() {
        let part = SHAPE + 0x290 + i * 0x40;
        let vertices = BUFFERS + i * 0x100;
        put(part + 8, meshlets | (tris << 16) | (places << 40));
        put(part + 0x28, vertices);
        buffers.push(vertices);
        if matches!(i, 0 | 3 | 6) {
            put(part, vertices + 0x40);
            buffers.push(vertices + 0x40);
        }
    }
    for &b in &buffers {
        put(b + 0x18, b + 0x8000);
        put(b + 0x38, b + 0x8000);
    }
    assert!(check().unwrap_err().contains("screen pool"));
    // One active slot, attached to this handset, containing a single quad.
    put(START, POOL);
    put(POOL, STORAGE);
    put(POOL + 8, 0x130 | (1 << 32));
    put(POOL + 0x28, POOL + 0x80);
    put(POOL + 0x30, 1);
    put(POOL + 0x80, 1);
    put(STORAGE + 0x100, PHONE);
    put(STORAGE + 0x28, SCREEN);
    put(SCREEN + 8, SCREEN + 0x40);
    put(SCREEN + 0x50, SCREEN + 0x80);
    put(SCREEN + 0x80 + 0xE0 + 8, 1 | (2 << 16) | (4 << 40));
    put(SCREEN + 0x80 + 0xE0 + 0x28, PANEL);
    assert_eq!(check(), Ok(true));
    // Inactive slots beyond the readable region must not hide a valid attachment.
    put(POOL + 8, 0x130 | (16 << 32));
    assert_eq!(check(), Ok(true));
    put(BUFFERS + 0x38, 0x6000_0000);
    put(PANEL + 0x38, 0);
    assert!(check().unwrap_err().contains("screen allocation"));
    put(PANEL + 0x38, PANEL + 0x8000);
    put(BUFFERS + 0x38, BUFFERS + 0x8000);
    for b in buffers {
        put(b + 0x38, 0x6000_0000); // deliberately outside the readable fixture
        assert_eq!(check(), Ok(false), "separate GPU address at {b:#x}");
        put(b + 0x38, b + 0x8000);
    }
    assert_eq!(check(), Ok(true));
    put(SHAPE + 0x290 + 8, 0);
    assert!(check().unwrap_err().contains("part 0"));
}

#[test]
fn gameplay_uses_one_close_up_light_per_frame_and_releases_the_camera() {
    let _one = crate::emu::tests::alone();
    const HELD: [u64; 2] = [5, 6];
    #[derive(Default)]
    struct Calls {
        lamps: Vec<Vec<u64>>,
        cameras: Vec<u64>,
    }
    thread_local! {
        static CALLS: RefCell<Calls> = RefCell::new(Calls::default());
    }
    extern "C" fn invoke(
        _: usize, hash: u64, args: *const u64, n: usize, out: *mut u64, len: usize,
    ) -> i32 {
        // SAFETY: Host::call lends these two slices for this call.
        let args = unsafe { std::slice::from_raw_parts(args, n) };
        let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
        CALLS.with_borrow_mut(|calls| {
            match hash {
                0x4F1E_D7B7_E766_0CD7 if n == 4 && len == 2 && args.starts_with(&HELD) => {
                    out.copy_from_slice(&args[2..]);
                }
                0xD81D_29F4_6746_6460 | 0x89B0_28FB_EAC5_2BA8 => out[0] = 1,
                0x1B6B_D1B0_CCD7_EE98 => calls.cameras.push(args[0]),
                0xF206_D80B_2D26_1FB3 => calls.lamps.push(args.to_vec()),
                _ => {}
            }
        });
        1
    }
    let h = Host { invoke, ..host() };
    let mut camera = crate::zoom::Zoom::default();
    camera.free_look(&h, Some(HELD));
    assert!(!camera.is_on());
    camera.tick(&h, Some(HELD), 2.1, true);
    assert!(camera.is_on());
    for _ in 0..3 {
        camera.free_look(&h, Some(HELD));
        assert!(!camera.is_on());
    }
    camera.free_look(&h, None);
    camera.tick(&h, Some(HELD), 2.1, true);
    camera.stop(&h);
    CALLS.with_borrow(|calls| {
        assert_eq!(calls.cameras, [1, 0, 1, 0]);
        assert_eq!(calls.lamps.len(), 6);
        assert_eq!(calls.lamps[0].len(), 7);
        assert!(calls.lamps[0][0] != 0 && calls.lamps[0][6] != 0);
        assert!(calls.lamps.iter().all(|args| args == &calls.lamps[1]));
    });
}

#[test]
fn camera_and_grip_tick_while_model_streams_and_retries_back_off() {
    let _one = crate::emu::tests::alone();
    const PED: [u64; 2] = [3, 4];
    const HELD: [u64; 2] = [5, 6];
    #[derive(Default)]
    struct Calls {
        model: usize,
        grip_offsets: usize,
        camera_attaches: usize,
        camera_destroys: usize,
        logs: Vec<String>,
    }
    thread_local! {
        static CALLS: RefCell<Calls> = RefCell::new(Calls::default());
    }
    extern "C" fn log(_: usize, _: i32, line: *const u8, len: usize) {
        // SAFETY: Host::log keeps the UTF-8 line live until this call returns.
        let bytes = unsafe { std::slice::from_raw_parts(line, len) };
        CALLS.with_borrow_mut(|c| c.logs.push(String::from_utf8_lossy(bytes).into_owned()));
    }
    extern "C" fn invoke(
        _: usize,
        hash: u64,
        args: *const u64,
        n: usize,
        out: *mut u64,
        len: usize,
    ) -> i32 {
        // SAFETY: Host::call provides valid input and output slices for this call.
        let args = unsafe { std::slice::from_raw_parts(args, n) };
        let out = unsafe { std::slice::from_raw_parts_mut(out, len) };
        CALLS.with_borrow_mut(|c| {
            match hash {
                0x6471_F11F_F69D_8A77 if len == 2 => out.copy_from_slice(&PED),
                0x6DEF_2C9A_2589_560C => {
                    c.model += 1;
                    // The model native becomes available but the object pool stays empty.
                    if c.model == 1 {
                        return 0;
                    }
                    out[0] = 0x1234;
                }
                0x4F1E_D7B7_E766_0CD7 if args.starts_with(&PED) => c.grip_offsets += 1,
                0xD81D_29F4_6746_6460 | 0x89B0_28FB_EAC5_2BA8 => out[0] = 1,
                0x904F_5A6D_023F_2080 if args.get(1..3) == Some(&HELD[..]) => {
                    c.camera_attaches += 1
                }
                0x2802_AEBA_B198_1F49 => c.camera_destroys += 1,
                _ => {}
            }
            1
        })
    }
    let h = Host {
        invoke,
        log,
        ..host()
    };
    let mut world = World::default();
    for _ in 0..301 {
        world.tick(h, HELD, false);
    }
    assert!(world.camera.is_on());
    assert!(!world.swap.active());
    for _ in 0..12 {
        world.tick(h, HELD, true);
        assert!(!world.camera.is_on());
        assert_eq!(world.phone, HELD);
    }
    world.tick(h, HELD, false);
    assert!(world.camera.is_on());
    world.reset();
    assert!(!world.camera.is_on());
    CALLS.with_borrow(|c| {
        assert_eq!(c.model, 32, "retry at 1, 9, ..., 233, 241, 301");
        assert_eq!(c.grip_offsets, 4 * 314);
        assert_eq!(c.camera_attaches, 302);
        assert_eq!(c.camera_destroys, 2);
        assert!(c.logs.iter().all(|s| s.starts_with("[GameDevice] ")));
        for stage in [
            "verified handset",
            "GET_ENTITY_MODEL",
            "object-pool",
            "retrying less often",
        ] {
            assert_eq!(
                c.logs.iter().filter(|s| s.contains(stage)).count(),
                1,
                "{stage}"
            );
        }
    });
}
