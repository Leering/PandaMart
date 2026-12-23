use super::super::rays::tests as scene;
use super::super::stock::tests::{IMAGE, Parts, made_up_rug};
use super::super::{Calls, DRAWABLES, draw, mm3};
use super::*;

const HEAP: usize = 0x2_0000_0000;
const MODEL: usize = 0x3_0000_0000;
const VIEW: usize = 0x5_0000_0000;
const STORE: usize = 0x5_1000_0000;
const TABLE: usize = 0x5_2000_0000;
const SCENE: usize = 0x5_3000_0000;
const PICS: usize = 0x5_4000_0000;
/// Where the title's numbers for views begin.
const MESH_VIEWS: usize = 0x6_0000_0000;
const PICTURE_VIEWS: usize = 0x6_1000_0000;
const NAME: &str = "pm_test_b1";

fn memory(host: &Parts) -> Memory<'_, Parts> {
    Memory { host, image: IMAGE }
}

fn bytes(r: &Words) -> Vec<u8> {
    r.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// A picture as the title has it, with this number.
fn put_picture(p: &Parts, at: usize, number: usize, size: [u16; 2], levels: u8) {
    p.put(at, &[0; 0x100]);
    p.long(at + 8, at + 0x40);
    p.long(at + 0x18, PICTURE_VIEWS + 32 * number);
    let [w, h] = size.map(u16::to_le_bytes);
    p.write(at + 0x40 + 0x38, &[w[0], w[1], h[0], h[1]]);
    p.write(at + 0x40 + 0x42, &[levels]);
}

/// A loaded model of two parts, and its records as they should be.
fn stand() -> (Parts, [Words; 2]) {
    let p = Parts::default();
    p.store(DRAWABLES, HEAP);
    p.effect(HEAP + 0x30_0000, false, 0x12);
    // The first of the effect's names is the picture.
    p.write(HEAP + 0x30_0000 + 0x2060 + 8, &[1]);
    p.archetypes(HEAP + 0x40_0000);
    let model = made_up_rug(true);
    let archetype = p.archetype(mm3(NAME), 0x2A, 3 << 22 | 1, model.size());
    p.put(archetype + 0xB8, &[0; 8]);
    p.word(archetype + 0xB8, 2);
    p.word(archetype + 0xBC, 0x740);
    p.loaded(&draw::checked(&model).unwrap().0, MODEL);
    p.fill(DRAWABLES, 1, MODEL);

    p.put(IMAGE + VIEWS, &MESH_VIEWS.to_le_bytes());
    p.put(IMAGE + VIEWS + 8, &PICTURE_VIEWS.to_le_bytes());
    let mut records = [[0; WORDS]; 2];
    let parts = stock::parts(&memory(&p), MODEL).unwrap();
    for (i, (part, _)) in parts.into_iter().enumerate() {
        let buffers = [p.see(p.see(part + 0x40)), p.see(part + 8)];
        for (n, buffer) in buffers.into_iter().enumerate() {
            let number = 0x100 + 2 * i + n;
            let view = VIEW + 0x100 * number;
            p.put(view, &[0; 0x20]);
            p.long(view + 0x18, MESH_VIEWS + 32 * number);
            p.long(buffer + 0x28, view);
            records[i][LIST + n] = number as u32;
        }
        records[i][0] = 0x3F80_0200;
        records[i][1] = 11 << 28;
        records[i][PICTURE] = 0x77;
        records[i][COLOUR] = 1f32.to_bits();
    }
    // Its picture is loaded, and the title's white one is another.
    p.put(IMAGE + PICTURES, &PICS.to_le_bytes());
    p.put(PICS, &[0; 0x100]);
    p.long(PICS, PICS + 0x20);
    p.write(PICS + 12, &[1]);
    p.long(PICS + 0x20 + 0x28, PICS + 0x1000);
    put_picture(&p, PICS + 0x1000, 0x77, [1024, 512], 11);
    p.put(IMAGE + WHITE, &(PICS + 0x2000).to_le_bytes());
    p.put(PICS + 0x2000, &[0; 0x40]);
    p.long(PICS + 0x2028, PICS + 0x3000);
    put_picture(&p, PICS + 0x3000, 5, [1, 1], 1);

    p.put(IMAGE + POOL, &(STORE - 0x100).to_le_bytes());
    p.put(STORE - 0x100, &[0; 0x40]);
    p.long(STORE - 0x100 + 0x20, STORE);
    p.put(STORE, &[0; 0x1000]);
    // This frame: the first record of the model is number 0.
    p.put(IMAGE + FRAME, &TABLE.to_le_bytes());
    p.put(TABLE, &[0; 0x1000]);
    scene::table(&p, [4, 4]);
    scene::in_scene(&p, mm3(NAME));
    p.put(IMAGE + OBJECTS, &[0; 16]);
    p.word(IMAGE + OBJECTS, 8);
    p.word(IMAGE + OBJECTS + 4, 2);
    p.long(IMAGE + OBJECTS + 8, SCENE);
    p.put(SCENE, &[0; 8 * OBJECT]);
    for (i, mask) in [0x40, 0x81].into_iter().enumerate() {
        p.write(SCENE + OBJECT * i + 0x43, &[mask]);
        p.long(SCENE + OBJECT * i + 0x48, 2 << 59 | 0x15 << 24);
        p.long(SCENE + OBJECT * i + 0x50, 0x12_3456_7800 * i);
    }
    write(&p, STORE + 0x740, &records);
    write(&p, TABLE, &records);
    (p, records)
}

fn write(p: &Parts, at: usize, records: &[Words]) {
    for (i, r) in records.iter().enumerate() {
        p.write(at + RECORD * i, &bytes(r));
    }
}

fn said(p: &Parts) -> Vec<String> {
    let key = mm3(NAME);
    lines(&memory(p), &[("sheet", key)], &[("ours", key)])
}

fn has(all: &[String], wanted: &str) {
    assert!(all.iter().any(|l| l.contains(wanted)), "{wanted}: {all:#?}");
}

#[test]
fn a_good_model_has_its_own_picture_and_no_other_word() {
    let (p, _) = stand();
    let all = said(&p);
    has(
        &all,
        "ray words, ours: 2 records for 2 parts of level 0; type 50:0 54:0 80:0 84:2A 88:0 8C:0 90:10 94:0 98:0 9C:0 A0:0",
    );
    has(
        &all,
        "ours 1: part 1, effect 12345678; picture 77 with 11 levels: its own, 1024x512, the same levels; colour [1.0, 0.0, 0.0, 0.0]; 3F800200 B0000000 0 102 103",
    );
    has(&all, "ours 0 against sheet: no word");
    has(&all, "ours in this frame 1: no word");
    has(
        &all,
        "ours in this frame: in the scene with mask 81, scenes 15, marks 2, first record 0 of 0",
    );
    has(&all, "2 objects, 1 with 40 15 2, 1 with 81 15 2");
}

/// Each fault that the measurement is for has its own line.
#[test]
fn what_is_wrong_in_a_record_is_named() {
    // The title's white picture, and too few levels.
    let (p, mut r) = stand();
    r[0][PICTURE] = 5;
    r[1][1] = 9 << 28;
    write(&p, STORE + 0x740, &r);
    let all = said(&p);
    has(
        &all,
        "ours 0: part 0, effect 12345678; picture 5 with 11 levels: the title's WHITE one, its own would be Some(Picture { number: 119",
    );
    has(&all, "its own, 1024x512, NOT the same levels");
    has(
        &all,
        "ours in this frame 0: +34 picture: 00000077, not 00000005",
    );
    // The records of two parts have changed places.
    let (p, mut r) = stand();
    r.swap(0, 1);
    write(&p, STORE + 0x740, &r);
    has(&said(&p), "ours 0: part 1,");
    // The list of one part with the corners of the other.
    let (p, mut r) = stand();
    r[0][CORNERS] = r[1][CORNERS];
    write(&p, STORE + 0x740, &r);
    has(&said(&p), "ours 0: the list or the corners are of NO part");
    // Its picture is not loaded now.
    let (p, _) = stand();
    p.write(PICS + 12, &[0]);
    has(&said(&p), "ANOTHER one, its own would be None");
}

/// The records of the stock sheets are of their second level.
#[test]
fn records_of_another_level_are_compared_too() {
    let (p, mut r) = stand();
    let archetype = memory(&p).archetype(mm3(NAME)).unwrap();
    let none = HEAP + 0x50_0000;
    p.put(none, &[0; 0x10]);
    p.long(MODEL + 0x58, p.see(MODEL + 0x50));
    p.long(MODEL + 0x50, none);
    p.word(archetype + 0xB8, 1 << 14 | 2);
    let all = said(&p);
    has(&all, "ours: 2 records for 2 parts of level 1;");
    has(&all, "ours 1: part 1, effect 12345678;");
    has(&all, "ours 1 against sheet: no word");
    // Lists that nobody knows: the picture still finds the sheet's record.
    r[0][LIST] = 9;
    write(&p, STORE + 0x740, &r);
    has(&said(&p), "ours 1 against sheet: no word");
    // A level that the model does not have.
    p.word(archetype + 0xB8, 2 << 14 | 2);
    has(&said(&p), "ours: the level of its records cannot be read");
}

#[test]
fn against_a_sheet_every_word_that_differs_is_named() {
    let (_, r) = stand();
    let mut other = r[0];
    other[LIST] = 1;
    other[2] = 0x123;
    assert_eq!(differ(&r[0], &other, &OWN), "no word");
    other[2] = r[0][2];
    assert_eq!(
        differ(&r[0], &other, &[]),
        "+0C list: 00000100, not 00000001"
    );
    other[0] = 1;
    other[WORDS - 1] = 2;
    assert_eq!(
        differ(&r[0], &other, &[LIST]),
        "+00 row and marks: 3F800200, not 00000001; +70 fifth picture: 00000000, not 00000002"
    );
}

#[test]
fn what_is_not_there_is_said_and_nothing_is_guessed() {
    let gone = "ours in this frame: NOT SEEN in 60 looks";
    // The frame's table has other records there.
    let (p, _) = stand();
    p.write(TABLE + 0x0C, &[9]);
    has(&said(&p), gone);
    // No object in the list has its structure.
    let (p, _) = stand();
    p.word(IMAGE + OBJECTS + 4, 1);
    has(&said(&p), gone);
    // No records were made while loading.
    let (p, _) = stand();
    let archetype = memory(&p).archetype(mm3(NAME)).unwrap();
    p.word(archetype + 0xBC, u32::MAX);
    has(&said(&p), "ours: no records: 2 at FFFFFFFF");
    let all = lines(&memory(&p), &[], &[("other", mm3("pm_test_b2"))]);
    has(&all, "other: not known to the title");
}

struct Vars([Option<&'static str>; 2]);

impl Host for Vars {
    fn var(&self, name: &str) -> Option<String> {
        let i = ["PANDAMART_RAY_WORDS", "LARP_TEST_DND"]
            .iter()
            .position(|n| *n == name)?;
        self.0[i].map(Into::into)
    }
    fn read(&self, _: usize, _: usize) -> Option<Vec<u8>> {
        unreachable!()
    }
    fn say(&self, _: &str) {}
    fn hook(&self, _: usize, _: usize) -> Result<(), String> {
        unreachable!()
    }
    fn thread(&self) -> u32 {
        1
    }
    fn calls(&self) -> Calls {
        Calls::default()
    }
}

#[test]
fn only_a_test_run_with_the_word_measures() {
    for (vars, on) in [
        ([None, None], false),
        ([Some("1"), None], false),
        ([None, Some("1")], false),
        ([Some("0"), Some("1")], false),
        ([Some("1"), Some("0")], false),
        ([Some("1"), Some("1")], true),
    ] {
        assert_eq!(wanted(&Vars(vars)), on, "{vars:?}");
    }
}
