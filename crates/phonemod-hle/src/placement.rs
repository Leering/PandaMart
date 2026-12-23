//! Compact right-hand furniture prompts for the DLL. The host translates
//! keyboard input to the same button samples as a pad, so show both glyphs
//! without inspecting raw key state or changing input focus.
use super::*;
use crate::settings::shop::furniture::{EditorOwner, architect_overlay::Floorplan};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, DrawTextW, FillRect, GdiFlush, GetTextExtentPoint32W, HDC,
};

pub(super) fn width(game: &RECT) -> i32 {
    ((game.bottom - game.top) * 400 / 1080)
        .min((game.right - game.left) / 3)
        .clamp(220, 650)
}

const WHITE: u32 = 0xf9f9fc;
const PINK: u32 = 0xff82ad;
const GREEN: u32 = 0x6ce5a9;
const INK: u32 = 0x161620;
const MUTED: u32 = 0xd5d5df;
const PLAN_HEIGHT: i32 = 278;
#[path = "drafting.rs"]
mod drafting;

// Keep both axes at the same scale. The plan occupies the middle of the
// right-hand panel, with space for the cursor even on exterior walls.
struct Projection {
    bounds: [f32; 4],
    scale: f32,
}

impl Projection {
    fn new([left, front, right, rear]: [f32; 4]) -> Option<Self> {
        let (w, d) = (right - left, rear - front);
        if !w.is_finite() || !d.is_finite() || w <= 0. || d <= 0. {
            return None;
        }
        let scale = (334. / w).min(198. / d);
        scale.is_finite().then_some(Self {
            bounds: [left, front, right, rear],
            scale,
        })
    }

    fn point(&self, [x, y]: [f32; 2]) -> [i32; 2] {
        let [left, front, right, rear] = self.bounds;
        let px = x.clamp(left, right) - left - (right - left) * 0.5;
        let py = y.clamp(front, rear) - front - (rear - front) * 0.5;
        [
            200 + (px * self.scale).round() as i32,
            234 - (py * self.scale).round() as i32,
        ]
    }

    fn rect(&self, [x, y, u, v]: [f32; 4]) -> [i32; 4] {
        let [a, b] = self.point([x, y]);
        let [c, d] = self.point([u, v]);
        [a.min(c), b.min(d), a.max(c), b.max(d)]
    }
}

fn bgr(rgb: u32) -> u32 {
    (rgb & 0xff00) | ((rgb & 255) << 16) | (rgb >> 16)
}

struct Canvas {
    dc: HDC,
    width: i32,
}

impl Canvas {
    fn scale(&self, n: i32) -> i32 {
        (n * self.width + 200) / 400
    }
    fn area(&self, a: [i32; 4]) -> RECT {
        let [left, top, right, bottom] = a.map(|n| self.scale(n));
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }
    fn fill(&self, a: [i32; 4], rgb: u32) {
        self.plate(self.area(a), rgb);
    }
    /// `area` in the pixels of the bitmap.
    fn plate(&self, area: RECT, rgb: u32) {
        unsafe {
            let brush = CreateSolidBrush(bgr(rgb));
            if !brush.is_null() {
                FillRect(self.dc, &area, brush);
                DeleteObject(brush);
            }
        }
    }
    fn with_font(&self, size: i32, rgb: u32, draw: impl FnOnce()) {
        let face = wide(if size >= 20 {
            "Bahnschrift Condensed"
        } else {
            "Segoe UI"
        });
        unsafe {
            let font = CreateFontW(
                -self.scale(size),
                0,
                0,
                0,
                if size >= 20 { 700 } else { 600 },
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                face.as_ptr(),
            );
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, bgr(rgb));
            draw();
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
    fn text(&self, a: [i32; 4], text: &str, size: i32, rgb: u32, align: u32) {
        let mut area = self.area(a);
        let flags = if align == DT_WORDBREAK {
            DT_WORDBREAK
        } else {
            align | DT_VCENTER | DT_SINGLELINE
        };
        let letters = wide(text);
        self.with_font(size, rgb, || unsafe {
            DrawTextW(
                self.dc,
                letters.as_ptr(),
                -1,
                &mut area,
                flags | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        });
    }
    fn draw(&self, hud: &EditorHud, height: i32) {
        let valid = hud.valid;
        let accent = if valid { GREEN } else { PINK };
        self.fill([0, 0, 400, height], INK);
        self.fill([0, 0, 400, 68], 0x232331);
        self.fill([0, 0, 5, 68], PINK);
        let (name, right) = hud
            .title
            .split_once("  |  ")
            .or_else(|| {
                hud.title
                    .split_once("  $")
                    .map(|(left, _)| (left, hud.title[left.len()..].trim()))
            })
            .unwrap_or((&hud.title, ""));
        self.text([20, 5, 213, 30], "PANDAKEA", 20, PINK, 0);
        self.text([216, 4, 382, 32], right, 18, WHITE, DT_RIGHT);
        self.text([19, 28, 383, 65], &name.to_uppercase(), 28, WHITE, 0);
        let detail = hud
            .detail
            .replace(" deg", "°")
            .replace("   |   ", "    ·    ")
            .replace("  |  ", "   ·   ");
        let (info, status) = detail
            .strip_suffix("   ·   Ready")
            .map_or((detail.as_str(), ""), |info| (info, "READY"));
        if status.is_empty() {
            self.text(
                [19, 76, 381, 124],
                info,
                17,
                if valid { MUTED } else { PINK },
                DT_WORDBREAK,
            );
        } else {
            self.text([19, 69, 295, 117], info, 17, MUTED, 0);
            self.text([295, 69, 381, 117], status, 20, accent, DT_RIGHT);
        }
        self.fill([19, 123, 381, 125], 0x555563);
        for (i, &(pad, key, action)) in hud.prompts.iter().enumerate() {
            let y = 131 + i as i32 * 35;
            let confirm = pad == "A";
            let pad_color = match pad {
                "A" => accent,
                "B" => PINK,
                "Y" => 0xffd776,
                "X" => 0x87cbff,
                _ => WHITE,
            };
            self.text(
                [19, y, 169, y + 34],
                &action.to_uppercase(),
                21,
                if confirm { accent } else { WHITE },
                0,
            );
            // Controller on the left, keyboard on the right.
            self.fill([173, y + 3, 272, y + 31], 0x373742);
            self.text([173, y + 2, 272, y + 31], pad, 16, pad_color, DT_CENTER);
            self.fill([281, y + 3, 381, y + 31], WHITE);
            self.text([281, y + 2, 381, y + 31], key, 16, INK, DT_CENTER);
        }
    }
}

pub(super) fn render(hud: &EditorHud, width: i32) -> (i32, i32, Vec<u32>) {
    // The window can be a frame behind the script thread. Its queued HUD
    // already owns the matching drawing, including a planless desk view.
    let (architect, plan) = match &hud.owner {
        EditorOwner::Furniture => (false, None),
        EditorOwner::Architect(plan) => (true, plan.as_deref()),
    };
    let map = plan.and_then(|p| Projection::new(p.bounds));
    let drawing = plan.zip(map.as_ref());
    let height =
        141 + 35 * hud.prompts.len() as i32 + if drawing.is_some() { PLAN_HEIGHT } else { 0 };
    let h = (height * width + 200) / 400;
    let mut pixels = vec![0u32; (width * h) as usize];
    // Draw the sheet at double resolution so diagonal drafting lines and
    // small text remain smooth even when the game client is only 720p.
    let samples = if architect { 2 } else { 1 };
    // No screen DC or per-frame hooks. Called on the existing overlay
    // thread only when the displayed state or client dimensions change.
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return (width, h, pixels);
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width * samples,
            biHeight: -h * samples,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if !dib.is_null() && !bits.is_null() {
            let old = SelectObject(dc, dib);
            SetBkMode(dc, TRANSPARENT as i32);
            let canvas = Canvas {
                dc,
                width: width * samples,
            };
            if architect {
                canvas.sheet(hud, height, drawing);
            } else {
                canvas.draw(hud, height);
            }
            GdiFlush();
            if architect {
                // The selected top-down DIB has exactly four source pixels
                // per destination pixel and remains live for the reduction.
                let source = std::slice::from_raw_parts(bits.cast::<u32>(), 4 * pixels.len());
                drafting::reduce(source, &mut pixels, width as usize);
            } else {
                std::ptr::copy_nonoverlapping(
                    bits.cast::<u32>(),
                    pixels.as_mut_ptr(),
                    pixels.len(),
                );
            }
            SelectObject(dc, old);
        }
        if !dib.is_null() {
            DeleteObject(dib);
        }
        DeleteDC(dc);
    }
    if architect {
        return (width, h, pixels);
    }
    for pixel in &mut pixels {
        let b = *pixel & 255;
        let g = (*pixel >> 8) & 255;
        let r = (*pixel >> 16) & 255;
        let a = if r.max(g).max(b) > 105 { 255 } else { 218 };
        *pixel = (a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255);
    }
    (width, h, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_with_plan(
        hud: &EditorHud,
        width: i32,
        plan: Option<&Floorplan>,
    ) -> (i32, i32, Vec<u32>) {
        let mut snapshot = hud.clone();
        snapshot.owner = EditorOwner::Architect(plan.cloned().map(std::sync::Arc::new));
        render(&snapshot, width)
    }

    #[test]
    fn delayed_desk_redraw_keeps_its_owner_even_with_identical_prompts() {
        let desk = EditorHud {
            owner: EditorOwner::Architect(None),
            title: "Living".into(),
            detail: "Oak".into(),
            valid: true,
            prompts: &[("A", "Enter", "Select")],
        };
        let furniture = EditorHud {
            owner: EditorOwner::Furniture,
            ..desk.clone()
        };
        assert_ne!(desk, furniture);
        for width in [266, 400] {
            let (_, _, other) = render(&furniture, width);
            let (_, _, sheet) = render(&desk, width);
            assert!(other.iter().any(|p| p & 0xffffff == PINK));
            assert!(sheet.iter().any(|p| p & 0xffffff == drafting::FOREST));
            assert!(!sheet.iter().any(|p| p & 0xffffff == PINK));
        }
    }

    #[test]
    fn plan_faces_the_front_and_keeps_the_same_scale_on_both_axes() {
        let map = Projection::new([-12., 2., 12., 20.]).unwrap();
        assert_eq!(map.point([0., 11.]), [200, 234]);
        assert_eq!(map.point([-1., 10.]), [189, 245]);
        assert_eq!(map.point([-12., 2.]), [68, 333]);
        assert_eq!(map.point([20., -5.]), [332, 333]);
        assert_eq!(map.rect([2., 9., -1., 8.]), [189, 256, 222, 267]);
        assert!(Projection::new([0., 0., 0., 3.]).is_none());
        assert!(Projection::new([0., f32::NAN, 2., 3.]).is_none());
    }

    #[test]
    fn drawing_fits_the_side_panel_and_distinguishes_blocked_previews() {
        let hud = EditorHud {
            owner: EditorOwner::Architect(None),
            title: "Draw room  |  Bedroom".into(),
            detail: "Set the opposite corner".into(),
            valid: true,
            prompts: &[("A", "Enter", "Set corner"); 9],
        };
        let mut plan = Floorplan {
            level: 0,
            count: 2,
            landing: Some([-1.25, 4., 1.25, 6.]),
            stair_up: None,
            stair_down: None,
            bounds: [-12., 2., 12., 20.],
            rooms: vec![[-12., 2., -4., 10.]],
            labels: vec![("Bedroom", "Oak")],
            cursor: [9., 16.],
            active: Some([2., 9., 9., 16.]),
            doors: vec![[0., 2.], [-4., 6.]],
            door_widths: vec![1.5, 1.5],
            invalid: false,
            ..Default::default()
        };
        for y in [720, 1080, 1440] {
            let game = RECT {
                left: 0,
                top: 0,
                right: y * 16 / 9,
                bottom: y,
            };
            for invalid in [false, true] {
                plan.invalid = invalid;
                let (w, h, pixels) = render_with_plan(&hud, width(&game), Some(&plan));
                assert!(w <= game.right / 3 && h + w / 10 < y);
                let pixel = |x: i32, y: i32| {
                    pixels[(((y * w + 200) / 400) * w + (x * w + 200) / 400) as usize] & 0xffffff
                };
                // A gap at the door, ink either side, an unbroken active edge.
                assert!(pixel(200, 333) & 255 > 185);
                assert!(pixel(170, 333) & 255 < 140);
                let active = if invalid {
                    drafting::ERROR
                } else {
                    drafting::SELECT
                };
                assert!((177..182).any(|y| pixel(250, y) == active));
                assert_eq!(pixel(6, 120), drafting::PAPER);
                assert_eq!(pixel(6, 420), drafting::FOREST);
                assert!(pixels.iter().all(|p| p >> 24 == 255));
                if let Ok(dir) = std::env::var("PANDAMART_HUD_PREVIEW") {
                    dump_bmp(&dir, y as u64 + 2 + u64::from(invalid), w, h, &pixels);
                }
            }
        }
    }

    #[test]
    fn compact_aquarium_stays_identifiable_beside_its_door() {
        let hud = EditorHud {
            owner: EditorOwner::Architect(None),
            title: "Floor plan".into(),
            detail: "Mark the first corner.".into(),
            valid: true,
            prompts: &[("A", "Enter", "Mark corner")],
        };
        let plan = Floorplan {
            level: 1,
            count: 2,
            bounds: [-14., 0., 14., 18.],
            rooms: vec![[-8., 4., -2., 8.]],
            doors: vec![[-2., 6.]],
            door_widths: vec![1.5],
            labels: vec![("Aquarium", "Limestone")],
            cursor: [2., 13.],
            landing: None,
            stair_up: None,
            stair_down: None,
            active: None,
            invalid: false,
            ..Default::default()
        };
        for width in [267, 400, 533] {
            let render_name = |name| {
                let mut sample = plan.clone();
                sample.labels[0].0 = name;
                render_with_plan(&hud, width, Some(&sample)).2
            };
            let rendered = render_name("Aquarium");
            assert!(
                rendered != render_name("1"),
                "room reduced to number at width {width}"
            );
            // The compact drawing uses a fish under a waterline. Compare
            // against an unlettered room so the door swing must stay intact.
            let empty = render_name(" ");
            let map = Projection::new(plan.bounds).unwrap();
            let [l, t, r, b] = map.rect(plan.rooms[0]);
            let px = |n: i32| (n * width + 200) / 400;
            let swing = (map.scale * plan.door_widths[0]).round() as i32;
            let (mut left, mut right, mut top, mut bottom) = (width, 0, i32::MAX, 0);
            for (i, (a, blank)) in rendered.iter().zip(&empty).enumerate() {
                if a == blank {
                    continue;
                }
                let (x, y) = (i as i32 % width, i as i32 / width);
                assert!((px(l + 2)..px(r - swing)).contains(&x));
                assert!((px(t + 2)..px(b - 2)).contains(&y));
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
            assert!((px(18)..=px(24)).contains(&(right - left)));
            assert!((px(12)..=px(18)).contains(&(bottom - top)));
            assert!(rendered != render_name("Tank"));
            assert!(rendered != render_name("Library"));
        }
    }

    #[test]
    fn crowded_floor_keeps_the_selection_and_material_key_clear_of_the_controls() {
        let hud = EditorHud {
            owner: EditorOwner::Architect(None),
            title: "Resize room".into(),
            detail: "Room 16 · Bedroom · 5 × 3 m · Tool 2 / 8".into(),
            valid: true,
            prompts: &[("A", "Enter", "Select"), ("B", "Backspace", "Cancel")],
        };
        let rooms: Vec<_> = (0..16)
            .map(|i| {
                let x = 1. + (i % 4) as f32 * 6.;
                let y = 1. + (i / 4) as f32 * 4.;
                [x, y, x + if i % 4 == 0 { 3. } else { 5. }, y + 3.]
            })
            .collect();
        let labels = [
            ("Bathroom", "Oak"),
            ("Gym", "Limestone"),
            ("Living", "Terrazzo"),
            ("Bedroom", "Walnut"),
        ];
        let plan = Floorplan {
            level: 0,
            count: 1,
            landing: None,
            stair_up: None,
            stair_down: None,
            bounds: [0., 0., 28., 18.],
            active: Some(rooms[15]),
            rooms,
            labels: labels.repeat(4),
            cursor: [21.5, 14.5],
            doors: vec![[24., 14.5]],
            door_widths: vec![1.5],
            invalid: false,
            ..Default::default()
        };
        let map = Projection::new(plan.bounds).unwrap();
        for y in [720, 1080] {
            let width = 400 * y / 1080;
            let (w, h, px) = render_with_plan(&hud, width, Some(&plan));
            let scale = |n: i32| (n * w + 200) / 400;
            let row = |n| (scale(n) * w) as usize;
            let color = |[x, y]: [i32; 2]| px[row(y) + scale(x) as usize] & 0xffffff;
            assert_eq!(h, scale(141 + PLAN_HEIGHT + 70));
            let [x, y] = map.point([20., 16.]);
            assert!((y - 2..=y + 2).any(|v| color([x, v]) == drafting::SELECT));
            assert!(color(map.point(plan.doors[0])) & 255 > 180);
            assert!((192..206).any(|x| color([x, 388]) == drafting::floor_color("Walnut")));
            for (i, &(_, finish)) in labels.iter().enumerate() {
                let [l, t, _, _] = map.rect(plan.rooms[i]);
                assert_eq!(color([l + 5, t + 5]), drafting::floor_color(finish));
            }
            // The 3 m bathroom has space for its number but not its name.
            let [l, t, r, b] = map.rect(plan.rooms[0]);
            assert!((t + 4..b - 4).any(|y| (l + 4..r - 4).any(|x| color([x, y]) & 255 < 140)));
            let mut changed = plan.clone();
            changed.labels[15] = ("Kitchen", "Limestone");
            let (_, _, next) = render_with_plan(&hud, width, Some(&changed));
            assert!(px[..row(125)] == next[..row(125)]);
            assert!(px[row(373)..row(400)] != next[row(373)..row(400)]);
            assert!(px[row(405)..] == next[row(405)..]);
            if let Ok(dir) = std::env::var("PANDAMART_HUD_PREVIEW") {
                dump_bmp(&dir, y as u64 + 4, w, h, &px);
            }
        }
    }

    #[test]
    fn copy_preview_keeps_the_controls_still_when_changing_floor_and_door_width() {
        let hud = EditorHud {
            owner: EditorOwner::Architect(None),
            title: "Copy Living  ·  4 × 4 m".into(),
            detail: "Front door  ·  X -2  Y 6 m".into(),
            valid: true,
            prompts: &[
                ("D-Pad", "Arrows", "1 m"),
                ("L Stick", "WASD", "4 m"),
                ("X", "X", "Rotate"),
                ("RS Click", "C", "Door wall"),
                ("A", "Enter", "Apply"),
                ("B", "Backspace", "Cancel"),
            ],
        };
        let mut plan = Floorplan {
            bounds: [-14., 0., 14., 18.],
            level: 0,
            count: 1,
            landing: None,
            stair_up: None,
            stair_down: None,
            active: Some([-4., 4., 0., 8.]),
            cursor: [-2., 6.],
            rooms: vec![[-8., 4., -4., 8.], [-4., 4., 0., 8.]],
            labels: vec![("Living", "Oak"); 2],
            doors: vec![[0., 0.], [0., 18.], [14., 9.], [-4., 6.], [-2., 4.]],
            door_widths: vec![2.5, 3., 2., 1.5, 1.5],
            invalid: false,
            ..Default::default()
        };
        for w in [266, 400, 426, 533] {
            plan.level = 0;
            plan.count = 1;
            plan.landing = None;
            plan.door_widths[4] = 1.5;
            let (_, h, first) = render_with_plan(&hud, w, Some(&plan));
            let row = |y: i32| (((y * w + 200) / 400) * w) as usize;
            plan.door_widths[4] = 2.5;
            let (_, _, wide) = render_with_plan(&hud, w, Some(&plan));
            assert_ne!(first[row(270)..row(296)], wide[row(270)..row(296)]);
            plan.count = 3;
            plan.level = 1;
            plan.landing = Some([-1.25, 1., 1.25, 3.]);
            let (_, _, upper) = render_with_plan(&hud, w, Some(&plan));
            assert_ne!(upper[..row(30)], wide[..row(30)]);
            assert_ne!(upper[row(300)..row(323)], wide[row(300)..row(323)]);
            assert_eq!(upper[row(405)..], first[row(405)..]);
            if let Ok(dir) = std::env::var("PANDAMART_HUD_PREVIEW") {
                dump_bmp(&dir, 2000 + w as u64, w, h, &first);
                dump_bmp(&dir, 3000 + w as u64, w, h, &upper);
            }
        }
    }

    #[test]
    fn editor_fits_inside_the_right_third_and_has_legible_prompts() {
        let hud = EditorHud {
            owner: EditorOwner::Furniture,
            title: "Walnut console  $1,250".into(),
            detail: "Grid 25 cm / 15 deg  |  90 deg  |  Ready".into(),
            valid: true,
            prompts: &[
                ("LS", "WASD", "Move"),
                ("RS", "Mouse", "Look"),
                ("LB / RB", "Tab / Q", "Rotate"),
                ("D-Pad L/R", "← →", "Turn 15°"),
                ("D-Pad U/D", "↑ ↓", "Height"),
                ("X", "X", "On floor"),
                ("LS Click", "Ctrl", "Snap grid"),
                ("A", "Enter", "Buy & place"),
                ("B", "Backspace", "Cancel"),
            ],
        };
        for y in [720, 1080, 1440] {
            let game = RECT {
                left: 0,
                top: 0,
                right: y * 16 / 9,
                bottom: y,
            };
            let (w, h, px) = render(&hud, width(&game));
            assert!(w <= game.right / 3 && h < y / 2);
            assert!(px.iter().any(|p| p & 0xffffff == PINK));
            assert!(px.iter().any(|p| p & 0xffffff == GREEN));
            assert!(px.iter().any(|p| p & 0xffffff == WHITE));
            if let Ok(dir) = std::env::var("PANDAMART_HUD_PREVIEW") {
                dump_bmp(&dir, y as u64, w, h, &px);
                let blocked = EditorHud {
                    valid: false,
                    detail: "Free  |  90 deg  |  Move away from the doorway".into(),
                    ..hud.clone()
                };
                let (w, h, px) = render(&blocked, w);
                dump_bmp(&dir, (y + 1) as u64, w, h, &px);
            }
        }
    }
}
