//! What is left of a floor around an opening. Plain geometry: no props, no
//! game.
use super::super::mansionplan::Rect;

/// Edges closer than this count as one.
const EDGE: f32 = 0.002;
pub(super) fn meets(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] - EDGE && b.min[i] < a.max[i] - EDGE)
}

pub(super) fn within(outer: Rect, r: Rect) -> bool {
    (0..2).all(|i| outer.min[i] <= r.min[i] + EDGE && r.max[i] <= outer.max[i] + EDGE)
}

pub(super) fn common(a: Rect, b: Rect) -> Option<Rect> {
    let r = Rect {
        min: std::array::from_fn(|i| a.min[i].max(b.min[i])),
        max: std::array::from_fn(|i| a.max[i].min(b.max[i])),
    };
    (0..2).all(|i| r.max[i] - r.min[i] > EDGE).then_some(r)
}

/// What is left of `from` beside `cut`, in at most four parts each.
pub(super) fn without(from: &[Rect], cut: Rect) -> Vec<Rect> {
    let mut out = Vec::with_capacity(from.len() + 3);
    for &r in from {
        let Some(c) = common(r, cut) else {
            out.push(r);
            continue;
        };
        let parts = [
            Rect::between(r.min, [r.max[0], c.min[1]]),
            Rect::between([r.min[0], c.max[1]], r.max),
            Rect::between([r.min[0], c.min[1]], [c.min[0], c.max[1]]),
            Rect::between([c.max[0], c.min[1]], [r.max[0], c.max[1]]),
        ];
        out.extend(
            parts
                .into_iter()
                .filter(|p| (0..2).all(|i| p.max[i] - p.min[i] > EDGE)),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_with_a_hole_is_what_lies_around_it() {
        let floor = Rect::between([0., 0.], [10., 6.]);
        let hole = Rect::between([4., 2.], [6., 5.]);
        let rest = without(&[floor], hole);
        assert_eq!(rest.len(), 4);
        for (i, a) in rest.iter().enumerate() {
            assert!(within(floor, *a) && !meets(*a, hole), "{a:?}");
            assert!(rest[..i].iter().all(|b| !meets(*a, *b)), "{a:?}");
        }
        let size = |r: &Rect| (r.max[0] - r.min[0]) * (r.max[1] - r.min[1]);
        assert_eq!(rest.iter().map(size).sum::<f32>(), 54.);
        // Nothing is left of a part inside the hole, and all of one beside it.
        assert!(without(&[Rect::between([4.5, 3.], [5., 4.])], hole).is_empty());
        let beside = Rect::between([0., 0.], [4., 6.]);
        assert_eq!(without(&[beside], hole), [beside]);
    }
}
