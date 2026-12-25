//! Both hands on the handheld: while it is out, the player's arms, hands and fingers are laid over the
//! game's own pose. The Game Boy sits at a fixed place in front of the eyes, two-bone arms lead to it, the
//! fingers close round its back and the thumbs go to the buttons that are being pressed. With a cartridge of a
//! console that has shoulder buttons the index fingers are on those.
//!
//! The title poses every skeleton in a job on its worker threads. The job is hooked here: once it has
//! written the player's bones, both arms get theirs from this file and the title's own routine carries
//! the new pose on to the skin. The handheld hangs on a bone of the right hand (on a motorbike the left
//! one's), so it goes along.
//!
//! Where things lie in a skeleton is known thanks to KLVS (Villain Wear) and Z-ROX (Modmee), GPL-3.0-or-later.

use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

#[cfg(not(windows))]
use pengvin_mod::detours::{DetourDesc, HOOK_OK};
#[cfg(windows)]
use crate::windows::world::{Host, LogLevel};
#[cfg(not(windows))]
use pengvin_mod::{Host, LogLevel};

use crate::body::Pad;
use crate::emu;

/// The title's "pose one skeleton" job and "carry the bones on" routine (build 1.0.2.1), and how they begin.
const JOB: usize = 0x048A_B3F0;
const JOB_BYTES: [u8; 15] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x8b, 0x41, 0x40];
const UPDATE: usize = 0x04DA_4DB0;
const UPDATE_BYTES: [u8; 16] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x81, 0xd4, 0x01, 0x00, 0x00, 0x85, 0xc0, 0x7e, 0x4a];
/// The player's character (a pointer), the slot of its "your skeleton?" method and where its size stands.
const PLAYER: usize = 0x0AB5_6E38;
const SKELETON_OF: usize = 0xA8;
const SIZE: usize = 0x40 + 0x1C;

/// From the eyes to the centre of the shell, in metres along its viewing direction.
pub(crate) const DISTANCES: [(&str, f32); 5] = [
    ("24 cm", 0.24),
    ("28 cm", 0.28),
    ("32 cm", 0.32),
    ("36 cm", 0.36),
    ("40 cm", 0.40),
];
pub(crate) const DEFAULT_DISTANCE: usize = 2;
const BASE_DISTANCE: f32 = DISTANCES[DEFAULT_DISTANCE].1;
/// Allow a small forward turn of each collarbone at longer distances.
const SHOULDER_LIMIT: f32 = 18.0_f32.to_radians();
/// Default close-up and fallback before a new handheld session is ready.
pub(crate) const ORIGINAL_HOLD: (usize, usize) = (0, DEFAULT_DISTANCE);
const DOWN: f32 = 0.663;
/// Angle below the eye line. Zero puts the centre of the shell at eye height.
pub(crate) const HEIGHTS: [(&str, f32); 5] = [
    ("Original", DOWN),
    ("Low", 28.0_f32.to_radians()),
    ("Medium", 19.0_f32.to_radians()),
    ("High", 10.0_f32.to_radians()),
    ("Eye level", 0.0),
];
pub(crate) const DEFAULT_HEIGHT: usize = 3;
/// On a leaning motorbike or a slope the Game Boy is turned level again, by this much at most (radians).
const LEAN: f32 = 0.6;
/// ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS.
const OFFSET_IN_WORLD: u64 = 0x4F1E_D7B7_E766_0CD7;
/// The eyes seen from the head bone (metres, ahead and up).
const EYES: [f32; 2] = [0.025, 0.025];
/// Where the phone's model has its origin in the Game Boy's space (metres).
const ORIGIN: V = [0.0, 0.0137, -0.0075];
/// Seconds to take hold and to let go, and how quickly the fingers, a change of hold and the whole pose follow.
const TAKE: f32 = 0.45;
const LEAVE: f32 = 0.28;
const PRESS: f32 = 0.024;
const CHANGE: f32 = 0.10;
const FOLLOW: f32 = 0.35;
/// A tapped button is shown pressed for at least this long (seconds).
const TAP: f32 = 0.075;
/// The script thread has to say "still wanted" at least this often (milliseconds).
const BEAT: u64 = 400;

/// The ways to hold it: as it is, with the thumb farther round for the Genesis' six buttons, and with the index
/// fingers on the shoulder buttons.
const HOLD_COUNT: usize = 3;
fn hold_for(pad: Pad) -> usize {
    match pad {
        Pad::Plain => 0,
        Pad::Six => 1,
        Pad::Shoulders | Pad::Four => 2,
    }
}
/// What the thumbs can be on besides at rest, as keys, in the order of the poses below; the right one's per hold.
const RIGHT_KEYS: [&[u16]; HOLD_COUNT] = [
    &[emu::A, emu::B, emu::START],
    &[emu::TRI, emu::B, emu::START, emu::A, emu::L2, emu::R2, emu::L3],
    &[emu::A, emu::B, emu::START, emu::TRI, emu::L3],
];
const LEFT_KEYS: &[u16] = &[emu::UP, emu::DOWN, emu::LEFT, emu::RIGHT, emu::SELECT];
/// The most thumb poses there are.
const POSES: usize = 8;

/// Numbers per hand: place (3), turn (4), elbow (1), fingers (4 x 4), the index finger pressing (4), then 5 per
/// thumb pose.
const HAND: usize = 28;

include!("holds.rs");

pub type V = [f32; 3];
type Q = [f32; 4];
/// Three columns.
type M = [V; 3];

pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn times(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
pub fn unit(a: V) -> V {
    times(a, 1.0 / dot(a, a).sqrt().max(1e-9))
}
fn turn(m: &M, v: V) -> V {
    std::array::from_fn(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2])
}
fn mul(a: &M, b: &M) -> M {
    b.map(|c| turn(a, c))
}
/// a's inverse times b.
fn from(a: &M, b: &M) -> M {
    b.map(|c| [dot(a[0], c), dot(a[1], c), dot(a[2], c)])
}
fn matrix(q: Q) -> M {
    let [x, y, z, w] = q;
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}
fn quat(m: &M) -> Q {
    let t = m[0][0] + m[1][1] + m[2][2];
    let q = if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        [(m[1][2] - m[2][1]) / s, (m[2][0] - m[0][2]) / s, (m[0][1] - m[1][0]) / s, s / 4.0]
    } else {
        let i = if m[0][0] >= m[1][1] && m[0][0] >= m[2][2] { 0 } else if m[1][1] >= m[2][2] { 1 } else { 2 };
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let s = (1.0 + m[i][i] - m[j][j] - m[k][k]).max(1e-9).sqrt() * 2.0;
        let mut q = [0.0; 4];
        q[i] = s / 4.0;
        q[j] = (m[i][j] + m[j][i]) / s;
        q[k] = (m[i][k] + m[k][i]) / s;
        q[3] = (m[j][k] - m[k][j]) / s;
        q
    };
    whole(q)
}
fn whole(q: Q) -> Q {
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    q.map(|x| x / l)
}
fn product(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
/// A turn given by its axis times its angle.
fn about(v: V) -> Q {
    let a = dot(v, v).sqrt();
    let k = if a > 1e-6 { (a / 2.0).sin() / a } else { 0.5 };
    [v[0] * k, v[1] * k, v[2] * k, (a / 2.0).cos()]
}
/// `part` of the way from a to b.
fn mix(a: Q, b: Q, part: f32) -> Q {
    let same = if (0..4).map(|i| a[i] * b[i]).sum::<f32>() < 0.0 { -part } else { part };
    whole(std::array::from_fn(|i| a[i] * (1.0 - part) + b[i] * same))
}
/// Turns that lie near one another, mixed by their shares.
fn blend(turns: impl IntoIterator<Item = (Q, f32)>) -> Q {
    let mut sum = [0.0f32; 4];
    for (q, share) in turns {
        let same = if (0..4).map(|i| sum[i] * q[i]).sum::<f32>() < 0.0 { -share } else { share };
        (0..4).for_each(|i| sum[i] += q[i] * same);
    }
    whole(sum)
}
fn joaat(name: &str) -> u32 {
    let mut h = 0u32;
    for c in name.bytes() {
        h = h.wrapping_add(u32::from(c.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The left side is worked out in a mirror (x -> -x), where it is a right hand; its bones have z reversed.
fn mirrored(v: V) -> V {
    [-v[0], v[1], v[2]]
}
fn other_bone(q: Q) -> Q {
    [-q[0], -q[1], q[2], q[3]]
}

/// A bone: where it is in the title's list, and its place and turn at rest, seen from its parent.
#[derive(Clone, Copy, Default)]
struct Bone {
    slot: usize,
    turn: Q,
    place: V,
}

/// One way for a hand to hold the Game Boy.
struct Hold {
    /// The hand's place and turn in the Game Boy's space, and how far out the elbow is.
    at: V,
    turn: Q,
    elbow: f32,
    /// The turns of `Arm::fingers`, and those of the index finger, the first four, when it presses.
    fingers: Vec<Q>,
    press: Vec<Q>,
    /// The thumb's three bones at rest and on each of the keys.
    thumb: Vec<[Q; 3]>,
    #[cfg(windows)]
    slate_thumb: Vec<[Q; 3]>,
    keys: &'static [u16],
}

#[cfg(windows)]
impl Hold {
    /// Re-aim each solved thumb at the corresponding Slate cap once, when the
    /// rig is read. Keep the wrist, the other fingers and both thumb bends.
    fn slate_poses(&self, left: bool, root: V, size: f32) -> Vec<[Q; 3]> {
        use crate::{body, windows::slate};
        let palm = matrix(whole(self.turn));
        let direction = |[x, z]: [f32; 2]| {
            // The solved wrist is always right-handed. Undo that mirror in
            // shell X and hand-local Z before subtracting the actual joint.
            let target = times([if left { -x } else { x }, -0.002, z], size.recip());
            let offset = sub(target, self.at);
            let mut local = palm.map(|axis| dot(axis, offset));
            if left {
                local[2] = -local[2];
            }
            unit(sub(local, root))
        };
        let pad = |dx: f32, dz: f32| {
            // Press about two thirds of the way along each arm.
            let tip = |[x, z]: [f32; 2], arm: f32| [x + dx * arm * 2.0 / 3.0, z + dz * arm * 2.0 / 3.0];
            (tip(body::PAD, body::PAD_SIZE[0]), tip(slate::PAD, 0.00866))
        };
        let middle = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let mut poses = self.thumb.clone();
        for (pose, key) in poses.iter_mut().zip(std::iter::once(0).chain(self.keys.iter().copied())) {
            let (old, new) = match key {
                0 if left => pad(0.0, 0.0),
                0 => (middle(body::A, body::B), middle(slate::A, slate::B)),
                emu::UP => pad(0.0, 1.0),
                emu::DOWN => pad(0.0, -1.0),
                emu::LEFT => pad(-1.0, 0.0),
                emu::RIGHT => pad(1.0, 0.0),
                emu::A => {
                    // A is the leftmost button on a six-button cartridge.
                    let layout = if self.keys == RIGHT_KEYS[hold_for(Pad::Six)] { Pad::Six } else { Pad::Plain };
                    let old = layout.rounds().iter().find(|b| b.key == key).map_or(body::A, |b| b.at);
                    (old, slate::A)
                }
                emu::B => (body::B, slate::B),
                emu::SELECT => (body::SELECT, slate::SELECT),
                emu::START => (body::START, slate::START),
                _ => continue,
            };
            let (a, b) = (direction(old), direction(new));
            let [x, y, z] = cross(a, b);
            let w = 1.0 + dot(a, b);
            if w > 1e-6 {
                let arc = whole([x, y, z, w]);
                pose[0] = whole(product(arc, pose[0]));
            }
        }
        poses
    }
}

/// Place, turn and elbow (`Hold`), as they are now.
type Grasp = (V, M, f32);

/// One arm with the ways the hand holds it, ready to use.
struct Arm {
    left: bool,
    /// The slot of the bone the collarbone hangs on.
    base: usize,
    clavicle: Bone,
    upper: Bone,
    fore: Bone,
    hand: Bone,
    wrist: [Option<usize>; 3],
    fingers: Vec<Bone>,
    thumb: [Bone; 3],
    holds: Vec<Hold>,
}

/// The character's skeleton as far as it is needed.
struct Rig {
    skel: usize,
    count: u32,
    slots: i32,
    /// The character is this much larger than its skeleton.
    size: f32,
    head: usize,
    arms: [Arm; 2],
    /// The bone the handheld hangs on, in the right hand and in the left one.
    held: [Bone; 2],
}

/// What goes on from frame to frame.
struct Live {
    last: Instant,
    /// How much of the pose is ours, 0 to 1.
    part: f32,
    /// The eyes and the way the shoulders face, following smoothly.
    eye: Option<(V, [f32; 2])>,
    /// Angle below eye level, shared by the shell, both wrists and the controls.
    pitch: f32,
    /// Smoothed eye-to-shell distance before converting to the character's skeleton units.
    distance: f32,
    /// How much each way to hold it counts.
    holds: [f32; HOLD_COUNT],
    /// Per side: how much each thumb pose counts in each hold, and how far the index finger is down.
    thumbs: [[[f32; POSES]; HOLD_COUNT]; 2],
    index: [f32; 2],
    /// Seconds each key is still shown pressed.
    shown: [f32; 12],
}

impl Default for Live {
    fn default() -> Self {
        let mut rest = [0.0; POSES];
        rest[0] = 1.0;
        Self { last: Instant::now(), part: 0.0, eye: None, pitch: DOWN, distance: BASE_DISTANCE,
            holds: [1.0, 0.0, 0.0], thumbs: [[rest; HOLD_COUNT]; 2], index: [0.0; 2], shown: [0.0; 12] }
    }
}

static HOST: OnceLock<Host> = OnceLock::new();
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static HOOK: AtomicU64 = AtomicU64::new(0);
/// The skeleton to work on; 0 = none.
static SKEL: AtomicUsize = AtomicUsize::new(0);
static RIG: Mutex<Option<Arc<Rig>>> = Mutex::new(None);
static LIVE: Mutex<Option<Live>> = Mutex::new(None);
static WANTED: AtomicBool = AtomicBool::new(false);
/// The handheld is in the left hand.
static LEFT: AtomicBool = AtomicBool::new(false);
/// The pose comes and goes at once, not gently.
static AT_ONCE: AtomicBool = AtomicBool::new(false);
/// The world's way up as the character's own space sees it (f32 bits).
static UP: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(1f32.to_bits())];
/// When the script thread last ticked (milliseconds since `now_ms` was first asked).
static TICKED: AtomicU64 = AtomicU64::new(0);
/// `Live::part` for the other threads (f32 bits).
static PART: AtomicU32 = AtomicU32::new(0);
/// The handheld's keys that are down, those pressed since the last frame, and which way it is to be held.
static DOWN_NOW: AtomicU16 = AtomicU16::new(0);
static PRESSED: AtomicU16 = AtomicU16::new(0);
static HOLD: AtomicUsize = AtomicUsize::new(0);

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The buttons the handheld has now and which of them are down (any thread).
pub fn press(pad: Pad, keys: u16) {
    HOLD.store(hold_for(pad), Ordering::Relaxed);
    let was = DOWN_NOW.swap(keys, Ordering::Relaxed);
    PRESSED.fetch_or(keys & !was, Ordering::Relaxed);
}

fn max_reach(upper: f32, fore: f32) -> f32 {
    (upper + fore) * 0.995
}

/// Subtract each wrist's offset on the shell from its shoulder. The resulting
/// spheres describe which shell centres each arm can reach. A stride can pull
/// one shoulder back, so fit the same centre to both arms before bending either.
fn shared_target(want: V, centres: [V; 2], radii: [f32; 2]) -> V {
    let inside = |p: V, i: usize| {
        let v = sub(p, centres[i]);
        dot(v, v) <= radii[i] * radii[i]
    };
    if inside(want, 0) && inside(want, 1) {
        return want;
    }
    for i in 0..2 {
        if !inside(want, i) {
            let nearest = add(centres[i], times(unit(sub(want, centres[i])), radii[i]));
            if inside(nearest, 1 - i) {
                return nearest;
            }
        }
    }
    // Both limits bind. Pick the nearest point on the circle where the spheres meet.
    let across = sub(centres[1], centres[0]);
    let d = dot(across, across).sqrt();
    let [a, b] = radii;
    if d > a + b || d <= (a - b).abs().max(1e-6) {
        // No common grip for this skeleton. Retain the carrying hand's normal fallback.
        return want;
    }
    let axis = times(across, 1.0 / d);
    let along = (d * d + a * a - b * b) / (2.0 * d);
    let middle = add(centres[0], times(axis, along));
    let offset = sub(want, middle);
    let radial = unit(sub(offset, times(axis, dot(axis, offset))));
    add(middle, times(radial, (a * a - along * along).max(0.0).sqrt()))
}

/// The elbow and the turns of both arm bones that bring the hand to `goal`; a right arm.
fn reach(shoulder: V, goal: V, (upper, fore): (f32, f32), out: f32) -> (M, M) {
    let way = sub(goal, shoulder);
    let far = dot(way, way).sqrt();
    let u = times(way, 1.0 / far.max(1e-6));
    let d = far.clamp((upper - fore).abs() + 1e-3, max_reach(upper, fore));
    let c = ((upper * upper + d * d - fore * fore) / (2.0 * upper * d)).clamp(-1.0, 1.0);
    let pole = [out.sin(), -0.15, -out.cos()];
    let p = unit(sub(pole, times(u, dot(pole, u))));
    let elbow = add(times(u, upper * c), times(p, upper * (1.0 - c * c).max(0.0).sqrt()));
    let x = unit(elbow);
    let f = unit(sub(times(u, d), elbow));
    let z = unit(cross(x, f));
    ([x, cross(z, x), z], [f, cross(z, f), z])
}

/// How the Game Boy is held by someone who faces `ahead`: its back away from the eyes, its lower edge level
/// in the world, whose way up is `up`.
fn held_level(ahead: [f32; 2], up: V, pitch: f32) -> M {
    let into = [ahead[0] * pitch.cos(), ahead[1] * pitch.cos(), -pitch.sin()];
    let right = [ahead[1], -ahead[0], 0.0];
    let lift = cross(right, into);
    let level = cross(into, up);
    let lean = dot(level, lift).atan2(dot(level, right)).clamp(-LEAN, LEAN);
    let right = add(times(right, lean.cos()), times(lift, lean.sin()));
    [right, into, cross(right, into)]
}

impl Live {
    /// Ease both coordinates before solving either arm so held buttons stay
    /// under the thumbs while the player raises or extends the handheld.
    fn aim(&mut self, eyes: V, ahead: [f32; 2], up: V, scale: f32, (height, distance): (usize, usize), change: f32) -> (M, V) {
        let ease = |current: f32, target: f32| {
            let next = current + (target - current) * change;
            if (next - target).abs() < 1e-5 { target } else { next }
        };
        self.pitch = ease(self.pitch, HEIGHTS[height].1);
        self.distance = ease(self.distance, DISTANCES[distance].1);
        let toy = held_level(ahead, up, self.pitch);
        (toy, add(eyes, times(toy[1], self.distance * scale)))
    }
}

/// Three bones' turns and the hand's, in the character's space.
struct Reached {
    clavicle: M,
    upper: M,
    fore: M,
    hand: M,
    /// Where the hand is, and where it should be (the arm may be too short).
    wrist: V,
    goal: V,
}

impl Arm {
    fn solved_holds(left: bool, fingers: &[Bone], thumb: &[Bone; 3], numbers: &[[&[f32]; 2]; HOLD_COUNT], _size: f32) -> Vec<Hold> {
        let own = |q: Q| if left { other_bone(q) } else { q };
        let bend = |a: f32| about([0.0, 0.0, -a]);
        let finger = |f: usize, a: &[f32]| [fingers[4 * f].turn, own(product(about([0.0, a[0], 0.0]), bend(a[1]))), own(bend(a[2])), own(bend(a[3]))];
        // The thumb's own turn at rest, as a right hand's.
        let first = own(thumb[0].turn);
        let hold = |(hands, right): (&[&[f32]; 2], &'static [u16])| {
            let n = hands[usize::from(left)];
            let h = Hold {
                at: [n[0], n[1], n[2]],
                turn: [n[3], n[4], n[5], n[6]],
                elbow: n[7],
                fingers: (0..4).flat_map(|f| finger(f, &n[8 + 4 * f..])).collect(),
                press: finger(0, &n[24..]).to_vec(),
                thumb: n[HAND..].chunks_exact(5).map(|a| [own(product(first, about([a[0], a[1], a[2]]))), own(bend(a[3])), own(bend(a[4]))]).collect(),
                #[cfg(windows)]
                slate_thumb: Vec::new(),
                keys: if left { LEFT_KEYS } else { right },
            };
            #[cfg(windows)]
            let h = Hold { slate_thumb: h.slate_poses(left, thumb[0].place, _size), ..h };
            h
        };
        numbers.iter().zip(RIGHT_KEYS).map(hold).collect()
    }

    fn shoulder(&self, base: &(M, V)) -> (M, V) {
        let turned = mul(&base.0, &matrix(self.clavicle.turn));
        (turned, add(add(base.1, turn(&base.0, self.clavicle.place)), turn(&turned, self.upper.place)))
    }

    /// Rotate towards a distant wrist only as far as needed to keep the elbow
    /// bent. Work in the collarbone parent's space so the same solve works on
    /// either side, including when the torso turns. Bone lengths never change.
    fn reaching_shoulder(&self, base: &(M, V), wrist: V, radius: f32, extra: f32) -> (Q, (M, V)) {
        let rest = self.clavicle.turn;
        let radius = radius - 0.003;
        let normal = self.shoulder(base);
        let delta = sub(wrist, normal.1);
        if extra <= 0.0 || dot(delta, delta) <= radius * radius {
            return (rest, normal);
        }
        let pivot = add(base.1, turn(&base.0, self.clavicle.place));
        let goal = base.0.map(|axis| dot(axis, sub(wrist, pivot)));
        let bone = turn(&matrix(rest), self.upper.place);
        let length = dot(bone, bone).sqrt();
        let far = dot(goal, goal).sqrt();
        if length < 1e-5 || far < 1e-5 {
            return (rest, normal);
        }
        // The law of cosines gives the angle at the root of the collarbone
        // when the wrist is just within reach of the upper arm and forearm.
        let angle = (dot(bone, goal) / (length * far)).clamp(-1., 1.).acos();
        let limit = (length * length + far * far - radius * radius) / (2. * length * far);
        let bend = (angle - limit.clamp(-1., 1.).acos()).clamp(0., SHOULDER_LIMIT.min(extra / length));
        let q = product(about(times(unit(cross(bone, goal)), bend)), rest);
        let turned = mul(&base.0, &matrix(q));
        (q, (turned, add(pivot, turn(&turned, self.upper.place))))
    }

    /// Where the hand is on the Game Boy when each hold counts this much.
    fn grasp(&self, shares: &[f32; HOLD_COUNT]) -> Grasp {
        let all = || self.holds.iter().zip(*shares);
        let at = all().fold([0.0; 3], |sum, (h, share)| add(sum, times(h.at, share)));
        (at, matrix(blend(all().map(|(h, share)| (h.turn, share)))), all().map(|(h, share)| h.elbow * share).sum())
    }

    /// Leads the hand to the Game Boy at `toy` (its turn and the middle of its front).
    fn lead(&self, (clavicle, start): (M, V), toy: &(M, V), (at, turned, elbow): &Grasp) -> Reached {
        let mut shoulder = start;
        let (mut t, mut c) = *toy;
        if self.left {
            shoulder = mirrored(shoulder);
            c = mirrored(c);
            t = [times(mirrored(t[0]), -1.0), mirrored(t[1]), mirrored(t[2])];
        }
        let goal = add(c, turn(&t, *at));
        let mut hand = mul(&t, turned);
        let lengths = (self.fore.place[0], self.hand.place[0]);
        let (mut upper, mut fore) = reach(shoulder, goal, lengths, *elbow);
        if self.left {
            for m in [&mut upper, &mut fore, &mut hand] {
                *m = [mirrored(m[0]), mirrored(m[1]), times(mirrored(m[2]), -1.0)];
            }
        }
        let wrist = add(add(start, times(upper[0], lengths.0)), times(fore[0], lengths.1));
        Reached { clavicle, upper, fore, hand, wrist, goal: if self.left { mirrored(goal) } else { goal } }
    }
}

/// The title's list of bones for one frame.
struct Pose {
    at: usize,
    slots: usize,
}

impl Pose {
    /// # Safety
    /// `slot` is one of the list's.
    unsafe fn world(&self, slot: usize) -> (M, V) {
        let d = unsafe { ((self.at + (self.slots + 1 + slot) * 48) as *const [f32; 12]).read_unaligned() };
        (matrix([d[0], d[1], d[2], d[3]]), [d[4], d[5], d[6]])
    }

    /// Moves a bone `part` of the way to a turn and a place seen from its parent.
    ///
    /// # Safety
    /// As `world`; the title isn't using the list.
    unsafe fn put(&self, slot: usize, q: Q, place: Option<V>, part: f32) {
        let at = (self.at + slot * 48) as *mut [f32; 12];
        let mut d = unsafe { at.read_unaligned() };
        let q = mix([d[0], d[1], d[2], d[3]], q, part);
        d[..4].copy_from_slice(&q);
        if let Some(p) = place {
            for i in 0..3 {
                d[4 + i] += (p[i] - d[4 + i]) * part;
            }
        }
        unsafe { at.write_unaligned(d) }
    }
}

/// Lays both arms over the frame the title has just posed.
///
/// # Safety
/// Called from the title's job for `rig.skel`, after the title's own part.
unsafe fn lay(h: &Host, rig: &Rig, live: &mut Live) {
    let seconds = live.last.elapsed().as_secs_f32();
    live.last = Instant::now();
    if seconds > 0.5 {
        live.eye = None;
    }
    let seconds = seconds.min(0.1);
    let wanted = WANTED.load(Ordering::Relaxed) && now_ms().saturating_sub(TICKED.load(Ordering::Relaxed)) < BEAT;
    // Another console's cartridge: the hands move on the handheld; before they are on it they take the right hold at once.
    let change = if live.part <= 0.0 { 1.0 } else { 1.0 - (-seconds / CHANGE).exp() };
    let hold = HOLD.load(Ordering::Relaxed);
    for (i, share) in live.holds.iter_mut().enumerate() {
        *share += (f32::from(u8::from(i == hold)) - *share) * change;
    }
    let step = if AT_ONCE.load(Ordering::Relaxed) { 1.0 } else { seconds / if wanted { TAKE } else { LEAVE } };
    live.part = (live.part + if wanted { step } else { -step }).clamp(0.0, 1.0);
    PART.store(live.part.to_bits(), Ordering::Relaxed);
    if live.part <= 0.0 {
        live.eye = None;
        return;
    }
    let part = live.part * live.part * (3.0 - 2.0 * live.part);
    let pose = unsafe {
        let (count, slots) = (((rig.skel + 0x1D4) as *const u32).read_unaligned(), ((rig.skel + 0x1D8) as *const i32).read_unaligned());
        let at = (rig.skel as *const usize).read_unaligned();
        if count != rig.count || slots != rig.slots || at == 0 {
            return;
        }
        Pose { at, slots: slots as usize }
    };
    let bases = rig.arms.each_ref().map(|a| unsafe { pose.world(a.base) });
    let shoulders = [rig.arms[0].shoulder(&bases[0]).1, rig.arms[1].shoulder(&bases[1]).1];
    let across = sub(shoulders[0], shoulders[1]);
    let l = across[0].hypot(across[1]).max(1e-6);
    let head = unsafe { pose.world(rig.head).1 };
    // Shoulders an arm's length apart and all of it near the character's middle, or this isn't a pose.
    let near = |p: &V| p.iter().all(|x| x.abs() < 3.0);
    if !(0.1..0.8).contains(&l) || !near(&head) || !shoulders.iter().all(near) {
        live.eye = None;
        return;
    }
    let ahead = [-across[1] / l, across[0] / l];
    let follow = 1.0 - (-seconds / FOLLOW).exp();
    let (eye, ahead) = match live.eye {
        None => (head, ahead),
        Some((e, a)) => {
            let a = [a[0] + (ahead[0] - a[0]) * follow, a[1] + (ahead[1] - a[1]) * follow];
            let l = a[0].hypot(a[1]).max(1e-6);
            (add(e, times(sub(head, e), follow)), [a[0] / l, a[1] / l])
        }
    };
    live.eye = Some((eye, ahead));
    let k = 1.0 / rig.size;
    let up = UP.each_ref().map(|x| f32::from_bits(x.load(Ordering::Relaxed)));
    let eyes = add(eye, times([ahead[0] * EYES[0], ahead[1] * EYES[0], EYES[1]], k));
    #[cfg(windows)]
    let position = crate::windows::hold_position();
    #[cfg(not(windows))]
    let position = ORIGINAL_HOLD;
    let at = live.aim(eyes, ahead, up, k, position, change);

    // Which keys the fingers show.
    let now = DOWN_NOW.load(Ordering::Relaxed) | PRESSED.swap(0, Ordering::Relaxed);
    let mut keys = 0u16;
    for (i, s) in live.shown.iter_mut().enumerate() {
        *s = if now & (1 << i) != 0 { TAP.max(*s) } else { (*s - seconds).max(0.0) };
        keys |= u16::from(*s > 0.0) << i;
    }
    let input = GripInput {
        hold,
        keys,
        #[cfg(windows)]
        slate: crate::windows::world::SLATE_ACTIVE.load(Ordering::Acquire),
        quick: 1.0 - (-seconds / PRESS).exp(),
        carries: usize::from(LEFT.load(Ordering::Relaxed)),
    };
    pose_arms(rig, live, &bases, at, input, |slot, q, place| {
        // SAFETY: all slots come from this validated rig, on its own pose job.
        unsafe { pose.put(slot, q, place, part) }
    });
    // SAFETY: the title's own routine on its own skeleton, as the job itself calls it.
    unsafe {
        let update: extern "win64" fn(usize) = std::mem::transmute(h.title_base() + UPDATE);
        update(rig.skel);
    }
}

struct GripInput {
    hold: usize,
    keys: u16,
    #[cfg(windows)]
    slate: bool,
    quick: f32,
    carries: usize,
}

fn pose_arms(
    rig: &Rig,
    live: &mut Live,
    bases: &[(M, V); 2],
    mut at: (M, V),
    input: GripInput,
    mut put: impl FnMut(usize, Q, Option<V>),
) {
    let GripInput { hold, keys, quick, carries, .. } = input;
    let k = 1.0 / rig.size;
    let grasps = rig.arms.each_ref().map(|arm| arm.grasp(&live.holds));
    let offsets: [V; 2] = std::array::from_fn(|side| {
        let wrist = grasps[side].0;
        let offset = if rig.arms[side].left { mirrored(wrist) } else { wrist };
        turn(&at.0, offset)
    });
    let radii = rig.arms.each_ref().map(|arm| max_reach(arm.fore.place[0], arm.hand.place[0]));
    let extra = (live.distance - BASE_DISTANCE) * k;
    let shoulders = [0, 1].map(|i| {
        rig.arms[i].reaching_shoulder(&bases[i], add(at.1, offsets[i]), radii[i], extra)
    });
    let centres = [0, 1].map(|i| sub(shoulders[i].1.1, offsets[i]));
    at.1 = shared_target(at.1, centres, radii);
    // Feed any remaining reach error from the carrying hand into the second arm.
    for side in [carries, 1 - carries] {
        let arm = &rig.arms[side];
        let (collar, shoulder) = shoulders[side];
        let r = arm.lead(shoulder, &at, &grasps[side]);
        let to = |parent: &M, m: &M| quat(&from(parent, m));
        let wrist = to(&r.fore, &r.hand);
        {
            put(arm.clavicle.slot, collar, Some(arm.clavicle.place));
            put(arm.upper.slot, to(&r.clavicle, &r.upper), Some(arm.upper.place));
            put(arm.fore.slot, to(&r.upper, &r.fore), Some(arm.fore.place));
            put(arm.hand.slot, wrist, Some(arm.hand.place));
            // The bones that spread the wrist's turn along the forearm.
            let turned = 2.0 * wrist[0].atan2(wrist[3]);
            let turned = if turned > std::f32::consts::PI { turned - std::f32::consts::TAU } else if turned < -std::f32::consts::PI { turned + std::f32::consts::TAU } else { turned };
            for (slot, share) in arm.wrist.iter().zip([0.905, 0.5, 0.27]) {
                if let Some(slot) = slot {
                    put(*slot, about([turned * share, 0.0, 0.0]), None);
                }
            }
        }
        // The index finger is on its shoulder button only where there are any.
        let shoulder = if arm.left { emu::L2 } else { emu::R2 };
        let down = &mut live.index[side];
        *down += (f32::from(u8::from(hold == hold_for(Pad::Shoulders) && keys & shoulder != 0)) - *down) * quick;
        let down = *down;
        for (i, bone) in arm.fingers.iter().enumerate() {
            let own = |h: &Hold| h.press.get(i).map_or(h.fingers[i], |p| mix(h.fingers[i], *p, down));
            let q = blend(arm.holds.iter().zip(live.holds).map(|(h, share)| (own(h), share)));
            put(bone.slot, q, Some(bone.place));
        }
        // The thumb: in each hold a blend of its poses, all of it on whatever is pressed.
        let mut thumb = [[[0.0; 4]; 3]; HOLD_COUNT];
        for ((h, w), out) in arm.holds.iter().zip(&mut live.thumbs[side]).zip(&mut thumb) {
            let down = h.keys.iter().filter(|k| keys & **k != 0).count();
            for (i, w) in w.iter_mut().enumerate() {
                let goal = match i.checked_sub(1).map(|i| h.keys.get(i)) {
                    None => f32::from(u8::from(down == 0)),
                    Some(Some(k)) if keys & k != 0 => 1.0 / down as f32,
                    _ => 0.0,
                };
                *w += (goal - *w) * quick;
            }
            let poses = &h.thumb;
            #[cfg(windows)]
            let poses = if input.slate { &h.slate_thumb } else { poses };
            *out = std::array::from_fn(|b| blend(poses.iter().zip(*w).map(|(p, w)| (p[b], w))));
        }
        for (b, bone) in arm.thumb.iter().enumerate() {
            let q = blend(thumb.iter().zip(live.holds).map(|(t, share)| (t[b], share)));
            put(bone.slot, q, Some(bone.place));
        }
        if side == carries {
            // The handheld seen from this hand.
            let turned = from(&r.hand, &at.0);
            let place = |p: V| {
                let d = sub(add(at.1, turn(&at.0, p)), r.goal);
                r.hand.map(|axis| dot(axis, d))
            };
            put(rig.held[side].slot, quat(&turned), Some(place(times(ORIGIN, k))));
            at = (at.0, add(at.1, sub(r.wrist, r.goal)));
        }
    }
}

unsafe extern "win64" fn job(a: usize, b: usize, c: usize, d: usize) -> usize {
    // SAFETY: the title's own job (through any other mod's hook) and its own arguments; it reads this too.
    let (skel, r) = unsafe {
        let skel = ((a + 0x30) as *const usize).read_unaligned();
        let f: unsafe extern "win64" fn(usize, usize, usize, usize) -> usize = std::mem::transmute(ORIGINAL.load(Ordering::Acquire));
        (skel, f(a, b, c, d))
    };
    if skel != 0
        && skel == SKEL.load(Ordering::Acquire)
        && let Some(h) = HOST.get()
        && let Some(rig) = lock(&RIG).clone().filter(|r| r.skel == skel)
    {
        let mut live = lock(&LIVE);
        let live = live.get_or_insert_with(Live::default);
        // SAFETY: the title has just posed this skeleton on this thread.
        if h.memory_ext().run_guarded(|| unsafe { lay(h, &rig, live) }).is_err() {
            SKEL.store(0, Ordering::Release);
        }
    }
    r
}

#[cfg(not(windows))]
fn hook(h: &Host) -> Result<(), String> {
    if HOOK.load(Ordering::Acquire) != 0 {
        return Ok(());
    }
    let _ = HOST.set(*h);
    let base = h.title_base();
    let own = |at: usize, want: &[u8]| {
        let mut b = vec![0u8; want.len()];
        let t = &h.raw().detours_more;
        // SAFETY: the host fills `b` with the title's own bytes.
        unsafe { (t.original_bytes)(t.ctx, base + at, b.as_mut_ptr(), b.len()) && b == want }
    };
    if !own(JOB, &JOB_BYTES) || !own(UPDATE, &UPDATE_BYTES) {
        return Err("not the game version it was made for".into());
    }
    let desc = DetourDesc {
        size: DetourDesc::SIZE_V1_6,
        flags: 0,
        target: base + JOB,
        expected: std::ptr::null(),
        expected_len: 0,
        detour: job as *const () as usize,
        out_original: ORIGINAL.as_ptr(),
    };
    let mut handle = 0u64;
    let t = &h.raw().detours;
    // SAFETY: `job` has the job's signature; `ORIGINAL` is set before the detour goes live.
    let code = unsafe { (t.install)(t.ctx, &raw const desc, &raw mut handle) };
    if code != HOOK_OK {
        return Err(format!("the hook was refused ({code})"));
    }
    HOOK.store(handle, Ordering::Release);
    Ok(())
}

/// Lets go at once and takes the hook out.
#[cfg(not(windows))]
pub fn stop(h: &Host) {
    WANTED.store(false, Ordering::Relaxed);
    SKEL.store(0, Ordering::Release);
    let handle = HOOK.swap(0, Ordering::AcqRel);
    if handle != 0 {
        let t = &h.raw().detours;
        // SAFETY: our own handle.
        unsafe { (t.remove)(t.ctx, handle) };
    }
}

#[cfg(windows)]
fn hook(h: &Host) -> Result<(), String> {
    if HOOK.load(Ordering::Acquire) != 0 { return Ok(()); }
    let _ = HOST.set(*h);
    if read(h, h.title_base() + UPDATE) != Some(UPDATE_BYTES) {
        return Err("unexpected skeleton update routine".into());
    }
    let id = h.install(JOB, &JOB_BYTES, job as *const () as usize, ORIGINAL.as_ptr())?;
    HOOK.store(id, Ordering::Release);
    Ok(())
}

#[cfg(windows)]
pub fn stop(h: &Host) {
    WANTED.store(false, Ordering::Relaxed);
    SKEL.store(0, Ordering::Release);
    let id = HOOK.swap(0, Ordering::AcqRel);
    if id != 0 && !h.remove(id) { HOOK.store(id, Ordering::Release); }
}

fn read<const N: usize>(h: &Host, at: usize) -> Option<[u8; N]> {
    let mut b = [0u8; N];
    (at != 0 && h.memory().read(at, &mut b)).then_some(b)
}
fn pointer(h: &Host, at: usize) -> Option<usize> {
    read::<8>(h, at).map(|b| u64::from_le_bytes(b) as usize).filter(|p| *p > 0xFFFF)
}

impl Rig {
    /// Learns the player's skeleton (script thread).
    fn read(h: &Host, ped: usize, skel: usize) -> Option<Self> {
        let u32_at = |at: usize| read::<4>(h, at).map(u32::from_le_bytes);
        let data = pointer(h, skel + 0x18)?;
        let (count, slots) = (u32_at(skel + 0x1D4)?, u32_at(skel + 0x1D8)? as i32);
        let bones = usize::from(u16::from_le_bytes(read::<2>(h, data + 0x6C)?));
        let table = u32_at(data + 0x18)? as usize;
        if !(1..=4096).contains(&slots) || !(100..=4096).contains(&bones) || !(1..=16384).contains(&table) || count > 8192 {
            return None;
        }
        let list = |at: usize, bytes: usize| {
            let mut b = vec![0u8; bytes];
            h.memory().read(at, &mut b).then_some(b)
        };
        let names = list(pointer(h, data + 0x20)?, table * 8)?;
        let rest = list(pointer(h, data + 0x28)?, bones * 0x50)?;
        let parents = list(pointer(h, data + 0x40)?, bones * 2)?;
        let where_ = list(pointer(h, skel)? + (2 * slots as usize + 1) * 48, bones * 2)?;
        let slot = |i: usize| Some(i16::from_le_bytes([where_[2 * i], where_[2 * i + 1]])).filter(|s| *s >= 0 && i32::from(*s) < slots).map(|s| s as usize);
        let index = |name: &str| {
            let want = joaat(name).to_le_bytes();
            names.chunks_exact(8).find(|c| c[..4] == want).map(|c| u32::from_le_bytes([c[4], c[5], c[6], c[7]]) as usize).filter(|i| *i < bones)
        };
        let bone = |name: &str| {
            let i = index(name)?;
            let f = |k: usize| f32::from_le_bytes(rest[i * 0x50 + 4 * k..][..4].try_into().unwrap());
            Some(Bone { slot: slot(i)?, turn: [f(0), f(1), f(2), f(3)], place: [f(4), f(5), f(6)] })
        };
        let size = 1.0 + f32::from_le_bytes(read::<4>(h, ped + SIZE)?);
        if !(0.7..1.3).contains(&size) {
            return None;
        }
        let palm = bone("skel_r_finger11")?.place[0];
        let numbers = HOLDS.iter().min_by(|a, b| (a.0 - palm).abs().total_cmp(&(b.0 - palm).abs())).map_or(&HOLDS[0].1, |h| &h.1);
        let arm = |left: bool| {
            let name = |what: &str| format!("{}_{what}", if left { "l" } else { "r" });
            let part = |what: &str| bone(&format!("skel_{}", name(what)));
            let clavicle = index(&format!("skel_{}", name("clavicle")))?;
            let up = usize::from(u16::from_le_bytes([parents[2 * clavicle], parents[2 * clavicle + 1]]));
            let mut fingers = Vec::new();
            for f in 1..5 {
                for joint in 0..4 {
                    fingers.push(part(&format!("finger{f}{joint}"))?);
                }
            }
            let thumb = [part("finger00")?, part("finger01")?, part("finger02")?];
            let holds = Arm::solved_holds(left, &fingers, &thumb, numbers, size);
            Some(Arm {
                left,
                base: slot(up)?,
                clavicle: part("clavicle")?,
                upper: part("upperarm")?,
                fore: part("forearm")?,
                hand: part("hand")?,
                wrist: ["wrist01", "wrist02", "wrist03"].map(|w| bone(&format!("rb_{}", name(w))).map(|b| b.slot)),
                fingers,
                thumb,
                holds,
            })
        };
        let arms = [arm(false)?, arm(true)?];
        Some(Self { skel, count, slots, size, head: bone("skel_head")?.slot, arms, held: [bone("ph_r_hand")?, bone("ph_l_hand")?] })
    }
}

/// The world's way up in the character's space (script thread).
fn up(h: &Host, [a, b]: [u64; 2]) -> Option<V> {
    let height = |p: V| {
        let [x, y, z] = p.map(|v| u64::from(v.to_bits()));
        // SAFETY: called on the title's script thread; the arguments are plain values.
        unsafe { h.natives().call::<2>(OFFSET_IN_WORLD, &[a, b, x | y << 32, z]) }.map(|r| f32::from_bits(r[1] as u32))
    };
    let foot = height([0.0; 3])?;
    let up = [height([1.0, 0.0, 0.0])? - foot, height([0.0, 1.0, 0.0])? - foot, height([0.0, 0.0, 1.0])? - foot];
    (0.9..1.1).contains(&dot(up, up)).then(|| unit(up))
}

/// The script thread's side.
#[derive(Default)]
pub struct Grip {
    /// The character and skeleton in `RIG`.
    of: (usize, usize),
    /// Why it can't be done with this game or character; said once.
    off: bool,
}

impl Grip {
    /// Once per script tick; `on` = the handheld is out and in the hand of this character, `true` = in the
    /// left one. `able` = the character is well.
    pub fn tick(&mut self, h: &Host, on: Option<([u64; 2], bool)>, able: bool, at_once: bool) {
        AT_ONCE.store(at_once, Ordering::Relaxed);
        let held = on.is_some() && able && !self.off;
        if let Some((ped, left)) = on {
            LEFT.store(left, Ordering::Relaxed);
            for (to, x) in UP.iter().zip(up(h, ped).unwrap_or([0.0, 0.0, 1.0])) {
                to.store(x.to_bits(), Ordering::Relaxed);
            }
        }
        TICKED.store(now_ms(), Ordering::Relaxed);
        WANTED.store(held, Ordering::Relaxed);
        if !able {
            self.forget();
            return;
        }
        if !held {
            if self.of.1 != 0 && f32::from_bits(PART.load(Ordering::Relaxed)) <= 0.0 {
                self.forget();
            }
            return;
        }
        let now = pointer(h, h.title_base() + PLAYER).and_then(|ped| {
            let method = pointer(h, pointer(h, ped)? + SKELETON_OF)?;
            // SAFETY: the character's own method, which only hands out a pointer; under the host's guard.
            let skel = unsafe { h.memory().call_win64(method, &[ped as u64]) }.ok()? as usize;
            (skel > 0xFFFF).then_some((ped, skel))
        });
        let Some(now) = now else {
            self.forget();
            return;
        };
        if now == self.of {
            return;
        }
        self.forget();
        let rig = hook(h).and_then(|()| Rig::read(h, now.0, now.1).ok_or_else(|| "an unknown skeleton".into()));
        match rig {
            Ok(rig) => {
                h.log(LogLevel::Info, &format!("hands: ready, size {:.3}, {} bones", rig.size, rig.count));
                *lock(&RIG) = Some(Arc::new(rig));
                self.of = now;
                WANTED.store(true, Ordering::Relaxed);
                SKEL.store(now.1, Ordering::Release);
            }
            Err(why) => {
                self.off = true;
                WANTED.store(false, Ordering::Relaxed);
                h.log(LogLevel::Warn, &format!("hands: the game's own pose stays, {why}"));
            }
        }
    }

    /// Lets go of the skeleton at once.
    pub fn forget(&mut self) {
        if self.of.1 == 0 {
            return;
        }
        SKEL.store(0, Ordering::Release);
        self.of = (0, 0);
        *lock(&LIVE) = None;
        PART.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: V, b: V, by: f32) -> bool {
        dot(sub(a, b), sub(a, b)).sqrt() < by
    }

    fn arm(left: bool) -> Arm {
        let z = if left { -1.0 } else { 1.0 };
        let own = |q: Q| if left { other_bone(q) } else { q };
        let bone = |turn: Q, place: V| Bone { slot: 0, turn, place };
        Arm {
            left,
            base: 0,
            clavicle: bone(own(whole([0.13, 0.75, -0.26, 0.6])), [-0.038, 0.063, -0.023 * z]),
            upper: bone([0.0, 0.0, 0.0, 1.0], [0.166, 0.0, 0.0]),
            fore: bone([0.0, 0.0, 0.0, 1.0], [0.2995, 0.0, 0.0]),
            hand: bone([0.0, 0.0, 0.0, 1.0], [0.2588, 0.0, 0.0]),
            wrist: [None; 3],
            fingers: Vec::new(),
            thumb: [Bone::default(); 3],
            holds: Vec::new(),
        }
    }

    fn grasp() -> Grasp {
        ([0.08, 0.03, -0.128], matrix(whole([0.6, -0.3, 0.2, 0.7])), 0.35)
    }

    #[test]
    fn the_hand_arrives_where_the_grip_wants_it() {
        for left in [false, true] {
            let a = arm(left);
            let base = (matrix(whole([0.1, 0.2, 0.68, 0.7])), [-0.05, 0.36, 0.29]);
            let shoulder = a.shoulder(&base).1;
            // Somewhere within reach, turned a little.
            let toy = (matrix(whole([-0.3, 0.05, 0.02, 0.95])), add(shoulder, [if left { 0.15 } else { -0.15 }, 0.33, -0.05]));
            let r = a.lead(a.shoulder(&base), &toy, &grasp());
            let side = if left { mirrored(grasp().0) } else { grasp().0 };
            assert!(near(r.wrist, add(toy.1, turn(&toy.0, side)), 1e-4), "{left}: {:?}", r.wrist);
            for m in [r.upper, r.fore, r.hand] {
                assert!(near(cross(m[0], m[1]), m[2], 1e-4), "{left}: not a turn");
            }
            // The elbow bends the way elbows do: about its own z, forwards.
            let bend = from(&r.upper, &r.fore);
            assert!(bend[0][1] > 0.1 && bend[0][2].abs() < 1e-4, "{left}: {bend:?}");
        }
    }

    #[test]
    fn the_left_hand_is_the_right_one_in_a_mirror() {
        let toy = (matrix(whole([-0.3, 0.0, 0.0, 0.95])), [0.0, 0.7, 0.2]);
        let hands = [false, true].map(|left| {
            let a = arm(left);
            let base = (matrix([0.0, 0.0, 0.0, 1.0]), [0.0, 0.36, 0.29]);
            a.lead(a.shoulder(&base), &toy, &grasp()).hand
        });
        assert!(near(hands[0][0], mirrored(hands[1][0]), 1e-4) && near(hands[0][1], mirrored(hands[1][1]), 1e-4));
    }

    #[test]
    fn the_game_boy_is_level_on_a_leaning_bike() {
        let ahead = [0.6, 0.8];
        let straight = held_level(ahead, [0.0, 0.0, 1.0], DOWN);
        assert!(near(straight[0], [0.8, -0.6, 0.0], 1e-6) && straight[1][2] < -0.5 && straight[2][2] > 0.5);
        for up in [[0.1, 0.0, 1.0], [-0.2, 0.1, 0.9], [0.0, 0.3, 1.0]].map(unit) {
            let toy = held_level(ahead, up, DOWN);
            assert!(dot(toy[0], up).abs() < 1e-5, "{up:?}: not level");
            assert!(near(toy[1], straight[1], 1e-6) && near(cross(toy[0], toy[1]), toy[2], 1e-5), "{up:?}: turned away");
        }
        // Upside down it stays with the hands.
        assert!(dot(held_level(ahead, [0.0, 0.0, -1.0], DOWN)[0], straight[0]) > 0.8);
    }

    #[test]
    fn free_look_lifts_the_lcd_toward_eye_level_and_returns_to_the_original_grip() {
        let mut live = Live::default();
        let eyes = [0.12, -0.20, 0.63];
        let ahead = [0.6, 0.8];
        let up = unit([0.1, -0.2, 1.0]);
        let normal = live.aim(eyes, ahead, up, 1.0, ORIGINAL_HOLD, 1.0);
        assert_eq!(normal.0, held_level(ahead, up, DOWN));
        let mut prev = normal.1;
        for height in [DEFAULT_HEIGHT, 0] {
            for frame in 0..90 {
                let (shell, at) = live.aim(eyes, ahead, up, 1.0, (height, DEFAULT_DISTANCE), 1.0 - (-1.0 / (60.0 * CHANGE)).exp());
                let dz = at[2] - prev[2];
                assert!(dz.abs() < 0.025 && if height > 0 { dz >= 0.0 } else { dz <= 0.0 });
                if frame == 0 { assert!(dz.abs() > 0.01); }
                assert!(near(sub(at, eyes), times(shell[1], BASE_DISTANCE), 1e-6));
                assert!(dot(shell[0], up).abs() < 1e-5);
                prev = at;
            }
            if height > 0 {
                assert!((0.14..0.145).contains(&(prev[2] - normal.1[2])));
                assert!((0.05..0.06).contains(&(eyes[2] - prev[2])));
            } else {
                assert_eq!(prev, normal.1);
            }
        }
        for height in 1..HEIGHTS.len() {
            let (shell, at) = live.aim(eyes, ahead, up, 1.0, (height, DEFAULT_DISTANCE), 1.0);
            assert!(at[2] > prev[2] && at[2] <= eyes[2]);
            assert!(near(sub(at, eyes), times(shell[1], BASE_DISTANCE), 1e-6));
            prev = at;
        }
        assert_eq!(prev[2], eyes[2]);
    }

    #[test]
    fn distance_eases_along_the_viewing_direction_and_returns_to_the_close_up() {
        let eyes = [0.12, -0.2, 0.63];
        let ahead = [0.6, 0.8];
        let up = [0.0, 0.0, 1.0];
        let change = 1.0 - (-1.0 / (60.0 * CHANGE)).exp();
        for size in [1.027, 0.942] {
            let mut live = Live::default();
            let original = live.aim(eyes, ahead, up, 1.0 / size, ORIGINAL_HOLD, 1.0);
            for height in 0..HEIGHTS.len() {
                for distance in [0, 4, 1, 3, 2] {
                    let target = DISTANCES[distance].1;
                    let mut prev = live.distance;
                    for _ in 0..90 {
                        let (shell, centre) = live.aim(eyes, ahead, up, 1.0 / size, (height, distance), change);
                        let d = live.distance;
                        assert!((d - target).abs() <= (prev - target).abs());
                        assert!((d - prev).abs() < 0.026);
                        assert!(near(sub(centre, eyes), times(shell[1], d / size), 1e-6));
                        prev = d;
                    }
                    assert_eq!(live.pitch, HEIGHTS[height].1);
                    assert_eq!(live.distance, target);
                }
            }
            live.aim(eyes, ahead, up, 1.0 / size, (HEIGHTS.len() - 1, 0), 1.0);
            for _ in 0..90 {
                live.aim(eyes, ahead, up, 1.0 / size, ORIGINAL_HOLD, change);
            }
            assert_eq!(live.aim(eyes, ahead, up, 1.0 / size, ORIGINAL_HOLD, change), original);
        }
    }

    #[test]
    fn turns_come_back_from_matrices() {
        for q in [[0.1, 0.2, 0.3, 0.9], [0.9, 0.1, -0.2, 0.05], [0.0, 0.95, 0.1, -0.1], [0.1, -0.1, 0.99, 0.0]] {
            let q = whole(q);
            let r = quat(&matrix(q));
            assert!((0..4).map(|i| q[i] * r[i]).sum::<f32>().abs() > 0.9999, "{q:?} {r:?}");
        }
        assert_eq!(joaat("skel_r_hand"), joaat("SKEL_R_Hand"));
    }

    #[test]
    fn every_hold_is_complete() {
        for (palm, holds) in &HOLDS {
            assert!((0.04..0.1).contains(palm));
            for (hands, right) in holds.iter().zip(RIGHT_KEYS) {
                for (hand, keys) in hands.iter().zip([right, LEFT_KEYS]) {
                    assert!(hand.len() == HAND + 5 * (1 + keys.len()) && keys.len() < POSES && hand.iter().all(|x| x.is_finite()));
                    assert!((hand[3..7].iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-3);
                }
            }
        }
    }

    #[test]
    fn a_finger_is_on_every_button() {
        for pad in Pad::ALL {
            let hold = hold_for(pad);
            let shoulders = if hold == hold_for(Pad::Shoulders) { emu::L2 | emu::R2 } else { 0 };
            let on = RIGHT_KEYS[hold].iter().chain(LEFT_KEYS).fold(shoulders, |all, k| all | k);
            assert_eq!(pad.keys() & !on, 0, "{pad:?}");
        }
    }

    #[test]
    fn shared_grip_moves_only_as_far_as_both_arms_need() {
        let centres = [[0.3, 0.0, 0.0], [-0.3, 0.0, 0.0]];
        let project = |want| shared_target(want, centres, [0.5; 2]);
        assert_eq!(project([0.0, 0.2, 0.0]), [0.0, 0.2, 0.0]);
        assert!(near(project([0.6, 0.0, 0.0]), [0.2, 0.0, 0.0], 1e-6));
        assert!(near(project([0.0, 0.65, 0.0]), [0.0, 0.4, 0.0], 1e-6));
    }

    // Give the synthetic skeleton independent slots. Use the same solved holds and
    // joint decoder as a live character, without reading game memory.
    fn walking_rig(profile: usize) -> Rig {
        let size = [1.027, 0.942][profile];
        let bone = |slot, x| Bone { slot, turn: about([0.0; 3]), place: [x, 0.0, 0.0] };
        let arms = [false, true].map(|left| {
            let first = 23 * usize::from(left);
            let mut a = arm(left);
            a.clavicle = bone(first, 0.0);
            a.upper = bone(first + 1, if left { -0.18 } else { 0.18 });
            a.fore.slot = first + 2;
            a.hand.slot = first + 3;
            a.fingers = (0..16).map(|i| bone(first + 4 + i, if i % 4 == 0 { 0.06 } else { 0.02 })).collect();
            a.thumb = std::array::from_fn(|i| bone(first + 20 + i, 0.028));
            a.holds = Arm::solved_holds(left, &a.fingers, &a.thumb, &HOLDS[profile].1, size);
            a
        });
        Rig {
            skel: 0, count: 48, slots: 48, size, head: 0,
            arms, held: [bone(46, 0.0), bone(47, 0.0)],
        }
    }

    fn child((parent, pos): (M, V), bone: Bone) -> (M, V) {
        (mul(&parent, &matrix(bone.turn)), add(pos, turn(&parent, bone.place)))
    }

    #[cfg(windows)]
    #[test]
    fn slate_thumb_rays_land_on_the_new_caps_for_both_characters() {
        use crate::{body, windows::slate};
        for profile in 0..HOLDS.len() {
            let rig = walking_rig(profile);
            for a in &rig.arms {
                let h = &a.holds[hold_for(Pad::Shoulders)];
                let mut palm = (matrix(whole(h.turn)), h.at);
                if a.left {
                    palm = ([mirrored(palm.0[0]), mirrored(palm.0[1]), times(mirrored(palm.0[2]), -1.0)], mirrored(h.at));
                }
                let root = child(palm, a.thumb[0]).1;
                let aim = |[x, z]: [f32; 2]| unit(sub(times([x, -0.002, z], 1.0 / rig.size), root));
                let check = |key, before, after| {
                    let i = h.keys.iter().position(|k| *k == key).unwrap() + 1;
                    let (old, new) = (h.thumb[i], h.slate_thumb[i]);
                    assert_eq!(old[1..], new[1..]);
                    // Express the original contact ray in the first joint's
                    // frame, then turn it back into shell space using Slate.
                    let ray = mul(&palm.0, &matrix(whole(old[0]))).map(|axis| dot(axis, aim(before)));
                    let actual = turn(&mul(&palm.0, &matrix(new[0])), ray);
                    assert!(near(actual, aim(after), 1e-5), "profile {profile}, key {key}");
                };
                if a.left {
                    check(emu::SELECT, body::SELECT, slate::SELECT);
                    for (key, axis, sign) in [(emu::UP, 1, 1.0), (emu::DOWN, 1, -1.0), (emu::LEFT, 0, -1.0), (emu::RIGHT, 0, 1.0)] {
                        let (mut old, mut new) = (body::PAD, slate::PAD);
                        old[axis] += sign * body::PAD_SIZE[0] * 2.0 / 3.0;
                        new[axis] += sign * 0.00866 * 2.0 / 3.0;
                        check(key, old, new);
                    }
                } else {
                    check(emu::A, body::A, slate::A);
                    check(emu::B, body::B, slate::B);
                    check(emu::START, body::START, slate::START);
                    assert_eq!(&h.thumb[4..], &h.slate_thumb[4..]); // no X/Y caps
                }
                assert_ne!(h.thumb[0][0], h.slate_thumb[0][0]);
            }
        }
    }

    #[test]
    fn walking_keeps_thumbs_and_index_fingers_on_their_controls() {
        check_walking_grip(false);
    }

    #[cfg(windows)]
    #[test]
    fn walking_keeps_both_hands_on_the_slate_at_every_height_and_distance() {
        check_walking_grip(true);
    }

    fn check_walking_grip(_slate: bool) {
        for profile in 0..HOLDS.len() {
            let rig = walking_rig(profile);
            for carries in 0..2 {
                let mut live = Live::default();
                // Explicit thumb poses in the solved tables: rest, A/B and all four directions.
                for (pad, keys, thumbs) in [
                    (Pad::Plain, emu::A | emu::UP, [1, 1]),
                    (Pad::Plain, emu::B | emu::DOWN, [2, 2]),
                    (Pad::Shoulders, emu::START | emu::SELECT, [3, 5]),
                    (Pad::Shoulders, emu::A | emu::LEFT | emu::L2, [1, 3]),
                    (Pad::Four, emu::B | emu::RIGHT | emu::R2, [2, 4]),
                    (Pad::Shoulders, emu::L2 | emu::R2, [0, 0]),
                    (Pad::Six, emu::A | emu::UP, [4, 1]),
                ] {
                    let hold = hold_for(pad);
                    live.holds = [0.0; HOLD_COUNT];
                    live.holds[hold] = 1.0;
                    let mut corrected = false;
                    live.pitch = DOWN;
                    let combinations = HEIGHTS.len() * DISTANCES.len();
                    // At each setting, test a long stride, a normal stride and
                    // a lower, reclined seated pose with slight torso movement.
                    for frame in 0..144 * (combinations + 1) {
                        let phase_frame = frame % 144;
                        let seated = phase_frame >= 96;
                        let phase = frame as f32 * std::f32::consts::TAU / 48.0;
                        let (s, c) = phase.sin_cos();
                        // Shoulder swing, head bob and a delayed, turning aim. Exaggerate the
                        // long stride so the far wrist would slide if solved independently.
                        let base = if seated {
                            (matrix(about([0.19 + 0.02 * c, 0.02 * s, 0.08 * s])), [0., -0.10, -0.31])
                        } else {
                            (matrix(about([0.06 * c, 0.08 * s, 0.44 * s])), [0.04 * s, 0.03 * c, 0.02 * s])
                        };
                        let bases = [base; 2];
                        let yaw = if seated { -0.08 * s } else { 0.31 * c };
                        let ahead = [yaw.sin(), yaw.cos()];
                        let up = unit([0.06 * s, 0.03 * c, 1.0]);
                        let normal = [0.065 * c, 0.51 + 0.10 * s, 0.03 * c];
                        let distance = BASE_DISTANCE / rig.size;
                        // Check one ordinary, reachable stride as well as a stretch to the arm limit.
                        let eyes = if seated {
                            add(base.1, turn(&base.0, [0., 0.055, 0.22]))
                        } else if phase_frame < 48 {
                            sub(normal, times(held_level(ahead, up, DOWN)[1], distance))
                        } else {
                            add(base.1, [0.0, 0.025, 0.22])
                        };
                        // Walk through every pair, then switch back to the close-up, holding the keys.
                        let step = frame / 144;
                        let position = if step == combinations { ORIGINAL_HOLD } else {
                            (step % HEIGHTS.len(), step / HEIGHTS.len())
                        };
                        let aim = live.aim(eyes, ahead, up, 1.0 / rig.size, position, 1.0 - (-1.0 / (60.0 * CHANGE)).exp());
                        let input = GripInput {
                            hold, keys, quick: 1.0 - (-1.0 / (60.0 * PRESS)).exp(), carries,
                            #[cfg(windows)]
                            slate: _slate,
                        };
                        let mut bones = [Bone::default(); 48];
                        pose_arms(&rig, &mut live, &bases, aim, input, |slot, turn, place| {
                            bones[slot] = Bone { slot, turn, place: place.unwrap() };
                        });
                        if frame < 24 {
                            continue; // Let the button press settle.
                        }
                        // Forward kinematics from the emitted local joints, including the
                        // attachment bone. Comparing IK goals alone would hide a short arm.
                        let hands = rig.arms.each_ref().map(|a| {
                            [a.clavicle, a.upper, a.fore, a.hand].map(|b| bones[b.slot]).into_iter().fold(base, child)
                        });
                        let (shell, origin) = child(hands[carries], bones[rig.held[carries].slot]);
                        let centre = sub(origin, turn(&shell, times(ORIGIN, 1.0 / rig.size)));
                        for arm in &rig.arms {
                            let joint = bones[arm.clavicle.slot];
                            let root = child(base, joint);
                            let start = child(root, bones[arm.upper.slot]).1;
                            let span = sub(start, root.1);
                            assert!((dot(span, span).sqrt() - 0.18).abs() < 1e-5);
                            assert!(joint.turn[3] >= (SHOULDER_LIMIT * 0.5).cos() - 1e-6);
                            if live.distance <= BASE_DISTANCE {
                                assert_eq!(joint.turn, arm.clavicle.turn);
                            }
                        }
                        if phase_frame >= 48 {
                            assert!(near(centre, aim.1, 0.00005), "hold {position:?} missed: profile {profile}, frame {frame}, seated {seated}, error {:?}", sub(centre, aim.1));
                            if seated {
                                let d = sub(centre, eyes);
                                assert!((dot(d, d).sqrt() * rig.size - DISTANCES[position.1].1).abs() < 0.00005);
                            }
                            if position.0 == HEIGHTS.len() - 1 && matches!(phase_frame, 95 | 143) {
                                assert!((centre[2] - eyes[2]).abs() < 0.00005, "shell below eye level");
                            }
                        }
                        corrected |= !near(centre, aim.1, 0.001);
                        for side in 0..2 {
                            let a = &rig.arms[side];
                            let h = &a.holds[hold];
                            let mut palm = (matrix(whole(h.turn)), h.at);
                            if a.left {
                                palm = ([mirrored(palm.0[0]), mirrored(palm.0[1]), times(mirrored(palm.0[2]), -1.0)], mirrored(h.at));
                            }
                            let shoulder = if a.left { emu::L2 } else { emu::R2 };
                            let index = if pad.shoulders() && keys & shoulder != 0 { &h.press[..] } else { &h.fingers[..4] };
                            let poses = &h.thumb;
                            #[cfg(windows)]
                            let poses = if _slate { &h.slate_thumb } else { poses };
                            for (finger, expected) in [
                                (&a.thumb[..], &poses[thumbs[side]][..]),
                                (&a.fingers[..4], index),
                            ] {
                                let (m, pos) = finger.iter().map(|b| bones[b.slot]).fold(hands[side], child);
                                let tip = add(pos, times(m[0], 0.014));
                                let local = shell.map(|axis| dot(axis, sub(tip, centre)));
                                let (m, pos) = finger.iter().zip(expected).map(|(b, q)| Bone { turn: *q, ..*b }).fold(palm, child);
                                let want = add(pos, times(m[0], 0.014));
                                assert!(near(local, want, 0.00005), "{pad:?} key {keys} side {side} frame {frame}: {local:?} != {want:?}");
                            }
                        }
                    }
                    assert!(corrected, "the stride never reached the IK limit");
                }
            }
        }
    }

    #[test]
    fn halfway_between_two_holds_is_in_the_middle() {
        let hold = |x: f32, turn: Q| Hold {
            at: [x, 0.0, 0.0], turn, elbow: x, fingers: Vec::new(), press: Vec::new(), thumb: Vec::new(), keys: &[],
            #[cfg(windows)]
            slate_thumb: Vec::new(),
        };
        let q = |a: f32| about([0.0, 0.0, a]);
        // The same turn has two signs.
        let a = Arm { holds: vec![hold(1.0, q(0.2)), hold(5.0, q(1.0)), hold(3.0, q(0.6).map(|x| -x))], ..arm(false) };
        let (at, turned, elbow) = a.grasp(&[0.5, 0.0, 0.5]);
        assert!(near(at, [2.0, 0.0, 0.0], 1e-5) && (elbow - 2.0).abs() < 1e-5 && near(turned[0], [0.4f32.cos(), 0.4f32.sin(), 0.0], 1e-4), "{at:?} {turned:?}");
    }
}
