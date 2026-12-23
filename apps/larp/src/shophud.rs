//! The mod's prompts and notices in the title's own look (HUD work,
//! 2026-12-11; notes in phone-mod\HUD.md). The title draws them itself:
//!
//! - A line that asks for a held Y ("Hold Y   Collect $8,336 from The
//!   Vault") becomes one of the title's own interaction prompts, of the kind
//!   its scripts put on rental cars (round Y glyph with its hold ring, the
//!   action in the title's font, its fade), on the player's own entity beside
//!   him. Once the title has taken it up (drawn bright) the title takes the
//!   hold of Y and its end counts as the held Y; before that a hold is larp's
//!   own, as with its panel (`settings::shop::set_door_title_y`). A price
//!   needs the ring, or its line on the screen (`Read`).
//! - A line that only tells ("Entering Bayside Apartment.", "Collected $1,806
//!   from RON Car Wash - Salton") is shown on the title's objective line.
//!
//! Text the mod chooses reaches the title through the one form its text
//! natives read: a script value whose +0x18 holds an object whose vtable
//! slot 3, called (object, 1), gives a C string [D: FUN_142055010 /
//! FUN_14100b8b0]. The natives copy the string at once
//! (SET_INTERACTION_ACTION_TEXT -> FUN_1420f48d0, _SHOW_OBJECTIVE_TEXT ->
//! FUN_141504870), so the value lives on the stack for the call.
//!
//! Off with `LARP_SHOP_HUD=0`, and by itself when this is not build
//! 1794606036 or a native is not where it was: then larp's overlay panel
//! shows every line, as before.

use crate::modaddr::{Addr, internal, vise};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use larp_hle::settings::shop as menu;

use crate::shop::call;
use crate::shopprompt::Source;

/// The PE time stamp of build 1794606036.
const BUILD: u32 = 0x6af7_83d4;

/// Natives (offsets from the image start) with their ids, which each
/// handler stores when the script VM asks for it: the build check looks
/// for the id in the handler's first bytes.
/// The 12-cell create the scripts use (definition; place; entity; offset;
/// four flags), not CREATE_INTERACTION_PROMPT_WITH_PARAMS (run 300).
const CREATE_PROMPT: (Addr, u64) = (vise::PLAYER::_REGISTER_INTERACTION_GROUP, vise::PLAYER::_REGISTER_INTERACTION_GROUP.id());
const ADD_PROMPT_FLAG: (Addr, u64) = (vise::PLAYER::_ADD_INTERACTION_GROUP_FLAG, vise::PLAYER::_ADD_INTERACTION_GROUP_FLAG.id());
const ADD_ACTION_FLAG: (Addr, u64) = (vise::PLAYER::_ADD_INTERACTION_OPTION_FLAG, vise::PLAYER::_ADD_INTERACTION_OPTION_FLAG.id());
/// The progress of a hold (type 3) action, 0 to 1 (FUN_144516dd0).
const PROGRESS: (Addr, u64) = (vise::PLAYER::_GET_PLAYER_HOLD_PROGRESS, vise::PLAYER::_GET_PLAYER_HOLD_PROGRESS.id());
/// The id of an action of a prompt, used here as a read (prompt, action
/// name). VISE calls it _ADD_INTERACTION_OPTION.
const GET_ACTION: (Addr, u64) = (vise::PLAYER::_ADD_INTERACTION_OPTION, vise::PLAYER::_ADD_INTERACTION_OPTION.id());
const SET_ACTION_TEXT: (Addr, u64) = (vise::PLAYER::_SET_PLAYER_ACTION_PROMPT_LABEL_TEXT, vise::PLAYER::_SET_PLAYER_ACTION_PROMPT_LABEL_TEXT.id());
const REMOVE_PROMPT: (Addr, u64) = (vise::PLAYER::_UNREGISTER_INTERACTION_GROUP, vise::PLAYER::_UNREGISTER_INTERACTION_GROUP.id());
const SHOW_OBJECTIVE: (Addr, u64) = (vise::UILOG::UILOG_SET_CACHED_OBJECTIVE, vise::UILOG::UILOG_SET_CACHED_OBJECTIVE.id());
const PRINT_OBJECTIVE: (Addr, u64) = (vise::UILOG::_UILOG_PRINT_CACHED_OBJECTIVE, vise::UILOG::_UILOG_PRINT_CACHED_OBJECTIVE.id());
const CLEAR_OBJECTIVE: (Addr, u64) = (vise::UILOG::_CLEAR_CACHED_OBJECTIVE, vise::UILOG::_CLEAR_CACHED_OBJECTIVE.id());
/// GET_ID_OF_THIS_THREAD (no argument).
const THIS_THREAD: Addr = vise::SCRIPT::GET_ID_OF_THIS_THREAD;
const GET_ENTITY_COORDS: Addr = vise::ENTITY::GET_ENTITY_COORDS;
/// GET_GAMEPLAY_CAM_COORD (no argument).
const CAMERA_COORD: Addr = vise::CAMERA::GET_GAMEPLAY_CAM_COORD;
const NATIVES: [(Addr, u64); 10] = [CREATE_PROMPT, ADD_PROMPT_FLAG, ADD_ACTION_FLAG, PROGRESS, GET_ACTION, SET_ACTION_TEXT, REMOVE_PROMPT, SHOW_OBJECTIVE, PRINT_OBJECTIVE, CLEAR_OBJECTIVE];

#[cfg(target_os = "linux")]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

/// `len` bytes at `at`, or none if any of them cannot be read.
pub(crate) fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x2000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults, on
    // memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn read_u32(at: usize) -> Option<u32> {
    read(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Why this image is not the one the offsets are for, if it is not.
fn build_check(image: usize) -> Result<(), String> {
    if read(image, 2).as_deref() != Some(b"MZ") {
        return Err("no image header".into());
    }
    let pe = read_u32(image + 0x3c).ok_or("no PE offset")? as usize;
    let stamp = read_u32(image + pe + 8).ok_or("no PE time stamp")?;
    // With the resolver on, the natives below are found by id in any build.
    if stamp != BUILD && !crate::modaddr::resolving() {
        return Err(format!("time stamp {stamp:#x}, not build 1794606036's {BUILD:#x}"));
    }
    for (rva, id) in NATIVES {
        let body = read(image + rva, 0x100).ok_or_else(|| format!("title+{rva:#x} cannot be read"))?;
        if !body.windows(8).any(|w| w == id.to_le_bytes()) {
            return Err(format!("title+{rva:#x} is not native {id:#018x}"));
        }
    }
    Ok(())
}

/// 0 not yet checked, 1 on, 2 off.
static STATE: AtomicU8 = AtomicU8::new(0);

/// A text the title's text natives read (see the module's comment).
#[repr(C)]
struct TextObject {
    vtable: *const TextFn,
    text: [u8; 512],
}

type TextFn = extern "win64" fn(*const TextObject, u32) -> *const u8;

extern "win64" fn text_of(object: *const TextObject, _flag: u32) -> *const u8 {
    // SAFETY: only ever called on a TextObject made by `with_text`, while
    // it lives (the title copies the string inside the native call).
    unsafe { (*object).text.as_ptr() }
}

extern "win64" fn no_text(_object: *const TextObject, _flag: u32) -> *const u8 {
    std::ptr::null()
}

/// Slot 3 gives the text; the others are never called by the paths used
/// (FUN_142055010 calls slot 3 only) and give nothing if they were.
static VTABLE: [TextFn; 8] = [no_text, no_text, no_text, text_of, no_text, no_text, no_text, no_text];

/// The script value: +0x18 holds the text object.
#[repr(C)]
struct TextValue {
    unused: [u64; 3],
    object: *const TextObject,
}

/// Calls `f` with a script value holding `text` (at most 511 bytes; cut at
/// a character boundary).
pub(crate) fn with_text<R>(text: &str, f: impl FnOnce(u64) -> R) -> R {
    let mut object = TextObject { vtable: VTABLE.as_ptr(), text: [0; 512] };
    let mut end = text.len().min(511);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    object.text[..end].copy_from_slice(&text.as_bytes()[..end]);
    // '~' starts the title's text markup (button icons, colours): never ours.
    for b in &mut object.text[..end] {
        if *b == b'~' {
            *b = b'-';
        }
    }
    let value = TextValue { unused: [0; 3], object: &object };
    f(&value as *const TextValue as u64)
}

/// The prompt the title shows for the mod now.
struct Shown {
    prompt: u32,
    action: u32,
    text: String,
    /// The words on its button.
    label: String,
    made: Instant,
    /// The title's hold of it ended (counted once until it falls back).
    held: bool,
    /// Last logged: whether the title had taken it up, progress in tenths.
    seen: (u32, u32),
    /// The progress last read, and when Y was last seen down.
    last: f32,
    y_seen: Option<Instant>,
    light: Light,
    /// Its line is shown without it, because the prompt is out of view.
    hidden: bool,
}

/// Whether the title has taken a prompt up (bright) or not (dim), and since
/// when.
struct Light {
    bright: bool,
    since: Instant,
}

/// A prompt that is dim for this long is most likely out of view. While it
/// hung 1.2 m ahead of the player, a camera that looked them in the face had it
/// behind itself: two holds at $2,695,000 were lost there (run
/// homescout-20261222-124126-752). Above the player (OFFSET) only a camera that
/// looks elsewhere has it out of view.
const OUT_OF_VIEW: Duration = Duration::from_secs(1);

impl Light {
    /// Whether the prompt has been dim for so long that a price has to show
    /// elsewhere.
    fn out(&mut self, bright: bool, now: Instant) -> bool {
        if self.bright != bright {
            *self = Light { bright, since: now };
        }
        !bright && now - self.since >= OUT_OF_VIEW
    }
}

/// A press of Y at a prompt that shows no progress for this long is lost. The
/// whole ring takes 0.6 s.
const LOST: Duration = Duration::from_millis(600);
/// A prompt is not made again sooner than this after the last time.
const RENEWED: Duration = Duration::from_secs(3);
/// After so many times without a ring the line shows without a prompt.
const RENEWALS: u8 = 2;

/// Finds a prompt that takes no press although the press is the title's. Two
/// holds went to a prompt that was taken up and bright and showed no progress
/// (runs homescout-20261222-102133-309 and -135503-884). Both prompts hung on
/// the player and had gone dim and bright again while the test's scripted
/// cameras changed. 153 holds on the player without such a camera all worked,
/// 19 of them on a prompt that had been dim. The title's own reason is not
/// known; a new prompt took the next hold.
#[derive(Default)]
struct Watch {
    down: bool,
    /// The start of a press that has shown no progress yet, and whether the
    /// prompt was bright then.
    press: Option<(Instant, bool)>,
    renewed: Option<Instant>,
    /// How many presses at the lines of this source were lost since the last
    /// ring. The amount in a line may change on its own.
    src: Option<Source>,
    lost: u8,
}

impl Watch {
    /// One look at Y and at the prompt. `bright` is None when the title does
    /// not get the press. The answer comes once for each lost press: whether
    /// the prompt has to be made again. A new one is no help to a dim prompt.
    fn look(&mut self, down: bool, bright: Option<bool>, progress: f32, now: Instant) -> Option<bool> {
        let was = std::mem::replace(&mut self.down, down);
        if progress > 0. {
            self.lost = 0;
        }
        if !down || progress > 0. {
            self.press = None;
        }
        let Some(bright) = bright else {
            self.press = None;
            return None;
        };
        if down && !was && progress <= 0. {
            self.press = Some((now, bright));
        }
        let (_, began) = self.press.take_if(|p| now - p.0 >= LOST)?;
        let renew = began && bright && (self.lost >= RENEWALS || self.renewed.is_none_or(|t| now - t >= RENEWED));
        if renew {
            self.renewed = Some(now);
            self.lost = self.lost.saturating_add(1);
        }
        Some(renew)
    }

    /// Whether the line has to show without a prompt, where larp's own hold
    /// counts.
    fn gave_up(&mut self, src: Source) -> bool {
        if self.src != Some(src) {
            (self.src, self.lost) = (Some(src), 0);
        }
        self.lost > RENEWALS
    }
}

/// Where the player could read a line while they held Y at it.
struct Read {
    /// The last line whose ring of the title went round.
    ring: Option<(Source, String, Instant)>,
    /// The line that shows without a prompt, and since when.
    line: Option<(Source, String, Instant)>,
}

static READ: Mutex<Read> = Mutex::new(Read { ring: None, line: None });

/// Whether a line gives money or goods of the player away: cash for the stash
/// and back, or the sale of what they carry. Or it changes their home, at no cost
/// (a home that costs money is bought on the phone: plotpage.rs).
fn priced(src: Source, text: &str) -> bool {
    let words: &[&str] = match src {
        Source::Plot => &["Buy ", "Change "],
        Source::Stash => &["Stash $", "Take $"],
        Source::Empire => &["Sell "],
        _ => &[],
    };
    words.iter().any(|w| text.starts_with(w))
}

/// Whether the amount in a line stays as it is while Y is down at it
/// (shopprompt.rs). For the home there is no other amount.
pub(crate) fn kept(src: Source, line: &str) -> bool {
    let (hold, text) = split(line);
    hold && src != Source::Plot && priced(src, text)
}

impl Read {
    /// The line that a hold which has just ended was at, or None when it may
    /// not act. One for a price has to be seen: the ring at that line, or the
    /// line on the screen all the time. `line` is what is offered now. Each hold
    /// counts once.
    fn counts(&mut self, src: Source, line: &str, now: Instant) -> Option<String> {
        let (_, text) = split(line);
        if !priced(src, text) {
            return Some(line.to_owned());
        }
        let ring = self.ring.take().filter(|r| r.0 == src && now - r.2 < RING_KEPT);
        let at = match ring {
            Some(ring) => ring.1,
            None => {
                let line = self.line.as_mut().filter(|l| l.0 == src && now - l.2 >= LINE_READ)?;
                line.2 = now;
                tracing::info!("hud: the hold without a prompt ended at {}", line.1);
                line.1.clone()
            }
        };
        (at == text || kept(src, line)).then(|| format!("Hold Y   {at}"))
    }

    fn show(&mut self, line: Option<(Source, &str)>, now: Instant) {
        if self.line.as_ref().map(|l| (l.0, l.1.as_str())) != line {
            self.line = line.map(|(src, t)| (src, t.to_owned(), now));
        }
    }
}

/// The hold is asked about within a few passes of its end.
const RING_KEPT: Duration = Duration::from_millis(1500);
/// A hold without a prompt takes 0.6 s. It is seen here a pass or two late.
const LINE_READ: Duration = Duration::from_millis(500);

/// The line of the hold that ended at `src` if it counts (shopprompt.rs).
pub(crate) fn counts(src: Source, line: &str) -> Option<String> {
    READ.lock().unwrap_or_else(|e| e.into_inner()).counts(src, line, Instant::now())
}

struct Hud {
    image: usize,
    /// PLAYER_PED_ID's handler as it was (the hook's trampoline).
    original: usize,
    /// The line shopprompt.rs wants shown now, and whose it is.
    want: Option<(Source, String)>,
    shown: Option<Shown>,
    /// Our text on the objective line, and since when.
    told: Option<(String, Instant)>,
    /// The title's cached objective our text replaced, put back after.
    saved: Option<String>,
    /// The player's place at the last step, and when he last jumped.
    last_pos: Option<[f32; 3]>,
    settle: Option<Instant>,
    /// The last line kept off the objective line (logged once).
    refused: Option<String>,
    /// Whether a vehicle was within reach at the last check, and when.
    vehicle: Option<(Instant, bool)>,
    watch: Watch,
    /// The last step, and the longest time between two while Y was down.
    step: Instant,
    longest: Duration,
}

static HUD: Mutex<Option<Hud>> = Mutex::new(None);

/// The action object of the prompt this layer shows now (0: none), for
/// shoprooms' check of the game's own prompts, which must not count ours.
static OWN_ACTION: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn own_action() -> usize {
    OWN_ACTION.load(Ordering::Relaxed)
}

/// When the player last jumped (a teleport, a door, a load), for shoprooms:
/// the game's prompts that come with an arrival are not ones at a fixture.
static LAST_JUMP: Mutex<Option<Instant>> = Mutex::new(None);

/// A put by the mod's tests (shoprooms' probes) counts as a jump.
pub(crate) fn note_jump() {
    *LAST_JUMP.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

pub(crate) fn since_jump() -> Option<Duration> {
    LAST_JUMP.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed())
}

/// The line of `src` (shopprompt.rs's winner) shows from now on; `None`:
/// no line. Called from shopprompt.rs whenever its winner or line changes.
pub(crate) fn want(line: Option<(Source, String)>) {
    let mut g = HUD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = g.as_mut() {
        h.want = line;
    }
}

/// Called on every call of the shop's PLAYER_PED_ID hook (a script thread,
/// inside a native call).
pub(crate) fn tick(image: usize, original: usize) {
    // The hook called again on this thread before this call ends does
    // nothing here. Runs 301 and 303 hung the title: the HUD called
    // PLAYER_PED_ID's hooked handler, so the whole hook ran again inside it,
    // and a line offered there waited for the HUD's own lock. The player's
    // ped now comes from the handler as it was (`original`), as the other
    // modules take it; this guard stays for any other way back in.
    thread_local!(static INSIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if INSIDE.with(|i| i.replace(true)) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::info!("hud: the hook was called again from inside one of its natives; that call does nothing");
        }
        return;
    }
    tick_once(image, original);
    INSIDE.with(|i| i.set(false));
}

fn tick_once(image: usize, original: usize) {
    if STATE.load(Ordering::Relaxed) == 0 {
        let off = std::env::var("LARP_SHOP_HUD").as_deref() == Ok("0");
        let verdict = if off { Err("LARP_SHOP_HUD=0".to_owned()) } else { build_check(image) };
        match verdict {
            Ok(()) => {
                tracing::info!("hud: on: the title shows the mod's prompts and notices");
                *HUD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Hud { image, original, want: None, shown: None, told: None, saved: None, last_pos: None, settle: None, refused: None, vehicle: None, watch: Watch::default(), step: Instant::now(), longest: Duration::ZERO });
                STATE.store(1, Ordering::Relaxed);
            }
            Err(e) => {
                tracing::warn!("hud: off ({e}); larp's panel shows the mod's lines");
                STATE.store(2, Ordering::Relaxed);
                menu::set_door_native(false);
            }
        }
    }
    if STATE.load(Ordering::Relaxed) != 1 {
        return;
    }
    let mut g = HUD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(h) = g.as_mut() else { return };
    // SAFETY: on the hook's script thread inside a native call; the
    // natives were checked to be where this build has them.
    unsafe { step(h) };
    drop(g);
    // SAFETY: as above.
    unsafe { crate::shophudprobe::tick(image, original) };
}

/// The prompt definition and action of the title's car-rental prompts (run
/// 300): a Y action with the title's text, a price in it ("Rent Emerus
/// ($3,000)"); the flags the title adds to them.
const DEFINITION: u64 = 0xaf7c_55a7;
const ACTION: u64 = 0x8646_6347;
const PROMPT_FLAG: u64 = 0xf98f_e819;
const ACTION_FLAGS: [u64; 7] = [0x2661_375d, 0x2eee_ad62, 0x3a2a_b99a, 0x82f8_d523, 0xc567_1ae9, 0x1e51_4b43, 0x46fe_161c];
const GET_ENTITY_HEADING: Addr = vise::ENTITY::GET_ENTITY_HEADING;
/// The HUD log object (FUN_145809fc0): the objective's text at +0x130 (512
/// bytes), whether it shows at +0x535 [D: FUN_141504870, FUN_141503450].
const HUD_LOG: Addr = internal::HUD_LOG;

/// The prompt's place on the player: right, ahead, up (metres). Just above the
/// head, so it is in view from every side: the title took a prompt there up
/// after 0.1 s and kept it for 26 s, with a camera in front of the face too
/// (run homescout-20261222-135503-884). 1.2 m ahead, where it was before, such
/// a camera had it behind itself. One 0.55 m right and 0.5 m ahead was drawn
/// dim and its hold never ran (runs 305 and 307).
const OFFSET: [f32; 3] = [0.0, 0.0, 0.9];
/// A move this far between two steps is a jump (teleport, load).
const JUMP: f32 = 15.0;
/// No prompt is made this soon after a jump, the world's start or the
/// title's last blank half second (its fade and load after a teleport,
/// `larp_gpu::frametimes::last_blank`): a prompt made in the blank is never
/// drawn (run 304), one made 4 s after a teleport, past the blank, is (run
/// 305). Run 308's frames: the blank lasted 2 s, from 1.5 s after the move.
const SETTLE: Duration = Duration::from_millis(1500);
/// A jump with no blank this long after it had none (a short move).
const NO_BLANK: Duration = Duration::from_secs(5);

// (GET_CLOSEST_VEHICLE 0x4a824c0 was used here until run 554; the vehicle
// check reads the title's vehicle pool now: shoprooms::vehicle_within.)
/// A vehicle this near the player keeps the title's prompt away (see
/// `vehicle_near`).
const VEHICLE_REACH: f32 = 8.0;
/// How often the vehicle check runs while a "Hold Y" line shows.
const VEHICLE_EVERY: Duration = Duration::from_millis(500);

/// How long the objective line shows a line that only tells.
const TOLD_MS: u64 = 5000;
/// A line that only tells is not taken off the objective line sooner.
const TOLD_LEAST: Duration = Duration::from_millis(2500);
/// How long a line that was just given to the title may not show yet.
const TOLD_COMES: Duration = Duration::from_millis(250);

/// The player's ped (2 cells), place and heading (radians).
///
/// # Safety
/// As `shop::call`.
unsafe fn player(image: usize, original: usize) -> ([u64; 2], [f32; 3], f32) {
    // SAFETY: by contract.
    unsafe {
        let me = call(original, &[]);
        let r = call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]);
        let pos = [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)];
        let heading = f32::from_bits(call(image + GET_ENTITY_HEADING, &[me[0], me[1]])[0] as u32).to_radians();
        ([me[0], me[1]], pos, heading)
    }
}

/// What the title's create of a prompt gets: a point in the world for a line
/// with a place of its own, or else the player's entity and OFFSET.
fn prompt_cells(at: Option<[f32; 3]>, me: [u64; 2]) -> [u64; 12] {
    let two = |a: f32, b: f32| u64::from(a.to_bits()) | u64::from(b.to_bits()) << 32;
    match at {
        Some(p) => [DEFINITION, two(p[0], p[1]), u64::from(p[2].to_bits()), 0, 0, 0, 0, 1, 0, 0, 0, 0],
        None => [DEFINITION, 0, 0, me[0], me[1], two(OFFSET[0], OFFSET[1]), u64::from(OFFSET[2].to_bits()), 1, 0, 0, 0, 0],
    }
}

/// Where the game's camera stands, for the log: how far from the player, how
/// many degrees from straight ahead of them, and whether the prompt of `src`
/// is in front of it. The camera is taken to look at the player.
///
/// # Safety
/// As `shop::call`.
unsafe fn camera(image: usize, src: Source, pos: [f32; 3], heading: f32) -> String {
    // SAFETY: by contract; a native with no argument.
    let r = unsafe { call(image + CAMERA_COORD, &[]) };
    let at = [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)];
    let ahead = [-heading.sin(), heading.cos()];
    let prompt = place(src, pos).unwrap_or([pos[0] + OFFSET[1] * ahead[0], pos[1] + OFFSET[1] * ahead[1], pos[2] + OFFSET[2]]);
    let (far, degrees, front) = stands(at, pos, ahead, prompt);
    format!("camera {far:.1} m away at {degrees:.0} degrees, prompt {} it", if front { "in front of" } else { "behind" })
}

fn stands(camera: [f32; 3], pos: [f32; 3], ahead: [f32; 2], prompt: [f32; 3]) -> (f32, f32, bool) {
    let to = |a: [f32; 3], b: [f32; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (out, look) = (to(pos, camera), to(camera, pos));
    let flat = (out[0] * out[0] + out[1] * out[1]).sqrt().max(0.01);
    let degrees = ((out[0] * ahead[0] + out[1] * ahead[1]) / flat).clamp(-1., 1.).acos().to_degrees();
    (dot(out, out).sqrt(), degrees, dot(to(camera, prompt), look) > 0.)
}

/// The handle pool of prompts and actions (FUN_1408bc570).
const HANDLE_POOL: Addr = internal::HANDLE_POOL;

/// The object behind a prompt or action id, as FUN_1408bc570 finds it.
pub(crate) fn object(image: usize, id: u32) -> Option<usize> {
    if id.wrapping_add(1) <= 1 {
        return None;
    }
    let pool = read(image + HANDLE_POOL, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))? as usize;
    let head = read(pool, 0x38)?;
    let u64_at = |o: usize| u64::from_le_bytes(head[o..o + 8].try_into().unwrap_or_default()) as usize;
    let u32_at = |o: usize| u32::from_le_bytes(head[o..o + 4].try_into().unwrap_or_default());
    let (base, stride, flags, mask) = (u64_at(0), u32_at(8) as usize, u64_at(0x28), u32_at(0x30));
    let slot = (id >> 8) as usize;
    let word = read(flags + slot * 4, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap_or_default()))?;
    if !word & mask != 0 || (word ^ (id << 24)) & 0x7f00_0000 != 0 || base == 0 {
        return None;
    }
    read(base + 0x18 + slot * stride, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()) as usize).filter(|&o| o != 0)
}

/// Height of a place prompt over the place's ground point (chest height).
const PLACE_UP: f32 = 1.1;
/// A table's spot farther than this from the player is not his place.
const PLACE_NEAR: f32 = 5.0;

/// The place of the line of `src` where the player stands, at chest height:
/// a garage's door point (shopentry.rs WAYS `mark`), a mod home's door spot,
/// a business's or an operation's or a buyer's spot. None for a source with
/// no table, or no spot near.
fn place(src: Source, pos: [f32; 3]) -> Option<[f32; 3]> {
    let flat = |p: [f32; 3]| ((p[0] - pos[0]).powi(2) + (p[1] - pos[1]).powi(2)).sqrt();
    let near = |list: &mut dyn Iterator<Item = [f32; 3]>| list.filter(|p| flat(*p) < PLACE_NEAR).min_by(|a, b| flat(*a).total_cmp(&flat(*b)));
    let ground = match src {
        Source::Door => near(&mut crate::shopentry::WAYS.iter().flat_map(|w| {
            let d = w.door();
            // Leaving: the way out is where the player is put inside.
            let i = w.inside();
            let door = if w.made.is_some() { [d[0], d[1], d[2] - 0.5] } else { w.mark };
            [door, [i[0], i[1], i[2] - 0.5]].into_iter()
                .chain(w.gate().map(|[x, y, z, _]| [x, y, z - 0.5]))
        })),
        Source::IslandSafe => Some(crate::shoprooms::islandcouriers::SAFE),
        Source::Business => near(&mut crate::business::BUSINESSES.iter().map(|b| [b.spot[0], b.spot[1], b.spot[2]])),
        Source::Empire => near(&mut crate::shopempire::OPS.iter().map(|o| [o.spot[0], o.spot[1], o.spot[2]]).chain(crate::shopempire::SELL_POINTS.iter().map(|p| p.spot))),
        // A source added in another branch (a room's furniture): on the player.
        #[allow(unreachable_patterns)]
        _ => None,
    }?;
    Some([ground[0], ground[1], ground[2].max(pos[2] - 1.0) + PLACE_UP])
}

/// The objective's text now, and whether it shows.
fn objective(image: usize) -> Option<(String, bool)> {
    let at = read(image + HUD_LOG, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))? as usize;
    let text = read(at + 0x130, 0x200)?;
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    let shows = read(at + 0x535, 1)?[0] == 1;
    Some((String::from_utf8_lossy(&text[..end]).into_owned(), shows))
}

/// Whether the title shows an objective of its own now (not a line of the
/// mod's): most likely a mission's (shopguards.rs keeps the bodyguards away).
pub(crate) fn title_objective_shows(image: usize) -> bool {
    let Some((text, shows)) = objective(image) else { return false };
    // (The HUD busy: not counted, as ours.)
    let Ok(h) = HUD.try_lock() else { return false };
    let ours = h.as_ref().and_then(|h| h.told.as_ref()).is_some_and(|t| t.0 == text);
    shows && !ours && !text.is_empty()
}

/// What a line asks for: the text of a prompt (a "Hold Y" line) or of a
/// notice.
fn split(line: &str) -> (bool, &str) {
    match line.strip_prefix("Hold Y") {
        Some(rest) => (true, rest.trim()),
        None => (false, line.trim()),
    }
}

/// The words of the title's prompt for an action line: the verb and at
/// most what it acts on, as the title's own prompts ("USE SNAP GUN", "BREAK
/// OPEN"). Amounts, counts, distances and names stay out of it; the whole
/// line goes on the objective line beside it. One table for every source,
/// so their lines need no change:
///   "Enter <home>", "Leave <home>"            -> "Enter", "Leave"
///   "Collect $8,336 from The Vault"           -> "Collect takings"
///   "Stash $100,000", "Take $1,000,000"       -> "Stash cash", "Take cash"
///   "Load 30 bags of weed (up to $X ...)"     -> "Load weed"
///   "Sell the 24 pills here for $X (...)"     -> "Sell pills here"
///   "Sell 40 pills for $X (6.8 km from ...)"  -> "Sell pills"
///   a line of three words or fewer with no number ("Sleep and save",
///   "Work out") stays as it is.
pub(crate) fn short(action: &str) -> String {
    let words: Vec<&str> = action.split_whitespace().collect();
    let Some(&verb) = words.first() else { return String::new() };
    let rest = &words[1..];
    let numeric = |w: &str| w.starts_with('$') || w.chars().next().is_some_and(|c| c.is_ascii_digit());
    if matches!(verb, "Enter" | "Leave") {
        return verb.to_owned();
    }
    if words.len() <= 3 && !words.iter().any(|w| numeric(w)) {
        return action.trim().to_owned();
    }
    let money_first = rest.first().is_some_and(|w| w.starts_with('$'));
    match verb {
        "Collect" if money_first => return "Collect takings".to_owned(),
        "Stash" | "Take" if money_first => return format!("{verb} cash"),
        _ => {}
    }
    let mut kept: Vec<&str> = Vec::new();
    for &w in rest {
        let lower = w.to_ascii_lowercase();
        if w.starts_with('(') || matches!(lower.as_str(), "for" | "from" | "at" | "to") {
            break;
        }
        if numeric(w) || matches!(lower.as_str(), "the" | "a" | "an") {
            continue;
        }
        kept.push(w);
    }
    let here = kept.last() == Some(&"here");
    if here {
        kept.pop();
    }
    // A product of several words keeps its noun: "bags of weed" -> weed,
    // "half bricks of cocaine" -> cocaine.
    let mut out = verb.to_owned();
    if let Some(noun) = kept.last() {
        out.push(' ');
        out.push_str(noun);
    }
    if here {
        out.push_str(" here");
    }
    out
}

/// Whether the button leaves something out of the line (a count, a place). The
/// whole line is then on the objective line beside it.
fn beside(src: Source, text: &str) -> bool {
    label(src, text) != text
}

/// The words on the button for a line of `src`. What the player gives away is
/// there and not only on the objective line, without the remark in brackets.
fn label(src: Source, text: &str) -> String {
    if priced(src, text) { text.split(" (").next().unwrap_or(text).to_owned() } else { short(text) }
}

// A point prompt cannot be moved by changing its caption. Doors on
// opposite sides of a wall can be closer than the jump threshold.
fn reanchor_door(src: Source, previous: &str, next: &str) -> bool {
    matches!(src, Source::Door) && previous != next
}

/// # Safety
/// As `shop::call`.
unsafe fn remove(h: &mut Hud) {
    if let Some(s) = h.shown.take() {
        // SAFETY: by contract.
        unsafe { call(h.image + REMOVE_PROMPT.0, &[u64::from(s.prompt)]) };
        tracing::info!("hud: prompt {:#x} removed ({})", s.prompt, s.text);
    }
}

/// # Safety
/// As `shop::call`.
unsafe fn step(h: &mut Hud) {
    let image = h.image;
    // Made, changed and removed on one long-lived script thread, the blips'
    // host (shopmap.rs): a script's things may go when its script ends.
    // SAFETY: by contract; a native with no argument.
    let thread = unsafe { call(image + THIS_THREAD, &[]) }[0] as u32;
    if crate::shopmap::host() != Some(thread) {
        return;
    }
    let want = h.want.clone();
    let mut native = false;
    let mut title_y = false;
    // Whether the line shows without a prompt.
    let mut alone = false;
    // SAFETY: by contract, throughout.
    unsafe {
        let (me, pos, heading) = player(image, h.original);
        let gap = std::mem::replace(&mut h.step, Instant::now()).elapsed();
        h.longest = if menu::y_down() { h.longest.max(gap) } else { Duration::ZERO };
        // A jump (a teleport, a load) puts the world in a load for some
        // seconds; a prompt made then is not drawn, or is taken up only at a
        // second press (runs 304, 305). Watched on every step, line or none.
        if h.last_pos.is_some_and(|p| ((p[0] - pos[0]).powi(2) + (p[1] - pos[1]).powi(2)).sqrt() > JUMP) {
            h.settle = Some(Instant::now());
            *LAST_JUMP.lock().unwrap_or_else(|e| e.into_inner()) = h.settle;
            h.watch.lost = 0;
            remove(h);
        }
        h.last_pos = Some(pos);
        let hold_line = want.as_ref().is_some_and(|(_, line)| split(line).0);
        let near = hold_line && vehicle_near(h, pos);
        match want.as_ref().map(|(src, line)| (*src, split(line))) {
            // A vehicle within reach: the title gives a tap of Y to a prompt
            // it has taken up (run 505: a 150 ms tap ran the hold ring to
            // 0.19) and not to getting in. There larp's panel shows the line,
            // larp holds Y back and gives a tap to the title (run 504: such a
            // tap put him into a car 3 m away), as before the HUD.
            // The game's generic vehicle prompt can claim Y for an unrelated
            // car in traffic. Keep the pickup hold in the shared phone input
            // handler, even when the driver is a few metres beyond that car.
            Some((Source::Ride | Source::Chauffeur | Source::ArmsDealer, (true, _))) => {
                remove(h);
                if let Some((_, line)) = &want {
                    native = tell(h, line);
                }
            }
            // A moving lift prompt can repeatedly leave the title's hold ring
            // during one press. Use the same continuous hold as ride pickups.
            Some((Source::Yacht, (true, text))) if crate::shoprooms::cruise::moving_lift(text) => {
                remove(h);
                if let Some((_, line)) = &want {
                    native = tell(h, line);
                }
            }
            Some((src, (true, text))) if near || h.watch.gave_up(src) => {
                remove(h);
                if priced(src, text) {
                    (native, alone) = tell_price(h, text);
                }
            }
            Some((src, (true, text))) => {
                // Gone with its script, a load or the title's own clean-up.
                if h.shown.as_ref().is_some_and(|s| object(image, s.action).is_none()) {
                    tracing::info!("hud: prompt {:#x} is gone; made again", h.shown.as_ref().map_or(0, |s| s.prompt));
                    h.shown = None;
                }
                if h.shown.as_ref().is_some_and(|s| reanchor_door(src, &s.text, text)) {
                    remove(h);
                }
                // After a jump the title's blank comes ~2 s later and lasts
                // ~2 s (runs 308, 310: one draw a frame w7.8-w10 after a move
                // at w6); run 310's prompt made at w8.1, inside it. So: wait
                // for a blank after the jump and SETTLE past its end, or 5 s
                // with none.
                let blank = menu::last_blank();
                let settled = menu::world_ms().is_some_and(|w| w > 5000)
                    && blank.is_none_or(|b| b.elapsed() >= SETTLE)
                    && h.settle.is_none_or(|jump| match blank {
                        Some(b) if b > jump => b.elapsed() >= SETTLE,
                        _ => jump.elapsed() >= NO_BLANK,
                    });
                // A new exit must not consume the trailing hold that opened
                // the entrance. The next press starts with a fresh action.
                let settled = settled && !(matches!(src, Source::Door | Source::Architect) && menu::y_down());
                if h.shown.is_none() && settled {
                    // At the place (the door, the counter, the buyer: the spot
                    // the source's table gives, at chest height): a point
                    // prompt is drawn where its point lands on screen (run 304),
                    // so the player standing there always has it beside him.
                    // A line from a source with no table (a room's bed or
                    // stash in the interiors branch) goes on the player's own
                    // entity, above the head (OFFSET), as the title's rental
                    // prompts sit on their cars (run 300).
                    let at = place(src, pos);
                    let prompt = call(image + CREATE_PROMPT.0, &prompt_cells(at, me))[0] as u32;
                    if prompt != 0 {
                        call(image + ADD_PROMPT_FLAG.0, &[u64::from(prompt), PROMPT_FLAG]);
                        let action = call(image + GET_ACTION.0, &[u64::from(prompt), ACTION])[0] as u32;
                        let label = label(src, text);
                        with_text(&larp_i18n::tr(&label), |v| call(image + SET_ACTION_TEXT.0, &[u64::from(action), v]));
                        for f in ACTION_FLAGS {
                            call(image + ADD_ACTION_FLAG.0, &[u64::from(action), f]);
                        }
                        match at {
                            Some(p) => tracing::info!("hud: prompt {prompt:#x} action {action:#x} at the place ({:.2} {:.2} {:.2}), the player at ({:.2} {:.2} {:.2}): {label}", p[0], p[1], p[2], pos[0], pos[1], pos[2]),
                            None => tracing::info!("hud: prompt {prompt:#x} action {action:#x} on the player at ({:.2} {:.2} {:.2}): {label}", pos[0], pos[1], pos[2]),
                        }
                        h.shown = Some(Shown { prompt, action, text: text.to_owned(), label, made: Instant::now(), held: false, seen: (0, 0), last: 0.0, y_seen: None, light: Light { bright: false, since: Instant::now() }, hidden: false });
                    } else {
                        tracing::warn!("hud: the title made no prompt for {text}");
                    }
                }
                // While the world settles no prompt is drawn and none of
                // larp's panel either (run 308 showed the panel for those
                // 10 s); a hold then is larp's own, as before.
                if h.shown.is_none() && !settled {
                    native = true;
                }
                if let Some(s) = h.shown.as_mut() {
                    if s.text != text {
                        let label = label(src, text);
                        if s.label != label {
                            with_text(&larp_i18n::tr(&label), |v| call(image + SET_ACTION_TEXT.0, &[u64::from(s.action), v]));
                            s.label = label;
                        }
                        s.text = text.to_owned();
                    }

                    // The title's hold ring: a hold that reached its end
                    // counts once, as larp's held Y did. Progress is read from
                    // the hold control of the ped the action is with (+0x1f0,
                    // set while the title shows it) [D: FUN_144516f10].
                    let progress = f32::from_bits(call(image + PROGRESS.0, &[u64::from(s.action)])[0] as u32);
                    let with = object(image, s.action).and_then(|o| read(o + 0x1f0, 8)).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap_or_default()));
                    // Taken up by the title (drawn bright, run 304): its hold
                    // counts. Not taken up (drawn dim, runs 305/307): a press
                    // that starts then is larp's own hold, as with its panel.
                    // That hold has no ring, and a house for $4,328,000 was
                    // bought with it while the prompt was behind the camera
                    // (run homescout-20261222-095116-843). So a price shows as a
                    // line before its hold counts there. The line goes when the
                    // prompt is bright again.
                    let bright = with != 0;
                    let hidden = s.light.out(bright, Instant::now()) && priced(src, text);
                    if hidden && !s.hidden {
                        tracing::info!("hud: prompt {:#x} is dim for {} s, {}; its line shows without it: {}", s.prompt, OUT_OF_VIEW.as_secs(), camera(image, src, pos, heading), s.text);
                    }
                    s.hidden = hidden;
                    let theirs = bright || priced(src, text) && !hidden;
                    title_y = theirs;
                    let seen = (u32::from(bright), (progress.max(0.0) * 10.0) as u32);
                    if seen != s.seen {
                        tracing::info!("hud: prompt {:#x}: {} the title's, progress {progress:.2}", s.prompt, if bright { "taken up as" } else { "not" });
                        s.seen = seen;
                    }
                    // The title puts the progress back to 0 the moment a hold
                    // ends, often between two of our reads (run 305: 0.95,
                    // then 0.00 with Y still down). A fall from 0.75 or more
                    // to under 0.2 while Y is still down (or was a moment ago)
                    // is the end; a let-go before the end is Y up.
                    let ended = progress >= 0.999 || (s.last >= 0.75 && progress < 0.2 && (menu::y_down() || s.y_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(60))));
                    if menu::y_down() {
                        s.y_seen = Some(Instant::now());
                    }
                    if ended && !s.held {
                        s.held = true;
                        tracing::info!("hud: the title's hold ended at {} ({} ms after the prompt came; progress {:.2} then {progress:.2}; {})", s.text, s.made.elapsed().as_millis(), s.last, camera(image, src, pos, heading));
                        READ.lock().unwrap_or_else(|e| e.into_inner()).ring = Some((src, s.text.clone(), Instant::now()));
                        menu::press_door_native();
                    } else if progress < 0.5 && !menu::y_down() {
                        s.held = false;
                    }
                    s.last = progress;
                    native = !hidden;
                    if let Some(renew) = h.watch.look(menu::y_down(), theirs.then_some(bright), progress, Instant::now()) {
                        let next = match (renew, h.watch.lost > RENEWALS) {
                            (true, true) => "its line shows without it",
                            (true, false) => "made again",
                            (false, _) => "left as it is",
                        };
                        tracing::warn!("hud: prompt {:#x} shows no progress of a hold, {} for {} ms, {} ms after it came, {}, longest step {} ms; {next}",
                            s.prompt, if bright { "taken up" } else { "dim" }, s.light.since.elapsed().as_millis(), s.made.elapsed().as_millis(),
                            camera(image, src, pos, heading), h.longest.as_millis());
                        if renew {
                            remove(h);
                        }
                    }
                }
                match h.shown.as_ref().map(|s| s.hidden) {
                    Some(true) => (native, alone) = tell_price(h, text),
                    Some(false) if beside(src, text) => _ = tell(h, text),
                    Some(false) if priced(src, text) && h.told.as_ref().is_some_and(|t| t.0 == shown(&alone_line(text))) => untell(h, true),
                    _ => (),
                }
            }
            Some((_, (false, text))) => {
                remove(h);
                native = tell(h, text);
            }
            None => {
                remove(h);
                untell(h, false);
            }
        }
    }
    if h.shown.is_none() {
        h.watch.look(menu::y_down(), None, 0., Instant::now());
    }
    let line = want.as_ref().map(|(src, line)| (*src, split(line))).filter(|(_, (hold, _))| *hold && (alone || !native)).map(|(src, (_, text))| (src, text));
    READ.lock().unwrap_or_else(|e| e.into_inner()).show(line, Instant::now());
    menu::set_door_title_y(title_y);
    menu::set_door_native(native);
    OWN_ACTION.store(h.shown.as_ref().and_then(|s| object(image, s.action)).unwrap_or(0), Ordering::Relaxed);
}

/// Whether a vehicle is within `VEHICLE_REACH` of the player (checked every
/// `VEHICLE_EVERY`; a change is logged).
///
/// # Safety
/// As `shop::call`.
unsafe fn vehicle_near(h: &mut Hud, pos: [f32; 3]) -> bool {
    if let Some((at, near)) = h.vehicle {
        if at.elapsed() < VEHICLE_EVERY {
            return near;
        }
    }
    // From the title's vehicle pool, not GET_CLOSEST_VEHICLE (run 554: the
    // title crashed inside that native beside parked motorcycles).
    let near = crate::shoprooms::vehicle_within(h.image, pos, VEHICLE_REACH).unwrap_or(false);
    if h.vehicle.is_none_or(|(_, was)| was != near) {
        if near {
            tracing::info!("hud: a vehicle within {VEHICLE_REACH} m: the line goes on larp's panel, a tap of Y goes to the title");
        } else {
            tracing::info!("hud: no vehicle within {VEHICLE_REACH} m: the title's prompt shows the line");
        }
    }
    h.vehicle = Some((Instant::now(), near));
    near
}

/// The line as the title shows it: a notice through the catalogue, a lift
/// prompt through the same table. The English line stays the key.
fn shown(text: &str) -> String {
    match text.strip_prefix("Hold Y") {
        Some(rest) => {
            let line = format!("Hold Y   {}", rest.trim());
            let tr = larp_i18n::tr(&line);
            if tr == line { text.to_owned() } else { tr }
        }
        None => larp_i18n::tr(text),
    }
}

// Keep the dealer's directions, all counter pages and the way to buy a home
// visible while the player reads them. One-off notices still fade.
fn refresh_due(src: Source, line: &str, age: Duration) -> bool {
    let stands = match src {
        Source::ArmsDealer => true,
        Source::Plot => crate::shoprooms::house::state::STAND.contains(&line),
        _ => false,
    };
    (stands || line.starts_with("Hold Y")) && age >= Duration::from_millis(TOLD_MS - 1000)
}

/// A line that only tells goes on the title's objective line, unless the
/// title shows an objective of its own now: then larp's panel shows it.
///
/// # Safety
/// As `shop::call`.
unsafe fn tell(h: &mut Hud, text: &str) -> bool {
    let image = h.image;
    let translated = shown(text);
    if h.told.as_ref().is_some_and(|(previous, since)| {
        previous == &translated
            && !h.want.as_ref().is_some_and(|(src, _)| refresh_due(*src, text, since.elapsed()))
    }) {
        return true;
    }
    let text = translated.as_str();
    let Some((now, shows)) = objective(image) else { return false };
    let ours = h.told.as_ref().is_some_and(|t| t.0 == now);
    if shows && !ours && !now.is_empty() {
        if h.refused.as_deref() != Some(text) {
            tracing::info!("hud: the title's objective shows ({now}); not replaced by {text}");
            h.refused = Some(text.to_owned());
        }
        return false;
    }
    h.refused = None;
    // SAFETY: by contract.
    unsafe {
        with_text(text, |v| call(image + SHOW_OBJECTIVE.0, &[v]));
        call(image + PRINT_OBJECTIVE.0, &[TOLD_MS]);
    }
    // The title's cached objective (a mission's) is put back when ours is done.
    let saved = if ours { h.saved.take() } else { Some(now).filter(|t| !t.is_empty()) };
    h.saved = saved;
    tracing::info!("hud: objective line: {text}");
    h.told = Some((text.to_owned(), Instant::now()));
    true
}

/// The line of a price without a prompt.
fn alone_line(text: &str) -> String {
    format!("Hold Y   {text}")
}

/// A price with no prompt that shows, on the title's objective line, where the
/// letters are as large as those of the game's own lines. Larp's panel has it
/// while a mission has that line; its letters are 18 px high on every screen.
/// The first answer is whether the title has it, and the second whether the
/// title shows it: a new line is there a frame later.
///
/// # Safety
/// As `shop::call`.
unsafe fn tell_price(h: &mut Hud, text: &str) -> (bool, bool) {
    let line = alone_line(text);
    // SAFETY: by contract.
    if !unsafe { tell(h, &line) } {
        return (false, false);
    }
    let fresh = h.told.as_ref().is_some_and(|t| t.1.elapsed() < TOLD_COMES);
    (true, objective(h.image).is_some_and(|(now, shows)| now == shown(&line) && (shows || fresh)))
}

/// The objective line's text of ours goes (once shown long enough, or
/// `now`), and the title's own cached objective comes back unseen.
///
/// # Safety
/// As `shop::call`.
unsafe fn untell(h: &mut Hud, now: bool) {
    let Some((text, since)) = h.told.as_ref() else { return };
    if !now && since.elapsed() < TOLD_LEAST {
        return;
    }
    let image = h.image;
    let Some((cached, shows)) = objective(image) else { return };
    if cached == *text {
        // SAFETY: by contract.
        unsafe {
            match h.saved.take() {
                // Put back while ours no longer shows, so it is not printed.
                Some(saved) if !shows => with_text(&saved, |v| call(image + SHOW_OBJECTIVE.0, &[v])),
                Some(saved) => {
                    h.saved = Some(saved);
                    return;
                }
                None => call(image + CLEAR_OBJECTIVE.0, &[]),
            };
        }
    }
    h.told = None;
}

/// The name of a home the mod makes (shopentry.rs WAYS with a room of its
/// own), for its map blip.
pub(crate) fn home_name(key: u32) -> Option<&'static str> {
    crate::shopentry::WAYS.iter().find(|w| w.key == key && crate::shopentry::is_home(w)).map(|w| w.name)
}

/// Native 0x44bc6e0 (id MAP::_BLIP_SET_TEXT): a blip and a text; it stores
/// the text in the blip's label holder (+0x130: +8 the string, +0x10 its
/// hash) [D: FUN_1444f85e0, FUN_140c1b770; the holder is the one
/// _SET_BLIP_LABEL_KEY fills].
const NAME_BLIP: (Addr, u64) = (vise::MAP::_BLIP_SET_TEXT, vise::MAP::_BLIP_SET_TEXT.id());

/// Gives blip `handle` the name `name` (on the script thread that made it).
///
/// # Safety
/// As `shop::call`; `handle` a blip this thread made.
pub(crate) unsafe fn name_blip(image: usize, handle: u32, name: &str) {
    static CHECKED: AtomicU8 = AtomicU8::new(0);
    if CHECKED.load(Ordering::Relaxed) == 0 {
        let ok = read(image + NAME_BLIP.0, 0x100).is_some_and(|b| b.windows(8).any(|w| w == NAME_BLIP.1.to_le_bytes()));
        CHECKED.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
        if !ok {
            tracing::warn!("hud: title+{:#x} is not the blip-name native; blips keep no name", NAME_BLIP.0);
        }
    }
    if CHECKED.load(Ordering::Relaxed) != 1 {
        return;
    }
    // SAFETY: by contract; the handler was checked.
    with_text(name, |v| unsafe { call(image + NAME_BLIP.0, &[u64::from(handle), v]) });
    tracing::info!("hud: blip {handle:#x} named {name}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRICE: &str = "Change home for $2,695,000";

    #[test]
    fn the_price_of_a_house_is_on_the_button_and_nowhere_else() {
        for line in [PRICE, "Buy home for $4,328,000", "Change home at no cost"] {
            assert_eq!(label(Source::Plot, line), line);
            assert!(!beside(Source::Plot, line));
            // Without its prompt it stays at the bottom, told anew in time.
            let alone = alone_line(line);
            assert_eq!(split(&alone), (true, line));
            assert!(refresh_due(Source::Plot, &alone, Duration::from_millis(TOLD_MS - 1000)));
        }
        assert!(beside(Source::Empire, "Sell your load for $1,808 (3 pills)") && beside(Source::Business, "Collect $8,336 from The Vault"));
        for line in ["Paying for the home.", "The home is yours.", "Preview changes"] {
            assert!(!refresh_due(Source::Plot, line, Duration::from_millis(TOLD_MS)), "{line}");
        }
        assert_eq!(label(Source::Plot, "Preview changes"), "Preview changes");
        assert_eq!(label(Source::Business, "Collect $8,336 from The Vault"), "Collect takings");
    }

    #[test]
    fn the_stash_and_a_sale_have_their_amount_on_the_button() {
        for (src, line, words) in [
            (Source::Stash, "Stash $10,000", "Stash $10,000"),
            (Source::Stash, "Take $1,000,000", "Take $1,000,000"),
            (Source::Empire, "Sell the 24 pills here for $3,600 (a buyer pays up to $8,485)", "Sell the 24 pills here for $3,600"),
            (Source::Empire, "Sell your load for $1,808 (3 pills and 1 kilo of cocaine)", "Sell your load for $1,808"),
            (Source::Empire, "Load 10 pills (up to $3,535 at a buyer)", "Load pills"),
        ] {
            assert_eq!(label(src, line), words);
        }
    }

    /// The hold that did nothing in run homescout-20261222-102133-309.
    #[test]
    fn a_prompt_that_takes_no_press_is_made_again_once() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut w = Watch::default();
        // Ten looks a second for 2 s, and Y is down for the first 1.5 s.
        let mut hold = |from: u64| (from..from + 2_000).step_by(100).filter(|&t| w.look(t < from + 1_500, Some(true), 0., at(t)) == Some(true)).collect::<Vec<_>>();
        assert_eq!(hold(0), [600]);
        assert_eq!(hold(2_000), [0; 0], "less than {RENEWED:?} after the first");
        assert_eq!(hold(4_000), [4_600]);
    }

    #[test]
    fn a_price_without_a_ring_shows_as_a_line_after_two_new_prompts() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let line = format!("Hold Y   {PRICE}");
        let mut w = Watch::default();
        // Y for 1 s, and whether it was lost.
        let hold = |w: &mut Watch, from: u64, ring: f32| (from..from + 1_100).step_by(100).filter(|&t| w.look(t < from + 1_000, Some(true), ring, at(t)) == Some(true)).count() == 1;
        for from in [0, 4_000] {
            assert!(!w.gave_up(Source::Plot));
            assert!(hold(&mut w, from, 0.));
        }
        // At the second new prompt. Now it does not wait for the 3 s.
        assert!(!w.gave_up(Source::Plot) && hold(&mut w, 5_200, 0.) && w.gave_up(Source::Plot));
        // The line takes the next hold, not the rest of the lost one.
        let mut read = Read { ring: None, line: None };
        read.show(Some((Source::Plot, PRICE)), at(5_900));
        assert_eq!(read.counts(Source::Plot, &line, at(6_200)), None);
        assert_eq!(read.counts(Source::Plot, &line, at(7_000)), Some(line));
        // Another place starts anew, and so does one after a ring.
        assert!(!w.gave_up(Source::Stash) && !w.gave_up(Source::Plot));
        for (from, ring) in [(10_000, 0.), (14_000, 0.), (18_000, 0.5), (22_000, 0.), (26_000, 0.)] {
            assert_eq!(hold(&mut w, from, ring), ring == 0.);
            assert!(!w.gave_up(Source::Plot), "{from}");
        }
    }

    /// A press at a dim prompt is lost as well. A new prompt would be dim too.
    #[test]
    fn a_lost_press_at_a_dim_prompt_is_told_and_no_more() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut w = Watch::default();
        for (from, turns) in [(0, 5_000), (4_000, 4_300), (8_000, 9_000), (12_000, 13_000)] {
            let told: Vec<_> = (from..from + 1_000).step_by(100).filter_map(|t| Some((t, w.look(t < from + 900, Some(t >= turns), 0., at(t))?))).collect();
            assert_eq!(told, [(from + 600, false)]);
        }
        assert!(!w.gave_up(Source::Plot));
    }

    /// The camera looks the player in the face, and the prompt is behind it.
    #[test]
    fn a_price_out_of_view_shows_as_a_line() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let line = format!("Hold Y   {PRICE}");
        let mut light = Light { bright: false, since: start };
        let mut read = Read { ring: None, line: None };
        let mut look = |ms, bright| {
            let hidden = light.out(bright, at(ms));
            read.show(hidden.then_some((Source::Plot, PRICE)), at(ms));
            (hidden, read.counts(Source::Plot, &line, at(ms)))
        };
        // Dim for a moment, as each new prompt is.
        for (ms, bright) in [(0, false), (900, false), (950, true), (3_000, false), (3_990, false)] {
            assert_eq!(look(ms, bright), (false, None), "{ms}");
        }
        // The line comes after a second, and a hold has to be at it.
        assert_eq!([look(4_000, false), look(4_400, false)], [const { (true, None) }; 2]);
        assert_eq!(look(4_600, false), (true, Some(line.clone())));
        // The camera turns back, and only the ring counts again.
        assert_eq!([look(5_700, true), look(6_600, false)], [const { (false, None) }; 2]);
    }

    /// One hold, one payment, whatever the camera does in the middle of it. The
    /// menu gives Y to the place that had it when it went down (phonemod-hle,
    /// a_hold_belongs_to_the_place_where_it_began).
    #[test]
    fn one_hold_pays_at_most_once() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for (src, text) in [(Source::Plot, PRICE), (Source::Stash, "Stash $10,000")] {
            let line = format!("Hold Y   {text}");
            // The ring of the title, and a second word of the same hold.
            let mut read = Read { ring: Some((src, text.into(), at(0))), line: None };
            assert_eq!(read.counts(src, &line, at(10)).as_ref(), Some(&line));
            assert_eq!(read.counts(src, &line, at(20)), None);
            // The ring ends, and the prompt goes out of view with the line up.
            read.ring = Some((src, text.into(), at(1_000)));
            read.show(Some((src, text)), at(1_000));
            assert!(read.counts(src, &line, at(1_010)).is_some() && read.counts(src, &line, at(1_400)).is_none());
            // The line, twice.
            read.show(Some((src, text)), at(5_000));
            assert!(read.counts(src, &line, at(5_000)).is_some() && read.counts(src, &line, at(5_100)).is_none());
            // The button comes back 0.3 s into a hold at the line. That hold
            // ends without a payment, and the next one is the title's.
            read.show(None, at(9_300));
            assert_eq!(read.counts(src, &line, at(9_600)), None);
            read.ring = Some((src, text.into(), at(11_000)));
            assert!(read.counts(src, &line, at(11_010)).is_some() && read.counts(src, &line, at(11_020)).is_none());
        }
    }

    #[test]
    fn the_log_says_where_the_camera_stands() {
        // The player faces north, and the prompt hangs 1.2 m ahead of them, as
        // the mod's did in the runs these numbers are from.
        let (pos, ahead, prompt) = ([10., 20., 3.], [0., 1.], [10., 21.2, 3.9]);
        for (camera, far, degrees, front) in [([10., 17., 3.], 3., 180., true), ([13., 20., 3.], 3., 90., true), ([10., 21., 3.], 1., 0., false), ([10., 23., 3.], 3., 0., true)] {
            let (f, d, s) = stands(camera, pos, ahead, prompt);
            assert!((f - far).abs() < 0.01 && (d - degrees).abs() < 0.1 && s == front, "{camera:?}: {f} {d} {s}");
        }
    }

    #[test]
    fn a_prompt_on_the_player_is_in_view_from_every_side() {
        let (pos, ahead) = ([10., 20., 3.], [0., 1.]);
        let prompt = [pos[0] + OFFSET[0], pos[1] + OFFSET[1], pos[2] + OFFSET[2]];
        // As near as the camera came in the runs (1.5 m), and up to 2 m higher.
        for i in 0..36 {
            let (s, c) = (i as f32 * 10.).to_radians().sin_cos();
            for (far, up) in [(1.5, 0.6), (1.5, 2.), (3., 0.), (3., 2.), (8., 2.)] {
                let camera = [pos[0] + far * s, pos[1] + far * c, pos[2] + up];
                assert!(stands(camera, pos, ahead, prompt).2, "{} degrees, {far} m, {up} m up", i * 10);
            }
        }
        // The place before was behind a camera 1 m from the face.
        assert!(!stands([10., 21., 3.], pos, ahead, [10., 21.2, 3.9]).2);
    }

    #[test]
    fn only_a_line_without_a_place_hangs_on_the_player() {
        let bits = |v: f32| u64::from(v.to_bits());
        let me = [0xa4fe_39ce, 0x2000];
        // Above the head, on the entity, so it goes where the player goes.
        assert_eq!(prompt_cells(None, me), [DEFINITION, 0, 0, me[0], me[1], 0, bits(0.9), 1, 0, 0, 0, 0]);
        // A door's prompt is a point in the world and has nothing of OFFSET.
        let way = &crate::shopentry::WAYS[0];
        let door = place(Source::Door, way.mark).expect("a door has a place");
        assert_eq!(prompt_cells(Some(door), me), [DEFINITION, bits(door[0]) | bits(door[1]) << 32, bits(door[2]), 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        assert!((door[2] - way.mark[2] - PLACE_UP).abs() < 0.6, "{door:?}");
        for src in [Source::Plot, Source::Stash] {
            assert_eq!(place(src, way.mark), None);
        }
    }

    #[test]
    fn a_good_prompt_is_left_alone() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        // Its ring goes round in 0.6 s and stands at 0 while Y is still down.
        let ring = |t: u64| if (100..700).contains(&t) { t as f32 / 700. } else { 0. };
        let mut w = Watch::default();
        assert!((0..3_000).step_by(20).all(|t| w.look(t < 2_500, Some(true), ring(t), at(t)).is_none()));
        // Y was down before the title took it up, or before it was made.
        let mut w = Watch::default();
        assert!((0..3_000).step_by(20).all(|t| w.look(true, (t > 200).then_some(true), 0., at(t)).is_none()));
        // A tap.
        let mut w = Watch::default();
        assert!((0..3_000).step_by(20).all(|t| w.look(t < 300, Some(true), 0., at(t)).is_none()));
    }

    #[test]
    fn a_hold_without_a_visible_price_buys_nothing() {
        let start = Instant::now();
        let line = format!("Hold Y   {PRICE}");
        let mut read = Read { ring: None, line: None };
        // Larp's own hold, with a dim prompt or none.
        assert!(read.counts(Source::Plot, &line, start).is_none());
        assert!(read.counts(Source::Plot, "Hold Y   Change home at no cost", start).is_none());
        assert!(read.counts(Source::Stash, "Hold Y   Stash $10,000", start).is_none());
        assert!(read.counts(Source::Empire, "Hold Y   Sell your load for $1,808 (3 pills)", start).is_none());
        for (src, free) in [(Source::Plot, "Hold Y   Preview changes"), (Source::Business, "Hold Y   Collect $8,336 from The Vault"), (Source::Empire, "Hold Y   Load 3 pills")] {
            assert_eq!(read.counts(src, free, start).as_deref(), Some(free));
        }
        // The ring of another price, of this one, and one from long ago.
        read.ring = Some((Source::Plot, "Change home for $2,694,000".into(), start));
        assert!(read.counts(Source::Plot, &line, start).is_none());
        let ring = Some((Source::Plot, PRICE.to_owned(), start));
        read.ring = ring.clone();
        assert_eq!(read.counts(Source::Plot, &line, start).as_ref(), Some(&line));
        read.ring = ring.clone();
        assert!(read.counts(Source::Plot, &line, start + RING_KEPT).is_none());
        read.ring = ring;
        assert!(read.counts(Source::Stash, "Hold Y   Stash $10,000", start).is_none());
        // The line, which has to show from the start of the hold.
        read.ring = None;
        read.show(Some((Source::Plot, PRICE)), start);
        assert!(read.counts(Source::Plot, &line, start + LOST / 2).is_none());
        read.show(Some((Source::Plot, PRICE)), start + LOST / 2);
        assert_eq!(read.counts(Source::Plot, &line, start + LOST).as_ref(), Some(&line));
        read.show(None, start + LOST);
        assert!(read.counts(Source::Plot, &line, start + LOST).is_none());
    }

    #[test]
    fn the_way_to_buy_a_home_stays_on_the_screen() {
        let due = Duration::from_millis(TOLD_MS - 1000);
        for line in ["Open PandaMart on your phone to buy this home.", "Open PandaMart on your phone to change your home.", "Lose the police first."] {
            assert!(refresh_due(Source::Plot, line, due) && !refresh_due(Source::Plot, line, due - Duration::from_millis(1)), "{line}");
            assert!(!refresh_due(Source::Business, line, due));
        }
    }

    /// The stash offers its next amount while the ring of the last one ends.
    #[test]
    fn a_hold_is_for_the_amount_it_was_at() {
        let start = Instant::now();
        let mut read = Read { ring: Some((Source::Stash, "Stash $10,000".into(), start)), line: None };
        assert_eq!(read.counts(Source::Stash, "Hold Y   Stash $100,000", start).as_deref(), Some("Hold Y   Stash $10,000"));
    }

    #[test]
    fn dealer_pages_refresh_before_fading_without_repeating_other_notices() {
        let due = Duration::from_millis(TOLD_MS - 1000);
        for line in ["Meet the dealer at the cab.   8 m", "A  Browse", "A  Review", "A  Buy for $450"] {
            assert!(!refresh_due(Source::ArmsDealer, line, due - Duration::from_millis(1)));
            assert!(refresh_due(Source::ArmsDealer, line, due));
        }
        assert!(refresh_due(Source::Ride, "Hold Y   Board", due));
        assert!(!refresh_due(Source::Business, "Collected $1,806", due + due));
    }

    #[test]
    fn east_grace_recreates_the_prompt_inside_even_after_a_short_move() {
        let front = [-1419.24, 2987.90, 14.88];
        let inside = [-1419.24, 2991.40, 14.89];
        let enter = "Enter East Grace House";
        let leave = "Leave East Grace House";
        assert!(reanchor_door(Source::Door, enter, leave));
        assert!(reanchor_door(Source::Door, leave, enter));
        assert!(!reanchor_door(Source::Door, leave, leave));
        assert!(!reanchor_door(Source::Business, "Collect $5", "Collect $6"));
        assert_eq!(place(Source::Door, front).unwrap()[1], front[1]);
        assert_eq!(place(Source::Door, inside).unwrap()[1], inside[1]);
    }

    /// Every action line the sources offer (phone-mod, the interiors branch's
    /// home and stash lines) and its prompt words.
    #[test]
    fn prompt_words() {
        for (line, words) in [
            ("Enter Vice Seven Condo", "Enter"),
            ("Leave Pegassi Penthouse", "Leave"),
            ("Collect $8,336 from The Vault", "Collect takings"),
            ("Stash $100,000", "Stash cash"),
            ("Take $1,000,000", "Take cash"),
            ("Load 10 pills (up to $3,535 at a buyer)", "Load pills"),
            ("Load 30 bags of weed (up to $14,000 at a buyer)", "Load weed"),
            ("Load 45 half bricks of cocaine (up to $52,014 at a buyer)", "Load cocaine"),
            ("Sell the 24 pills here for $3,600 (a buyer pays up to $8,485)", "Sell pills here"),
            ("Sell 40 pills for $10,901 (6.8 km from Sunrise RV Park Trailer)", "Sell pills"),
            ("Sell 80 bags of ecstasy for $88,585 (2.1 km from Farm Fix Lab)", "Sell ecstasy"),
            ("Sell the 1 kilo of cocaine here for $798 (a buyer pays up to $1,777)", "Sell cocaine here"),
            ("Sell your load for $1,808 (3 pills and 1 kilo of cocaine)", "Sell load"),
            ("Sell your load here for $1,248 (3 pills and 1 kilo of cocaine; a buyer pays up to $1,808)", "Sell load here"),
            ("Take a Stash Bag for the pills", "Take Bag"),
            ("Sleep", "Sleep"),
            ("Sleep and save", "Sleep and save"),
            ("Work out", "Work out"),
            ("Eat", "Eat"),
        ] {
            assert_eq!(short(line), words, "{line}");
        }
    }
}
