//! The architect's desk and drawing sheet. Coordinates are in the 400-unit
//! editor panel. The map uses plan metres, including the width of each cut.
use super::*;
use windows_sys::Win32::Graphics::Gdi::{
    CreatePen, DT_CALCRECT, Ellipse, GetStockObject, NULL_PEN, PS_SOLID, PolyPolyline, Polyline,
};

pub(super) const PAPER: u32 = 0xf9f7ef;
pub(super) const FOREST: u32 = 0x142f30;
pub(super) const WALL: u32 = 0x243c3a;
pub(super) const SELECT: u32 = 0xa16117;
pub(super) const ERROR: u32 = 0xaa3d31;
const BRASS: u32 = 0xe6c687;
const HAIRLINE: u32 = 0xbcb9a9;
const FURNITURE: u32 = 0x9c917c;
const GRAPHITE: u32 = 0x53625e;
const RULING: u32 = 0x3e5554;
const IVORY: u32 = 0xfffcf4;
const GLASS: u32 = 0x4f8fa3;
const WATER: u32 = 0xa9d6df;

pub(super) fn floor_color(finish: &str) -> u32 {
    match finish {
        "Oak" => 0xe7d3ae,
        "Limestone" => 0xd6e3df,
        "Terrazzo" => 0xe0dbe5,
        "Walnut" => 0xd9b9a0,
        _ => 0xe6e8dc,
    }
}

// This sheet is opaque, including dark engraved lines and text. Average the
// four samples without bleeding the old overlay's transparency into the ink.
pub(super) fn reduce(src: &[u32], dst: &mut [u32], width: usize) {
    for (source, row) in src.chunks_exact(4 * width).zip(dst.chunks_exact_mut(width)) {
        let (a, b) = source.split_at(width * 2);
        for (i, out) in row.iter_mut().enumerate() {
            let j = i * 2;
            let channel = |mask: u32| {
                ((a[j] & mask) + (b[j] & mask) + (a[j + 1] & mask) + (b[j + 1] & mask)) >> 2 & mask
            };
            *out = 0xff00_0000 | channel(0xff00ff) | channel(0x00ff00);
        }
    }
}

type Box2 = [i32; 4];

/// Metres of an outside wall, and how many of them are glass.
fn wall_glass(plan: &Floorplan, wall: usize) -> (f32, f32) {
    let [x0, y0, x1, y1] = plan.bounds;
    let across = usize::from(wall < 2);
    let along = 1 - across;
    let line = [y0, y1, x0, x1][wall.min(3)];
    let mut spans: Vec<_> = plan
        .glass
        .iter()
        .filter(|g| {
            let deep = g[across + 2] - g[across];
            let on = (g[across] + g[across + 2]) * 0.5;
            deep < g[along + 2] - g[along] && (on - line).abs() < 0.5
        })
        .map(|g| [g[along], g[along + 2]])
        .collect();
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (mut total, mut end) = (0., f32::NEG_INFINITY);
    for [a, b] in spans {
        total += (b - a.max(end)).max(0.);
        end = end.max(b);
    }
    ([x1 - x0, y1 - y0][along], total)
}

/// The stairs come from the house, so they can run in any of the four
/// directions of the plan.
struct Flight {
    bounds: Box2,
    up: bool,
    /// Does it run up or down the sheet? Otherwise across it.
    upright: bool,
    /// Does somebody walk to the bottom of the sheet, or to the right?
    onward: bool,
    steps: usize,
}

impl Flight {
    fn on(plan: &Floorplan, map: &Projection) -> Vec<Self> {
        [(&plan.stair_up, true), (&plan.stair_down, false)]
            .into_iter()
            .filter_map(|(stair, up)| {
                let stair = stair.as_ref()?;
                let known = stair.area.iter().chain(&stair.walk);
                if !known.clone().all(|v| v.is_finite()) {
                    return None;
                }
                let [x, y] = stair.walk;
                let upright = y.abs() >= x.abs();
                let flight = Self {
                    bounds: map.rect(stair.area),
                    up,
                    upright,
                    // The front of the plan is at the bottom of the sheet.
                    onward: if upright { y < 0. } else { x > 0. },
                    steps: stair.steps,
                };
                let [w, h] = flight.size();
                (w >= 4 && h >= 10).then_some(flight)
            })
            .collect()
    }

    /// Across the flight and along it.
    fn size(&self) -> [i32; 2] {
        let [l, t, r, b] = self.bounds;
        self.turned([r - l, b - t])
    }

    /// From across and along to right and down, or back.
    fn turned(&self, [u, v]: [i32; 2]) -> [i32; 2] {
        if self.upright { [u, v] } else { [v, u] }
    }

    fn point(&self, u: i32, v: i32) -> [i32; 2] {
        let [x, y] = self.turned([u, v]);
        [self.bounds[0] + x, self.bounds[1] + y]
    }

    fn part(&self, [a, b]: [i32; 2], [c, d]: [i32; 2]) -> Box2 {
        let ([l, t], [r, b]) = (self.point(a, b), self.point(c, d));
        [l, t, r, b]
    }

    fn ink(&self) -> u32 {
        if self.up { 0x105a50 } else { 0x854725 }
    }

    /// Between two points along the flight. The same arrow is used on the
    /// flight and beside its word in the key.
    fn arrow(&self, sheet: &Canvas, a: [i32; 2], b: [i32; 2], half: i32) {
        let (tail, tip) = if self.onward { (a, b) } else { (b, a) };
        let ahead: [i32; 2] = std::array::from_fn(|i| (tip[i] - tail[i]).signum());
        let corner = |side: i32| {
            let aside = [ahead[1].abs(), ahead[0].abs()];
            std::array::from_fn(|i| tip[i] - ahead[i] * (half + 1) + aside[i] * side)
        };
        let head = [corner(-half), tip, corner(half)];
        sheet.line(tail, tip, 2., self.ink());
        sheet.stroke(&head.map(|p| p.map(|v| v as f32)), 2.2, self.ink());
    }

    fn draw(&self, sheet: &Canvas, cursor: [i32; 2]) {
        let [w, h] = self.size();
        let (wash, rail) = if self.up {
            (0xe2efe8, 0x82a99e)
        } else {
            (0xf6eada, 0xc39e7c)
        };
        sheet.fill(self.bounds, wash);
        if w >= 9 {
            // Side rails occupy roughly 24 cm of each 1.98 m flight.
            // Leave the approach open, closing only the far end.
            let guard = (w + 4) / 8;
            sheet.fill(self.part([0, 0], [guard, h]), rail);
            sheet.fill(self.part([w - guard, 0], [w, h]), rail);
            let end = if self.onward { h - guard } else { 0 };
            sheet.fill(self.part([0, end], [w, end + guard]), rail);
            // Every tread, or as many as stay apart on a small sheet.
            let steps = (self.steps as i32).min(h / 4);
            for i in 1..steps {
                let v = i * h / steps;
                let ends = [guard, w - guard].map(|u| self.point(u, v));
                sheet.line(ends[0], ends[1], 0.9, rail);
            }
        }
        // Keep the arrow in a clear strip of the run when the crosshair
        // sits over its usual position. On a tiny plan the key stays visible.
        let middle = w / 2;
        let inset = (w / 5).clamp(2, 7);
        let (mut low, mut high) = (inset, h - inset);
        let [l, t, ..] = self.bounds;
        let [cu, cv] = self.turned([cursor[0] - l, cursor[1] - t]);
        if (cu - middle).abs() < 15 {
            if cv < (low + high) / 2 {
                low = low.max(cv + 14);
            } else {
                high = high.min(cv - 14);
            }
        }
        if high - low >= 6 {
            let half = ((w - 2) / 3).clamp(1, 5).min((high - low) / 3);
            if w >= 9 {
                let strip = self.part([middle - 2, low - 1], [middle + 2, high + 1]);
                sheet.fill(strip, wash);
            }
            let ends = [low, high].map(|v| self.point(middle, v));
            self.arrow(sheet, ends[0], ends[1], half);
        }
    }
}

/// A quarter turn into the face on this side of the wall. On a shared
/// partition favour the active room, then the adjoining room in plan order.
struct Opening {
    at: [i32; 2],
    inward: [i32; 2],
    width: i32,
    leaves: i32,
}

impl Opening {
    fn on(plan: &Floorplan, map: &Projection, i: usize) -> Option<Self> {
        let centre @ [x, y] = plan.doors[i];
        let span = plan.door_widths.get(i).copied().unwrap_or(1.5);
        if !x.is_finite() || !y.is_finite() || !span.is_finite() || span <= 0. {
            return None;
        }
        let face = |[a, b, c, d]: [f32; 4]| {
            let (l, r) = (a.min(c), a.max(c));
            let (front, rear) = (b.min(d), b.max(d));
            if x > l && x < r {
                if y == front {
                    return Some(([0, -1], r - l));
                }
                if y == rear {
                    return Some(([0, 1], r - l));
                }
            }
            if y > front && y < rear {
                if x == l {
                    return Some(([1, 0], rear - front));
                }
                if x == r {
                    return Some(([-1, 0], rear - front));
                }
            }
            None
        };
        let (inward, length) = face(plan.bounds)
            .or_else(|| plan.active.filter(|_| !plan.invalid).and_then(face))
            .or_else(|| plan.rooms.iter().copied().find_map(face))?;
        let width = (span.min(length) * map.scale).round() as i32;
        Some(Self {
            at: map.point(centre),
            inward,
            width: width.clamp(2, 334),
            leaves: if span > 2.75 {
                0
            } else if span > 2.0 {
                2
            } else {
                1
            },
        })
    }

    // Map the local coordinates along and perpendicular to the opening.
    fn point(&self, u: f32, v: f32) -> [f32; 2] {
        let [x, y] = self.at.map(|n| n as f32);
        let [nx, ny] = self.inward.map(|n| n as f32);
        [x - ny * u + nx * v, y + nx * u + ny * v]
    }

    fn area(&self, back: i32, front: i32) -> Box2 {
        let half = self.width as f32 * 0.5;
        let [a, b] = self.point(-half, -(back as f32));
        let [c, d] = self.point(half, front as f32);
        [
            a.min(c).round() as i32,
            b.min(d).round() as i32,
            a.max(c).round() as i32,
            b.max(d).round() as i32,
        ]
    }

    fn draw(&self, sheet: &Canvas) {
        sheet.fill(self.area(2, 2), IVORY);
        let half = self.width as f32 * 0.5;
        for side in [-half, half] {
            sheet.stroke(&[self.point(side, -2.5), self.point(side, 2.5)], 1.25, WALL);
        }
        for leaf in 0..self.leaves {
            let radius = self.width as f32 / self.leaves as f32;
            let side = if leaf == 0 { -1. } else { 1. };
            let hinge = side * half;
            // Keep the leaf and the swing distinct even at smaller scales.
            let arc: [[f32; 2]; 13] = std::array::from_fn(|i| {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_2 / 12.).sin_cos();
                self.point(hinge - side * c * radius, s * radius)
            });
            sheet.stroke(&arc, 1., 0xa78a54);
            sheet.stroke(
                &[self.point(hinge, 0.), self.point(hinge, radius)],
                1.6,
                WALL,
            );
        }
    }
}

impl Canvas {
    fn stroke(&self, points: &[[f32; 2]], weight: f32, color: u32) {
        let factor = self.width as f32 / 400.;
        let px = |x: f32| (x * factor).round() as i32;
        let points: Vec<_> = points
            .iter()
            .map(|&[x, y]| POINT { x: px(x), y: px(y) })
            .collect();
        // SAFETY: The destination and pen belong to the overlay thread.
        // Restore each borrowed object before releasing the one we created.
        unsafe {
            let pen = CreatePen(PS_SOLID, px(weight).max(1), bgr(color));
            if !pen.is_null() {
                let old = SelectObject(self.dc, pen);
                Polyline(self.dc, points.as_ptr(), points.len() as i32);
                SelectObject(self.dc, old);
                DeleteObject(pen);
            }
        }
    }

    fn line(&self, a: [i32; 2], b: [i32; 2], weight: f32, rgb: u32) {
        self.stroke(&[a.map(|v| v as f32), b.map(|v| v as f32)], weight, rgb);
    }

    fn dot(&self, [x, y]: [i32; 2], radius: i32, rgb: u32) {
        let r = self.area([x - radius, y - radius, x + radius, y + radius]);
        // SAFETY: The stock pen is borrowed. The new brush is owned here.
        unsafe {
            let brush = CreateSolidBrush(bgr(rgb));
            if !brush.is_null() {
                let old_brush = SelectObject(self.dc, brush);
                let old_pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
                Ellipse(self.dc, r.left, r.top, r.right, r.bottom);
                SelectObject(self.dc, old_pen);
                SelectObject(self.dc, old_brush);
                DeleteObject(brush);
            }
        }
    }

    fn frame(&self, [l, t, r, b]: Box2, weight: f32, rgb: u32) {
        self.stroke(
            &[[l, t], [r, t], [r, b], [l, b], [l, t]].map(|p| p.map(|v| v as f32)),
            weight,
            rgb,
        );
    }

    fn measured_text(&self, text: &str) -> Option<(Vec<u16>, SIZE)> {
        let letters = wide(text);
        let mut size = SIZE { cx: 0, cy: 0 };
        let count = i32::try_from(letters.len() - 1).ok()?;
        // SAFETY: Count excludes the trailing NUL in this UTF-16 buffer.
        (count > 0
            && unsafe { GetTextExtentPoint32W(self.dc, letters.as_ptr(), count, &mut size) } != 0)
            .then_some((letters, size))
    }

    fn extent(&self, text: &str) -> Option<SIZE> {
        self.measured_text(text).map(|(_, size)| size)
    }

    fn title(&self, text: &str, right: i32) {
        // The title stays in mixed case, with a smaller size for long tools.
        let face = wide("Georgia");
        let letters = wide(text);
        let mut area = self.area([18, 27, right, 69]);
        for size in [28, 24, 21] {
            // SAFETY: The font is selected only for this measured line.
            unsafe {
                let font = CreateFontW(
                    -self.scale(size),
                    0,
                    0,
                    0,
                    400,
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
                if font.is_null() {
                    continue;
                }
                let old = SelectObject(self.dc, font);
                let fits = size == 21
                    || self
                        .extent(text)
                        .is_some_and(|s| s.cx <= area.right - area.left);
                if fits {
                    SetTextColor(self.dc, bgr(IVORY));
                    DrawTextW(
                        self.dc,
                        letters.as_ptr(),
                        -1,
                        &mut area,
                        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }
                SelectObject(self.dc, old);
                DeleteObject(font);
                if fits {
                    return;
                }
            }
        }
    }

    fn heading(&self, hud: &EditorHud, plan: Option<&Floorplan>) {
        self.fill([0, 0, 400, 73], FOREST);
        // A small pair of brass dividers and a ruled title block.
        self.line([21, 24], [29, 8], 1.8, BRASS);
        self.line([29, 8], [37, 24], 1.8, BRASS);
        self.line([24, 19], [34, 19], 1.2, BRASS);
        self.dot([29, 9], 3, BRASS);
        self.dot([29, 9], 1, FOREST);
        self.text(
            [46, 3, 219, 30],
            if plan.is_some() && !hud.title.starts_with("Floor plan") {
                "FLOOR PLAN"
            } else {
                "ARCHITECT"
            },
            14,
            BRASS,
            0,
        );
        let (title, meta) = hud
            .title
            .split_once("  |  ")
            .or_else(|| hud.title.split_once('·'))
            .unwrap_or((&hud.title, ""));
        let level = match plan {
            Some(p) if p.count > 1 => format!("Floor {} / {}", p.level.saturating_add(1), p.count),
            Some(_) => "Ground floor".to_string(),
            None => "Design desk".to_string(),
        };
        self.text([220, 3, 381, 30], &level, 15, 0xd5e1d9, DT_RIGHT);
        let mut split = 381;
        if !meta.is_empty() {
            self.with_font(18, BRASS, || {
                if let Some(size) = self.extent(meta.trim()) {
                    split = 381 - ((size.cx * 400 / self.width).min(162) + 12);
                }
            });
            self.text([split + 8, 29, 381, 69], meta.trim(), 18, BRASS, DT_RIGHT);
        }
        self.title(title.trim(), split);
        self.fill([0, 71, 400, 73], BRASS);
        let valid = hud.valid && !plan.is_some_and(|p| p.invalid);
        let detail = hud.detail.replace("  |  ", "  ·  ");
        let s = wide(&detail);
        let mut area = self.area([19, 72, 381, 116]);
        let flags = DT_WORDBREAK | DT_NOPREFIX;
        self.with_font(16, if valid { WALL } else { ERROR }, || unsafe {
            let mut measured = area;
            DrawTextW(self.dc, s.as_ptr(), -1, &mut measured, flags | DT_CALCRECT);
            let height = measured.bottom - measured.top;
            area.top += ((area.bottom - area.top - height) / 2).max(0);
            DrawTextW(self.dc, s.as_ptr(), -1, &mut area, flags | DT_END_ELLIPSIS);
        });
    }

    fn dimensions(&self, map: &Projection) {
        let [x0, y0, x1, y1] = map.bounds;
        let [l, t, r, b] = map.rect(map.bounds);
        let y = t - 14;
        let x = l - 17;
        for at in [l, r] {
            self.line([at, y - 4], [at, t - 5], 0.9, HAIRLINE);
            self.line([at - 3, y + 3], [at + 3, y - 3], 1.2, GRAPHITE);
        }
        for at in [t, b] {
            self.line([x - 4, at], [l - 5, at], 0.9, HAIRLINE);
            self.line([x - 3, at + 3], [x + 3, at - 3], 1.2, GRAPHITE);
        }
        self.line([l, y], [r, y], 0.9, HAIRLINE);
        self.line([x, t], [x, b], 0.9, HAIRLINE);
        let width = format!("{} m", x1 - x0);
        self.fill([176, y - 7, 224, y + 7], PAPER);
        self.text([168, y - 10, 232, y + 10], &width, 13, GRAPHITE, DT_CENTER);
        self.fill([x - 14, 222, x + 14, 246], PAPER);
        self.text(
            [x - 16, 222, x + 16, 246],
            &format!("{} m", y1 - y0),
            12,
            GRAPHITE,
            DT_CENTER,
        );
    }

    fn grid(&self, map: &Projection, flights: &[Flight], level: usize) {
        let [x0, y0, x1, y1] = map.bounds;
        let [l, t, r, b] = map.rect(map.bounds);
        self.fill([l, t, r, b], IVORY);
        // True metre subdivisions inside the shell, with every fifth
        // line slightly darker. Coarsen when a line would be under 6 px.
        let step = if map.scale >= 8. {
            1.
        } else if map.scale >= 4. {
            2.
        } else {
            5.
        };
        for i in 1..=80 {
            let offset = i as f32 * step;
            let colour = if i % 5 == 0 { 0xd9d9cd } else { 0xecebe0 };
            if x0 + offset < x1 {
                let [x, _] = map.point([x0 + offset, y0]);
                self.line([x, t], [x, b], 0.8, colour);
            }
            if y0 + offset < y1 {
                let [_, y] = map.point([x0, y0 + offset]);
                self.line([l, y], [r, y], 0.8, colour);
            }
        }
        // A scale bar, orientation and a key using the plan's own door mark.
        let bar = if map.scale > 14. {
            2.
        } else if map.scale > 6. {
            5.
        } else {
            10.
        };
        let length = (map.scale * bar).round() as i32;
        let right = 19 + length;
        self.line([19, 353], [right, 353], 1.5, WALL);
        for x in [19, 19 + length / 2, right] {
            self.line([x, 350], [x, 356], 1.2, WALL);
        }
        self.text(
            [right + 6, 342, right + 55, 364],
            &format!("{bar} m"),
            13,
            GRAPHITE,
            0,
        );
        let front = if flights.len() == 2 { 139 } else { 170 };
        let x = front as f32;
        self.stroke(&[[x - 4., 356.], [x, 349.], [x + 4., 356.]], 1.5, SELECT);
        self.text([front + 10, 342, front + 71, 364], "FRONT", 13, GRAPHITE, 0);
        for flight in flights {
            let x = if flights.len() == 1 {
                252
            } else if flight.up {
                210
            } else {
                259
            };
            // The arrow shows which way to walk on the plan, not vertical direction.
            let destination = if flight.up {
                level.saturating_add(2)
            } else {
                level
            };
            let label = format!("To {destination}");
            let ends = if flight.upright {
                [[x, 347], [x, 359]]
            } else {
                [[x - 6, 353], [x + 6, 353]]
            };
            flight.arrow(self, ends[0], ends[1], 4);
            self.text([x + 10, 342, x + 58, 364], &label, 14, flight.ink(), 0);
        }
        Opening {
            at: [334, 359],
            inward: [0, -1],
            width: 13,
            leaves: 1,
        }
        .draw(self);
        self.text([345, 342, 381, 364], "Door", 14, GRAPHITE, DT_RIGHT);
    }

    // A blocked footprint and a verified correction use the same dashed
    // ink. Leave the centre and stair key clear until there is a house.
    fn landing_outline(&self, [l, t, r, b]: Box2) {
        if r - l < 4 || b - t < 4 {
            return;
        }
        const GUIDE: u32 = RULING;
        for x in (l..r).step_by(8) {
            for y in [t, b] {
                self.line([x, y], [(x + 4).min(r), y], 1.6, GUIDE);
            }
        }
        for y in (t..b).step_by(8) {
            for x in [l, r] {
                self.line([x, y], [x, (y + 4).min(b)], 1.6, GUIDE);
            }
        }
    }

    // All label bounds and keep-outs are measured in the supersampled DIB.
    // Prefer the centre, then the top, bottom, left and right edges.
    fn label_origin(
        size: SIZE,
        area: &RECT,
        avoid: &[RECT],
        active: Option<&RECT>,
    ) -> Option<[i32; 2]> {
        let dx = area.right - area.left - size.cx;
        let dy = area.bottom - area.top - size.cy;
        if dx < 0 || dy < 0 {
            return None;
        }
        for (x, y) in [
            (dx / 2, dy / 2),
            (dx / 2, 0),
            (dx / 2, dy),
            (0, dy / 2),
            (dx, dy / 2),
        ] {
            let x = x + area.left;
            let y = y + area.top;
            if avoid
                .iter()
                .chain(active)
                .any(|p| x < p.right && x + size.cx > p.left && y < p.bottom && y + size.cy > p.top)
            {
                continue;
            }
            return Some([x, y]);
        }
        None
    }

    /// `plate` is the furniture of the plan and the colour of the floor. A
    /// name goes beside the furniture, or on a plate where there is no space.
    fn room_label(
        &self,
        text: &str,
        area: &RECT,
        avoid: &[RECT],
        active: Option<&RECT>,
        (furniture, floor): (&[RECT], u32),
    ) -> bool {
        let Some((letters, size)) = self.measured_text(text) else {
            return false;
        };
        let near = || {
            let of = furniture.iter().filter(|f| {
                f.left < area.right
                    && f.right > area.left
                    && f.top < area.bottom
                    && f.bottom > area.top
            });
            of.chain(avoid).copied().collect::<Vec<_>>()
        };
        let beside = if furniture.is_empty() {
            None
        } else {
            Self::label_origin(size, area, &near(), active)
        };
        let Some([x, y]) = beside.or_else(|| Self::label_origin(size, area, avoid, active)) else {
            return false;
        };
        if beside.is_none() && !furniture.is_empty() {
            // Without the empty line above and below the letters.
            let lead = size.cy / 6;
            let area = RECT {
                left: x - lead,
                top: y + lead,
                right: x + size.cx + lead,
                bottom: y + size.cy - lead / 2,
            };
            self.plate(area, floor);
        }
        // SAFETY: This is the measured UTF-16 buffer, live for the entire
        // call. The selected font belongs to the enclosing pass.
        unsafe { TextOutW(self.dc, x, y, letters.as_ptr(), (letters.len() - 1) as i32) != 0 }
    }

    // A single pen and one GDI call per symbol. Each line starts a fresh
    // contour, so there is no stroke joining the furniture to the walls.
    fn plot_symbol<const N: usize>(
        &self,
        [left, top]: [i32; 2],
        vertices: [[i32; 2]; N],
        lengths: &[u32],
    ) -> bool {
        if lengths.iter().sum::<u32>() != N as u32 {
            return false;
        }
        let points = vertices.map(|[x, y]| POINT {
            x: left + self.scale(x),
            y: top + self.scale(y),
        });
        // SAFETY: The lengths partition the live stack array. Restore the
        // thread's borrowed pen before deleting this symbol's pen.
        unsafe {
            let pen = CreatePen(PS_SOLID, self.scale(2).max(1), bgr(WALL));
            if pen.is_null() {
                return false;
            }
            let old = SelectObject(self.dc, pen);
            if old.is_null() {
                DeleteObject(pen);
                return false;
            }
            let drawn = PolyPolyline(
                self.dc,
                points.as_ptr(),
                lengths.as_ptr(),
                lengths.len() as u32,
            );
            SelectObject(self.dc, old);
            DeleteObject(pen);
            drawn != 0
        }
    }

    // In position mode a centred crosshair leaves 16 units beside it
    // in a six-metre room. Keep a full stroke clear of the swing and pin.
    #[rustfmt::skip]
    fn side_symbol(&self, kind: &str, area: &RECT, avoid: &[RECT], active: Option<&RECT>) -> bool {
        if area.right - area.left < self.scale(54) || area.bottom - area.top < self.scale(32) {
            return false;
        }
        let size = SIZE { cx: self.scale(15), cy: self.scale(14) };
        let Some(at) = Self::label_origin(size, area, avoid, active) else {
            return false;
        };
        match kind {
            "Theater" => self.plot_symbol(at, [
                [2, 3], [13, 3], [3, 7], [3, 11], [6, 11], [6, 7],
                [9, 7], [9, 11], [12, 11], [12, 7],
            ], &[2, 4, 4]),
            "Library" => self.plot_symbol(at, [
                [2, 3], [7, 5], [13, 3], [13, 10], [7, 12], [2, 10], [2, 3],
                [7, 5], [7, 12],
            ], &[7, 2]),
            "Aquarium" => self.plot_symbol(at, [
                [5, 7], [9, 3], [13, 7], [9, 11], [5, 7], [2, 4], [2, 10], [5, 7],
            ], &[8]),
            "Dining" => self.plot_symbol(at, [
                [3, 5], [12, 5], [12, 9], [3, 9], [3, 5],
                [3, 2], [6, 2], [9, 2], [12, 2],
                [3, 12], [6, 12], [9, 12], [12, 12],
            ], &[5, 2, 2, 2, 2]),
            _ => false,
        }
    }

    // Keep two units clear inside the 24 x 20 mark for the pen and rounding.
    // The contour lengths follow the coordinates in drawing order.
    #[rustfmt::skip]
    fn room_symbol(&self, kind: &str, area: &RECT, avoid: &[RECT], active: Option<&RECT>) -> bool {
        let size = SIZE { cx: self.scale(24), cy: self.scale(20) };
        let Some(at) = Self::label_origin(size, area, avoid, active) else {
            return self.side_symbol(kind, area, avoid, active);
        };
        match kind {
            // Screen and two seats, viewed from above.
            "Theater" => self.plot_symbol(at, [
                [2, 6], [2, 3], [22, 3], [22, 6],
                [4, 10], [4, 17], [10, 17], [10, 10],
                [14, 10], [14, 17], [20, 17], [20, 10],
            ], &[4, 4, 4]),
            // An open book with a single fold.
            "Library" => self.plot_symbol(at, [
                [2, 3], [7, 3], [12, 5], [17, 3], [22, 3], [22, 15],
                [17, 15], [12, 17], [7, 15], [2, 15], [2, 3],
                [12, 5], [12, 17],
            ], &[11, 2]),
            // Waterline above the tail and body of a fish.
            "Aquarium" => self.plot_symbol(at, [
                [2, 4], [7, 2], [12, 4], [17, 2], [22, 4],
                [8, 12], [12, 8], [17, 8], [22, 12], [17, 16], [12, 16],
                [8, 12], [2, 8], [2, 16], [8, 12],
            ], &[5, 10]),
            // Four chair backs around a rectangular table.
            "Dining" => self.plot_symbol(at, [
                [4, 6], [20, 6], [20, 14], [4, 14], [4, 6],
                [5, 2], [10, 2], [14, 2], [19, 2],
                [5, 18], [10, 18], [14, 18], [19, 18],
            ], &[5, 2, 2, 2, 2]),
            _ => false,
        }
    }

    fn names(&self, plan: &Floorplan, map: &Projection, doors: &[Opening], flights: &[Flight]) {
        let [x, y] = map.point(plan.cursor);
        // The crosshair extends eleven units before antialiasing. Keep a
        // small clear margin even on a four-metre room at 720p.
        let mut avoid = vec![self.area([x - 14, y - 14, x + 14, y + 14])];
        for d in doors {
            let inset = if d.leaves == 0 {
                3
            } else {
                d.width / d.leaves + 1
            };
            avoid.push(self.area(d.area(3, inset)));
        }
        if flights.is_empty() {
            if let Some(landing) = plan.landing {
                avoid.push(self.area(map.rect(landing)));
            }
        } else {
            for flight in flights {
                let [l, t, r, b] = flight.bounds;
                avoid.push(self.area([l - 2, t - 2, r + 2, b + 2]));
            }
        }
        let selection = plan.active.map(|r| self.area(map.rect(r)));
        let furniture: Vec<_> = plan
            .furniture
            .iter()
            .chain(&plan.water)
            .map(|r| self.area(map.rect(*r)))
            .collect();
        let beside = |finish: &str| (furniture.as_slice(), floor_color(finish));
        // Keep the normal face selected for the whole sheet. Only missed
        // names share a second measured pass, independent of room count.
        self.with_font(15, WALL, || {
            let mut pending = Vec::new();
            for (i, (&room, &(kind, finish))) in plan.rooms.iter().zip(&plan.labels).enumerate() {
                let [l, t, r, b] = map.rect(room);
                if r - l < 14 || b - t < 15 {
                    continue;
                }
                let active = selection.as_ref().filter(|_| Some(room) != plan.active);
                let area = self.area([l + 3, t + 3, r - 3, b - 3]);
                if !self.room_label(kind, &area, &avoid, active, beside(finish)) {
                    pending.push((i, kind, area, active, finish));
                }
            }
            if pending.is_empty() {
                return;
            }
            self.with_font(13, WALL, || {
                pending.retain(|(_, kind, area, active, finish)| {
                    !self.room_label(kind, area, &avoid, *active, beside(finish))
                });
            });
            // A mark only replaces a name that missed at both sizes.
            // Keep the original 15-unit face for aliases and room numbers.
            for (i, kind, area, active, finish) in pending {
                if self.room_symbol(kind, &area, &avoid, active) {
                    continue;
                }
                let short = match kind {
                    "Bathroom" => Some("Bath"),
                    "Bedroom" => Some("Bed"),
                    "Dressing room" => Some("Closet"),
                    _ => None,
                };
                let beside = beside(finish);
                if !short.is_some_and(|s| self.room_label(s, &area, &avoid, active, beside)) {
                    self.room_label(&(i + 1).to_string(), &area, &avoid, active, beside);
                }
            }
        });
    }

    /// What stands on the floor, in the ink of a pencil. The names go on top.
    fn contents(&self, plan: &Floorplan, map: &Projection) {
        // Water last, over the stones and plants of an aquarium.
        for (items, fill) in [(&plan.furniture, IVORY), (&plan.water, WATER)] {
            for r in items {
                let bounds @ [l, t, r, b] = map.rect(*r);
                if r - l >= 3 && b - t >= 3 {
                    self.fill(bounds, fill);
                    self.frame(bounds, 0.8, FURNITURE);
                }
            }
        }
    }

    /// The outside walls, with two fine lines where they are glass.
    fn facade(&self, plan: &Floorplan, map: &Projection) {
        let house @ [l, t, r, b] = map.rect(plan.bounds);
        let sides = [
            [[l, b], [r, b]],
            [[l, t], [r, t]],
            [[l, t], [l, b]],
            [[r, t], [r, b]],
        ];
        if let Some([from, to]) = plan.wall.and_then(|i| sides.get(i)) {
            self.line(*from, *to, 11., SELECT);
        }
        self.frame(house, 3.4, WALL);
        // Sliding panes stand a hand apart, which looks like a crooked wall
        // at this size.
        let onto = |v: i32, low: i32, high: i32| match v {
            _ if (v - low).abs() < 5 => low,
            _ if (v - high).abs() < 5 => high,
            _ => v,
        };
        let [west, north, east, south] = house;
        for pane in &plan.glass {
            let [l, t, r, b] = map.rect(*pane);
            if r - l > b - t {
                let y = onto((t + b) / 2, north, south);
                self.fill([l, y - 2, r, y + 2], IVORY);
                for y in [y - 2, y + 1] {
                    self.line([l, y], [r, y], 0.9, GLASS);
                }
            } else {
                let x = onto((l + r) / 2, west, east);
                self.fill([x - 2, t, x + 2, b], IVORY);
                for x in [x - 2, x + 1] {
                    self.line([x, t], [x, b], 0.9, GLASS);
                }
            }
        }
    }

    fn cursor(&self, at @ [x, y]: [i32; 2], accent: u32) {
        self.dot(at, 7, IVORY);
        self.dot(at, 6, accent);
        self.dot(at, 4, IVORY);
        self.dot(at, 2, accent);
        for [u, v] in [[0, -1], [0, 1], [-1, 0], [1, 0]] {
            let a = [x + u * 6, y + v * 6];
            let b = [x + u * 11, y + v * 11];
            self.line(a, b, 3., IVORY);
            self.line(a, b, 1.6, accent);
        }
    }

    /// Length of the chosen wall and how much of it is glass.
    fn wall(&self, plan: &Floorplan, wall: usize) {
        self.fill([0, 368, 400, 405], 0xefede3);
        self.line([0, 368], [400, 368], 0.8, HAIRLINE);
        let (length, glass) = wall_glass(plan, wall);
        let name = ["Street wall", "Garden wall", "Left wall", "Right wall"];
        let name = name.get(wall).copied().unwrap_or_default();
        self.text([19, 369, 187, 403], name, 17, WALL, 0);
        let size = format!("{length} m");
        self.text([110, 369, 296, 403], &size, 15, GRAPHITE, DT_CENTER);
        let share = format!("{:.0} % glass", 100. * glass / length.max(1.));
        self.text([270, 369, 381, 403], &share, 16, WALL, DT_RIGHT);
    }

    fn selection(&self, plan: &Floorplan) {
        let active = plan
            .active
            .and_then(|rect| plan.rooms.iter().position(|&room| room == rect));
        if let Some(wall) = plan.wall {
            self.wall(plan, wall);
            return;
        }
        let [x, y, u, v] = plan.active.unwrap_or(plan.bounds);
        let (w, d) = ((u - x).abs(), (v - y).abs());
        let area = w * d;
        let size = if area.fract() == 0. {
            format!("{area} m²")
        } else {
            format!("{area:.1} m²")
        };
        self.fill([0, 368, 400, 405], 0xefede3);
        self.line([0, 368], [400, 368], 0.8, HAIRLINE);
        let label = if plan.invalid {
            "Blocked".to_string()
        } else if let Some(i) = active
            && let Some(&(kind, finish)) = plan.labels.get(i)
        {
            let swatch = [190, 379, 207, 395];
            self.fill(swatch, floor_color(finish));
            self.frame(swatch, 0.9, 0x918879);
            for x in [191, 196, 201] {
                self.line([x, 393], [x + 5, 381], 0.8, 0xaf9a7d);
            }
            self.text([214, 369, 305, 403], finish, 15, WALL, 0);
            format!("{:02}   {kind}", i + 1)
        } else if plan.active.is_some() {
            "New room".to_string()
        } else {
            "House".to_string()
        };
        let color = if plan.invalid { ERROR } else { WALL };
        self.text([19, 369, 187, 403], &label, 17, color, 0);
        if active.is_none() || plan.invalid {
            self.text(
                [110, 369, 296, 403],
                &format!("{w} × {d} m"),
                15,
                GRAPHITE,
                DT_CENTER,
            );
        }
        self.text([302, 369, 381, 403], &size, 16, color, DT_RIGHT);
    }

    fn floorplan(&self, plan: &Floorplan, map: &Projection) {
        let accent = if plan.invalid { ERROR } else { SELECT };
        let flights = Flight::on(plan, map);
        self.dimensions(map);
        self.grid(map, &flights, plan.level);
        for (i, &room) in plan.rooms.iter().enumerate() {
            let finish = plan.labels.get(i).map_or("", |&(_, finish)| finish);
            self.fill(map.rect(room), floor_color(finish));
        }
        if let Some(rect) = plan.active {
            self.fill(
                map.rect(rect),
                if plan.invalid { 0xf4cfc1 } else { 0xf2d89e },
            );
        }
        self.contents(plan, map);
        if flights.is_empty() {
            if let Some(landing) = plan.landing {
                self.landing_outline(map.rect(landing));
            }
        } else {
            for flight in &flights {
                flight.draw(self, map.point(plan.cursor));
            }
        }
        for &room in &plan.rooms {
            self.frame(map.rect(room), 1.8, WALL);
        }
        self.facade(plan, map);
        if let Some(rect) = plan.active {
            let bounds @ [l, t, r, b] = map.rect(rect);
            self.frame(bounds, 3., accent);
            for p in [[l, t], [r, t], [r, b], [l, b]] {
                self.dot(p, 3, accent);
                self.dot(p, 1, IVORY);
            }
        }
        let doors: Vec<_> = (0..plan.doors.len())
            .filter_map(|i| Opening::on(plan, map, i))
            .collect();
        for door in &doors {
            door.draw(self);
        }
        self.names(plan, map, &doors, &flights);
        if plan.wall.is_none() {
            self.cursor(map.point(plan.cursor), accent);
        }
        self.selection(plan);
    }

    fn binding(&self, x: i32, y: i32, pad: &str, key: &str) {
        // Text for sticks/chords, a simple face-button glyph for ABXY.
        // The keyboard equivalent remains next to its controller input.
        let n = if matches!(pad, "A" | "B" | "X" | "Y") {
            self.dot([x + 9, y], 9, BRASS);
            self.text([x - 1, y - 11, x + 19, y + 10], pad, 14, FOREST, DT_CENTER);
            18
        } else {
            self.text([x, y - 12, x + 90, y + 12], pad, 15, BRASS, 0);
            let mut n = 0;
            self.with_font(15, BRASS, || {
                n = self.extent(pad).map_or(76, |s| s.cx * 400 / self.width);
            });
            n.min(90)
        };
        self.line([x + n + 8, y + 6], [x + n + 12, y - 5], 1., 0x97aaa4);
        self.text([x + n + 20, y - 12, x + 170, y + 12], key, 15, 0xe1e9df, 0);
    }

    fn controls(&self, hud: &EditorHud, start: i32, height: i32) {
        // Doubling the rounded panel height can leave the final source
        // scanline unpainted. GDI clips this extra unit to the bitmap.
        self.fill([0, start, 400, height + 1], FOREST);
        self.fill([0, start, 400, start + 2], BRASS);
        if hud.prompts.is_empty() {
            return;
        }
        self.text([19, start + 3, 153, start + 29], "CONTROLS", 13, BRASS, 0);
        self.text(
            [154, start + 3, 381, start + 29],
            "Controller   /   Keyboard",
            14,
            0xc0d1c8,
            DT_RIGHT,
        );
        // Always keep accept and cancel beside one another. A single spare
        // binding gets a full line above that pair, with no empty slot.
        let mut prompts = hud.prompts.to_vec();
        prompts.sort_by_key(|&(pad, _, _)| match pad {
            "A" => 1,
            "B" => 2,
            _ => 0,
        });
        let rows = prompts.len().div_ceil(2);
        let begin = start + 30;
        let end = height - 5;
        let mut next = 0;
        for row in 0..rows {
            let top = begin + (end - begin) * row as i32 / rows as i32;
            let bottom = begin + (end - begin) * (row + 1) as i32 / rows as i32;
            let mid = (top + bottom) / 2;
            let lone = prompts.len() % 2 == 1 && row == rows.saturating_sub(2);
            self.line([19, top], [381, top], 0.9, RULING);
            for column in 0..if lone { 1 } else { 2 } {
                let (pad, key, action) = prompts[next];
                next += 1;
                let label = match action {
                    "1 m" => "Move 1 m",
                    "4 m" => "Move 4 m",
                    other => other,
                };
                let x = if column == 0 { 19 } else { 211 };
                let text_y = if lone { mid } else { mid - 11 };
                self.text([x, text_y - 12, x + 176, text_y + 12], label, 17, IVORY, 0);
                if lone {
                    self.binding(211, mid, pad, key);
                } else {
                    self.binding(x, mid + 11, pad, key);
                }
            }
        }
    }

    pub(super) fn sheet(
        &self,
        hud: &EditorHud,
        height: i32,
        drawing: Option<(&Floorplan, &Projection)>,
    ) {
        let start = if drawing.is_some() { 405 } else { 127 };
        self.fill([0, 0, 400, start], PAPER);
        self.heading(hud, drawing.map(|(p, _)| p));
        if let Some((plan, map)) = drawing {
            self.floorplan(plan, map);
        }
        self.controls(hud, start, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::shop::furniture::architect_overlay::Stair;

    fn stair(area: [f32; 4], walk: [f32; 2]) -> Option<Stair> {
        Some(Stair {
            area,
            walk,
            steps: 18,
        })
    }

    fn kitchen() -> Floorplan {
        Floorplan {
            bounds: [-14., 0., 14., 18.],
            level: 1,
            count: 2,
            landing: Some([-1.25, 1., 1.25, 3.]),
            stair_up: None,
            stair_down: None,
            rooms: vec![[-8., 4., 0., 10.], [4., 7., 9., 11.]],
            labels: vec![("Theater", "Walnut"), ("Kitchen", "Terrazzo")],
            cursor: [3., 13.],
            active: None,
            doors: vec![[0., 7.], [4., 9.]],
            door_widths: vec![2.5, 3.],
            invalid: false,
            ..Default::default()
        }
    }

    fn sheet(plan: &Floorplan, width: i32, name: &'static str) -> Vec<u32> {
        let mut plan = plan.clone();
        // The second room, if the plan has one.
        if let Some(label) = plan.labels.get_mut(1) {
            label.0 = name;
        }
        let hud = EditorHud {
            owner: EditorOwner::Architect(Some(std::sync::Arc::new(plan))),
            title: "Floor plan".into(),
            detail: "Mark the first corner.".into(),
            valid: true,
            prompts: &[("A", "Enter", "Mark corner")],
        };
        super::super::render(&hud, width).2
    }

    #[test]
    fn kitchen_name_fits_beside_its_open_door_without_moving_the_rest_of_the_sheet() {
        let plan = kitchen();
        let map = Projection::new(plan.bounds).unwrap();
        let [l, t, r, b] = map.rect(plan.rooms[1]);
        for width in [266, 400, 426, 533] {
            let full = sheet(&plan, width, "Kitchen");
            let numbered = sheet(&plan, width, "2");
            assert_eq!(
                full[full.len() - width as usize] & 0xff_ffff,
                FOREST,
                "bottom edge at width {width}"
            );
            let px = |n: i32| (n * width + 200) / 400;
            let (mut first, mut last) = (width, 0);
            for (i, (a, b_pixel)) in full.iter().zip(&numbered).enumerate() {
                if a != b_pixel {
                    let (x, y) = (i as i32 % width, i as i32 / width);
                    assert!(
                        (px(l + 2)..px(r - 2)).contains(&x) && (px(t + 2)..px(b - 2)).contains(&y),
                        "width {width}, ({x},{y}) {a:08x} vs {b_pixel:08x}"
                    );
                    first = first.min(x);
                    last = last.max(x);
                }
            }
            assert!(
                last - first > px(30),
                "Kitchen reduced to a number at {width}"
            );
        }
    }

    #[test]
    fn glass_of_a_wall_counts_overlaps_once_and_leaves_out_the_other_walls() {
        let mut plan = kitchen();
        plan.glass = vec![
            [-14., -0.1, -4., 0.1],
            [-6., -0.1, -2., 0.1],
            [5., 17.9, 8., 18.1],
            [-14.1, 2., -13.9, 6.5],
            // Glass between two rooms belongs to no outside wall.
            [-3., 9., 3., 9.2],
        ];
        // The house is 28 by 18 m.
        assert_eq!(wall_glass(&plan, 0), (28., 12.));
        assert_eq!(wall_glass(&plan, 1), (28., 3.));
        assert_eq!(wall_glass(&plan, 2), (18., 4.5));
        assert_eq!(wall_glass(&plan, 3), (18., 0.));
    }

    #[test]
    fn furniture_water_glass_and_the_chosen_wall_change_only_their_own_place() {
        let plan = kitchen();
        let map = Projection::new(plan.bounds).unwrap();
        let sofa = [-12., 12., -8., 14.];
        let tank = [9., 13., 13., 14.];
        let pane = [-10., -0.1, -4., 0.1];
        for width in [266, 400, 533] {
            let px = |n: i32| (n * width + 200) / 400;
            let before = sheet(&plan, width, "Kitchen");
            let within = |after: &[u32], places: &[Box2]| {
                let mut hits = vec![0; places.len()];
                for (i, _) in before
                    .iter()
                    .zip(after)
                    .enumerate()
                    .filter(|(_, p)| p.0 != p.1)
                {
                    let (x, y) = (i as i32 % width, i as i32 / width);
                    let at = places.iter().position(|&[l, t, r, b]| {
                        (px(l)..=px(r)).contains(&x) && (px(t)..=px(b)).contains(&y)
                    });
                    hits[at.unwrap_or_else(|| panic!("({x},{y}) at {width}"))] += 1;
                }
                assert!(hits.iter().all(|&n| n > 8), "{hits:?} at {width}");
            };
            let around = |r: [f32; 4], by: i32| {
                let [l, t, r, b] = map.rect(r);
                [l - by, t - by, r + by, b + by]
            };
            let mut next = plan.clone();
            next.furniture = vec![sofa];
            next.water = vec![tank];
            next.glass = vec![pane];
            let after = sheet(&next, width, "Kitchen");
            within(&after, &[around(sofa, 2), around(tank, 2), around(pane, 4)]);
            let middle = |r: [f32; 4]| {
                let [l, t, r, b] = map.rect(r);
                after[(px((t + b) / 2) * width + px((l + r) / 2)) as usize] & 0xff_ffff
            };
            assert_eq!((middle(sofa), middle(tank)), (IVORY, WATER));

            // The garden wall, the cursor which goes away, and the footer.
            next = plan.clone();
            next.wall = Some(1);
            let [l, t, r, _] = map.rect(plan.bounds);
            let [x, y] = map.point(plan.cursor);
            within(
                &sheet(&next, width, "Kitchen"),
                &[
                    [l - 8, t - 8, r + 8, t + 8],
                    [x - 26, y - 26, x + 26, y + 26],
                    [0, 366, 400, 407],
                ],
            );
        }
    }

    #[test]
    fn smaller_name_respects_cursor_swing_landing_and_preview() {
        let mut plan = kitchen();
        let protected = |p: &Floorplan| {
            assert!(sheet(p, 426, "Kitchen") == sheet(p, 426, "2"));
        };
        plan.cursor = [7., 9.];
        protected(&plan);
        plan.cursor = [3., 13.];
        plan.door_widths[1] = 1.5;
        protected(&plan);
        plan.door_widths[1] = 3.;
        plan.landing = Some([5., 8., 7.5, 10.]);
        protected(&plan);
        plan.landing = None;
        plan.stair_up = stair([5.5, 7., 7.5, 11.], [0., -1.]);
        protected(&plan);
        plan.stair_down = plan.stair_up.take();
        protected(&plan);
        plan.stair_down = None;
        plan.active = Some([6., 6., 10., 12.]);
        plan.invalid = true;
        protected(&plan);
    }

    fn compact_room() -> Floorplan {
        let mut plan = kitchen();
        plan.rooms[1] = [4., 7., 7., 10.];
        plan.doors.truncate(1);
        plan.door_widths.truncate(1);
        plan
    }

    #[test]
    fn four_distinct_marks_only_when_the_full_room_name_would_not_fit() {
        let mut plan = compact_room();
        let map = Projection::new(plan.bounds).unwrap();
        let names = ["Theater", "Library", "Aquarium", "Dining"];
        for width in [220, 266, 400, 533, 650] {
            let px = |n: i32| (n * width + 200) / 400;
            let ink = |p: &Floorplan, name: &'static str| {
                let pixels = sheet(p, width, name);
                let [l, t, r, b] = map.rect(p.rooms[1]);
                let mut marks = Vec::new();
                for y in px(t + 3)..px(b - 3) {
                    for x in px(l + 3)..px(r - 3) {
                        if (pixels[(y * width + x) as usize] >> 8) & 255 < 144 {
                            marks.push((x, y));
                        }
                    }
                }
                assert!(!marks.is_empty(), "{name} at {width}");
                let span = marks.iter().map(|&(x, _)| x).max().unwrap()
                    - marks.iter().map(|&(x, _)| x).min().unwrap();
                (marks, span)
            };
            // The same room expands, then shrinks below the symbol width.
            plan.rooms[1] = [4., 7., 7., 10.];
            let mut seen = Vec::new();
            for name in names {
                let (marks, span) = ink(&plan, name);
                assert!((px(12)..=px(24)).contains(&span), "{name} at {width}");
                assert!(!seen.contains(&marks), "{name} at {width}");
                seen.push(marks);
            }
            plan.rooms[1] = [4., 7., 13., 10.];
            for name in names {
                assert!(ink(&plan, name).1 > px(25), "{name} at {width}");
            }
            plan.rooms[1] = [4., 7., 6., 10.];
            let numbered = ink(&plan, "2");
            assert!(numbered.1 < px(12));
            assert_eq!(ink(&plan, "Aquarium"), numbered);
        }
    }

    #[test]
    fn centred_preset_crosshair_leaves_a_small_mark_opposite_the_door() {
        let mut plan = kitchen();
        plan.rooms[1] = [4., 6., 10., 10.];
        plan.cursor = [7., 8.];
        plan.active = Some(plan.rooms[1]);
        let map = Projection::new(plan.bounds).unwrap();
        let [x, y] = map.point(plan.cursor);
        for width in [267, 400, 426, 533] {
            let px = |n: i32| (n * width + 200) / 400;
            for side in [-1, 1] {
                plan.doors[1] = [7. + 3. * side as f32, 8.];
                plan.door_widths[1] = 1.5;
                let blank = sheet(&plan, width, " ");
                let mut seen = Vec::new();
                for name in ["Aquarium", "Library", "Dining", "Theater", "2"] {
                    let image = sheet(&plan, width, name);
                    let mut points = Vec::new();
                    for row in px(y - 20)..px(y + 20) {
                        for col in px(x - 32)..px(x + 32) {
                            let i = (row * width + col) as usize;
                            if blank[i] != image[i] {
                                assert!((col - px(x)) * -side >= px(12));
                                points.push(i);
                            }
                        }
                    }
                    assert!(
                        !points.is_empty() && !seen.contains(&points),
                        "{name} {width} {side}"
                    );
                    seen.push(points);
                }
            }
        }
    }

    #[test]
    fn compact_marks_respect_door_cursor_flights_landing_and_other_room_preview() {
        let mut plan = compact_room();
        // Kitchen has no symbol. Both names miss the two text passes, so
        // a blocked symbol must result in exactly the same numbered sheet.
        let blocked = |p: &Floorplan| {
            assert!(sheet(p, 400, "Library") == sheet(p, 400, "Kitchen"));
        };
        plan.active = Some(plan.rooms[1]);
        // Exclude the selected-room caption, which also spells out the name.
        let rows = 135 * 400..333 * 400;
        assert!(sheet(&plan, 400, "Library")[rows.clone()] != sheet(&plan, 400, "Kitchen")[rows]);
        plan.active = None;
        plan.doors.push([4., 8.5]);
        plan.door_widths.push(1.5);
        blocked(&plan);
        plan.doors.truncate(1);
        plan.door_widths.truncate(1);
        plan.cursor = [5.5, 8.5];
        blocked(&plan);
        plan.cursor = [3., 13.];
        plan.landing = Some([5., 8., 6., 9.]);
        blocked(&plan);
        plan.landing = None;
        plan.stair_up = stair([5., 7., 6., 10.], [0., -1.]);
        blocked(&plan);
        plan.stair_down = plan.stair_up.take();
        blocked(&plan);
        plan.stair_down = None;
        plan.active = Some([5., 6., 8., 11.]);
        plan.invalid = true;
        blocked(&plan);
    }

    #[test]
    fn a_dining_correction_draws_only_a_dashed_perimeter_without_a_stair_key() {
        let mut plan = kitchen();
        plan.rooms = vec![[-8., 4., -2., 8.], [3., 6., 9., 11.]];
        plan.labels = vec![("Aquarium", "Limestone"), ("Dining", "Oak")];
        plan.active = Some(plan.rooms[1]);
        plan.cursor = [6., 8.5];
        plan.doors = vec![[-2., 6.], [3., 8.5]];
        plan.door_widths = vec![1.5, 2.5];
        let barrier = [0.61, 3.349, 2.59, 8.09];
        let bounds = Projection::new(plan.bounds).unwrap().rect(barrier);
        for width in [266, 400, 426, 533] {
            plan.landing = None;
            let plain = sheet(&plan, width, "Dining");
            plan.landing = Some(barrier);
            let guided = sheet(&plan, width, "Dining");
            let [l, t, r, b] = bounds.map(|n| (n * width + 200) / 400);
            let mut edges = [false; 4];
            for (i, (a, b_pixel)) in plain.iter().zip(&guided).enumerate() {
                if a == b_pixel {
                    continue;
                }
                let (x, y) = (i as i32 % width, i as i32 / width);
                assert!((l - 2..=r + 2).contains(&x) && (t - 2..=b + 2).contains(&y));
                let near = [(x - l).abs(), (y - t).abs(), (x - r).abs(), (y - b).abs()];
                assert!(
                    near.iter().any(|&d| d <= 2),
                    "guide ink inside {width} px sheet"
                );
                for (edge, distance) in edges.iter_mut().zip(near) {
                    *edge |= distance <= 2;
                }
            }
            assert!(edges.into_iter().all(|drawn| drawn));
            // The left edge is clear of the active door. A continuous
            // frame would show a single run of ink here.
            let mut runs = 0;
            let mut last = false;
            let mut full_ink = false;
            for y in t + 2..b - 2 {
                let mut ink = false;
                for x in l - 2..=l + 2 {
                    let i = (y * width + x) as usize;
                    full_ink |= guided[i] & 0xff_ffff == RULING && plain[i] != guided[i];
                    ink |= plain[i] != guided[i];
                }
                runs += usize::from(ink && !last);
                last = ink;
            }
            assert!(runs >= 3, "{runs} dashes at {width} px");
            // Keep some solid ink after downsampling. Narrow strips may blend.
            assert!(width < 400 || full_ink, "washed-out guide at {width} px");
        }
    }

    #[test]
    fn stair_directions_follow_the_supplied_runs_and_only_replace_the_landing_when_drawable() {
        let mut plan = kitchen();
        plan.count = 3;
        plan.rooms[0] = [-12., 4., -4., 10.];
        plan.doors[0] = [-4., 7.];
        let map = Projection::new(plan.bounds).unwrap();
        for width in [266, 400, 533] {
            let px = |n: i32| (n * width + 200) / 400;
            let row = |n| (px(n) * width) as usize;
            let mut p = plan.clone();
            let old = sheet(&p, width, "Kitchen");
            p.stair_up = stair([f32::NAN, 2., 1., 7.], [0., -1.]);
            p.stair_down = stair([20., 3., 22., 8.], [0., 1.]);
            assert!(sheet(&p, width, "Kitchen") == old);
            p.landing = None;
            let bare = sheet(&p, width, "Kitchen");
            assert_ne!(bare[row(302)..row(323)], old[row(302)..row(323)]);
            for (i, (up, down)) in [(true, false), (false, true), (true, true)]
                .into_iter()
                .enumerate()
            {
                // Supply the same storey each time. The projected up
                // arrow points toward the front, the down arrow away.
                p.stair_up = stair([0.61, 3.11, 2.59, 9.35], [0., -1.]).filter(|_| up);
                p.stair_down = stair([-2.59, 3.349, -0.61, 8.09], [0., 1.]).filter(|_| down);
                p.landing = plan.landing;
                let rendered = sheet(&p, width, "Kitchen");
                p.landing = None;
                assert!(rendered == sheet(&p, width, "Kitchen"));
                assert_eq!(rendered[..row(115)], old[..row(115)]);
                assert_ne!(rendered[row(342)..row(364)], bare[row(342)..row(364)]);
                assert_eq!(rendered[row(368)..], old[row(368)..]);
                let flights = Flight::on(&p, &map);
                assert_eq!(flights.len(), usize::from(up) + usize::from(down));
                for flight in flights {
                    // The arrowhead has more dark ink than the tail.
                    // Count just the run, excluding the key and the cursor.
                    let [l, t, r, b] = flight.bounds.map(px);
                    let ink = |start, end| {
                        (start..end)
                            .flat_map(|y| (l..r).map(move |x| (y * width + x) as usize))
                            .filter(|&i| (rendered[i] >> 8) & 255 < 132)
                            .count()
                    };
                    let top = ink(t, (t + b) / 2);
                    let bottom = ink((t + b) / 2, b);
                    assert!(top > 0 && bottom > 0 && top != bottom);
                    assert_eq!(bottom > top, flight.up);
                }
                if let Ok(dir) = std::env::var("PANDAMART_HUD_PREVIEW") {
                    let h = rendered.len() as i32 / width;
                    let id = 4000 + 1000 * i as u64 + width as u64;
                    dump_bmp(&dir, id, width, h, &rendered);
                }
            }
        }
    }

    /// The arrow points the way somebody walks, whichever way the flight runs,
    /// and the open side is where the walk begins.
    #[test]
    fn a_flight_runs_in_any_of_the_four_directions_of_the_plan() {
        let mut plan = kitchen();
        plan.landing = None;
        plan.rooms.truncate(1);
        plan.rooms[0] = [-13., 12., -9., 17.];
        plan.labels.truncate(1);
        plan.doors.truncate(1);
        plan.doors[0] = [-9., 14.];
        plan.cursor = [-11., 15.];
        let map = Projection::new(plan.bounds).unwrap();
        const WIDTH: i32 = 800;
        let long = [2., 4.];
        for (walk, upright, onward) in [
            ([0., -1.], true, true),
            ([0., 1.], true, false),
            ([1., 0.], false, true),
            ([-1., 0.], false, false),
        ] {
            let size = if upright { long } else { [4., 2.] };
            plan.stair_up = stair([3., 5., 3. + size[0], 5. + size[1]], walk);
            let flights = Flight::on(&plan, &map);
            let [f] = flights.as_slice() else { panic!() };
            assert_eq!((f.upright, f.onward), (upright, onward));
            let sheet = sheet(&plan, WIDTH, "Kitchen");
            let px = |n: i32| (n * WIDTH + 200) / 400;
            let [l, t, r, b] = f.bounds.map(px);
            // Dark ink of the arrow, by its distance from the start.
            let mut ink = [0; 2];
            // Colour of the rail across both ends, clear of the side rails.
            let mut rails = [0; 2];
            for y in t..b {
                for x in l..r {
                    let c = sheet[(y * WIDTH + x) as usize];
                    let (at, long) = if upright {
                        (y - t, b - t)
                    } else {
                        (x - l, r - l)
                    };
                    let (off, wide) = if upright {
                        (x - l, r - l)
                    } else {
                        (y - t, b - t)
                    };
                    let far = usize::from((at * 2 >= long) == onward);
                    if (c >> 8) & 255 < 132 {
                        ink[far] += 1;
                    }
                    let edge = at < 3 || at >= long - 3;
                    let inner = (wide / 3..wide * 2 / 3).contains(&off);
                    if edge && inner && c & 0xff_ffff == 0x82a99e {
                        rails[far] += 1;
                    }
                }
            }
            assert!(ink[1] > ink[0] && ink[0] > 0, "{walk:?} {ink:?}");
            assert!(rails[1] > rails[0], "{walk:?} {rails:?}");
        }
    }
}
