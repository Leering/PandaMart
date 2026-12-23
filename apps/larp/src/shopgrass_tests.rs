use super::*;

fn sphere(n: usize) -> Sphere {
    Sphere { at: [n as f32, 0., 0.], radius: 1. }
}

/// The table of the game as 0x1b8fde0 and 0x12fff20 treat it.
struct Fake {
    entries: Vec<i32>,
    room: u16,
    next: i32,
    calls: usize,
    broken: bool,
}

impl Fake {
    fn new(used: u16, room: u16) -> Self {
        Self { entries: (1..=i32::from(used)).collect(), room, next: i32::from(used), calls: 0, broken: false }
    }
}

impl Table for Fake {
    fn room(&self) -> Option<[u16; 2]> {
        Some([self.entries.len() as u16, self.room])
    }

    fn add(&mut self, _: &Sphere) -> i32 {
        self.calls += 1;
        self.next += 1;
        self.entries.push(self.next);
        self.next
    }

    fn remove(&mut self, handle: &mut i32) {
        self.calls += 1;
        if self.broken {
            return;
        }
        let i = self.entries.iter().position(|e| e == handle).expect("removes only what stands");
        self.entries.remove(i);
        *handle = -1;
    }
}

fn run(g: &mut Grass, t: &mut Fake, now: u64) {
    for _ in 0..20 {
        g.pass(now, t);
    }
}

#[test]
fn a_house_takes_away_exactly_what_it_added() {
    let (mut g, mut t) = (Grass::NEW, Fake::new(30, 350));
    run(&mut g, &mut t, 0);
    assert_eq!(t.calls, 0);
    g.wanted = (0..15).map(sphere).collect();
    g.pass(0, &mut t);
    assert_eq!(t.calls, BATCH);
    run(&mut g, &mut t, 0);
    assert_eq!((t.entries.len(), g.added), (45, 15));
    // Another house keeps the spheres they share.
    g.wanted = (10..20).map(sphere).collect();
    run(&mut g, &mut t, 0);
    assert_eq!((t.entries.len(), g.added, g.removed), (40, 20, 10));
    // The house goes, or another save was loaded. The game's own stay.
    g.wanted.clear();
    run(&mut g, &mut t, 0);
    assert_eq!(t.entries, (1..=30).collect::<Vec<_>>());
    assert_eq!((g.added, g.removed, g.refused, g.held.len()), (20, 20, 0, 0));
    let calls = t.calls;
    run(&mut g, &mut t, 0);
    assert_eq!(t.calls, calls);
}

#[test]
fn a_full_table_is_left_alone_for_half_a_minute() {
    let (mut g, mut t) = (Grass::NEW, Fake::new(70, 100));
    g.wanted = (0..15).map(sphere).collect();
    // A quarter is for the game, so five fit.
    run(&mut g, &mut t, 1000);
    assert_eq!((t.entries.len(), t.calls, g.refused), (75, 5, 1));
    run(&mut g, &mut t, 30_999);
    assert_eq!((t.calls, g.refused), (5, 1));
    t.entries.drain(..40);
    run(&mut g, &mut t, 31_000);
    assert_eq!((g.held.len(), g.refused), (15, 1));
    // The way back never waits.
    t.room = 0;
    g.wanted.clear();
    run(&mut g, &mut t, 31_000);
    assert_eq!((g.held.len(), g.removed), (0, 15));
}

#[test]
fn a_handle_is_kept_until_the_game_took_it_back() {
    let (mut g, mut t) = (Grass::NEW, Fake::new(0, 350));
    g.wanted = vec![sphere(1)];
    run(&mut g, &mut t, 0);
    t.broken = true;
    g.wanted.clear();
    run(&mut g, &mut t, 0);
    assert_eq!((g.held.len(), g.removed), (1, 0));
    t.broken = false;
    run(&mut g, &mut t, 0);
    assert_eq!((g.held.len(), g.removed, t.entries.len()), (0, 1, 0));
}

#[test]
fn few_spheres_cover_a_floor_and_little_more() {
    for (w, d, most) in [(10., 8., 4), (12.8, 8.4, 4), (2.6, 3.6, 1), (29.9, 23.9, 12), (37.9, 29.9, 20)] {
        for rise in [0.3f32, 0.92] {
            let r = Rect::between([-3., 2.], [w - 3., d + 2.]);
            let (at, radius) = cover(r, rise);
            assert!(at.len() <= most, "{w} {d}: {}", at.len());
            // At both ends of the ground's height.
            let reach = (radius * radius - rise * rise).sqrt() + 1e-3;
            for i in 0..=60 {
                for k in 0..=60 {
                    let p = [r.min[0] + w * i as f32 / 60., r.min[1] + d * k as f32 / 60.];
                    assert!(at.iter().any(|c| (c[0] - p[0]).hypot(c[1] - p[1]) <= reach), "{w} {d} {p:?}");
                }
            }
            for c in at {
                for i in 0..2 {
                    assert!(c[i] - radius >= r.min[i] - BESIDE - 1e-3 && c[i] + radius <= r.max[i] + BESIDE + 1e-3);
                }
            }
        }
    }
}

#[test]
fn a_test_can_choose_other_plants_and_trees_stay_without_it() {
    assert_eq!(choice(None), Some([1, 0xffff_ff3f]));
    assert_eq!(choice(Some("off")), None);
    assert_eq!(choice(Some("1,0xffffffff")), Some([1, u32::MAX]));
    assert_eq!(choice(Some("6, 258")), Some([6, 258]));
    // Not an explosion, not a push.
    for wrong in ["", "1", "8,1", "0,1", "16,0xffffffff", "1,grass"] {
        assert_eq!(choice(Some(wrong)), choice(None), "{wrong}");
    }
}
