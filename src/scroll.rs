//! Content-aware scroll mapping shared by the editor and translation panes.
//!
//! The two panes contain the same paragraphs but their line heights can differ
//! (a translation wraps differently from its source). Mapping raw scrollTop
//! values would drift; instead we pair the top and bottom of each paragraph,
//! add the scrollable endpoints, and interpolate piecewise-linearly.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub from: f32,
    pub to: f32,
}

pub fn build_anchors(pairs: &[(f32, f32)], from_max: f32, to_max: f32) -> Vec<Anchor> {
    let from_limit = from_max.max(0.0);
    let to_limit = to_max.max(0.0);
    let mut anchors = vec![Anchor { from: 0.0, to: 0.0 }];
    if from_limit <= 0.0 || to_limit <= 0.0 {
        return anchors;
    }

    for &(from, to) in pairs {
        if !from.is_finite() || !to.is_finite() {
            continue;
        }
        let prev = *anchors.last().unwrap();
        if from <= prev.from || from >= from_limit {
            continue;
        }
        if to < prev.to || to > to_limit {
            continue;
        }
        anchors.push(Anchor { from, to });
    }

    anchors.push(Anchor {
        from: from_limit,
        to: to_limit,
    });
    dedupe(anchors)
}

fn dedupe(anchors: Vec<Anchor>) -> Vec<Anchor> {
    let mut out: Vec<Anchor> = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        if let Some(prev) = out.last_mut() {
            if anchor.from <= prev.from {
                prev.to = prev.to.max(anchor.to);
                continue;
            }
        }
        out.push(anchor);
    }
    out
}

pub fn map_scroll_top(value: f32, anchors: &[Anchor]) -> f32 {
    if anchors.is_empty() {
        return 0.0;
    }
    if anchors.len() == 1 {
        return anchors[0].to;
    }
    let start = anchors[0];
    let end = *anchors.last().unwrap();
    if value <= start.from {
        return start.to;
    }
    if value >= end.from {
        return end.to;
    }

    let mut lo = 0usize;
    let mut hi = anchors.len() - 1;
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if anchors[mid].from <= value {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let a = anchors[lo];
    let b = anchors[lo + 1];
    if b.from <= a.from {
        return b.to;
    }
    let t = (value - a.from) / (b.from - a.from);
    a.to + t * (b.to - a.to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_layout_is_identity() {
        let a = build_anchors(&[(26.0, 26.0), (200.0, 200.0), (320.0, 320.0)], 1000.0, 1000.0);
        assert!((map_scroll_top(170.0, &a) - 170.0).abs() < 0.01);
        assert_eq!(map_scroll_top(1000.0, &a), 1000.0);
    }

    #[test]
    fn aligns_block_boundaries_with_different_heights() {
        let pairs = [
            (26.0, 26.0),
            (180.0, 340.0),
            (200.0, 360.0),
            (360.0, 600.0),
        ];
        let a = build_anchors(&pairs, 1200.0, 2000.0);
        assert!((map_scroll_top(180.0, &a) - 340.0).abs() < 0.01);
        assert!((map_scroll_top(103.0, &a) - 183.0).abs() < 0.5);
        assert!((map_scroll_top(1200.0, &a) - 2000.0).abs() < 0.01);
    }

    #[test]
    fn handles_degenerate_scroll_ranges() {
        assert_eq!(map_scroll_top(100.0, &build_anchors(&[(26.0, 26.0)], 500.0, 0.0)), 0.0);
        assert_eq!(map_scroll_top(0.0, &build_anchors(&[(26.0, 26.0)], 0.0, 500.0)), 0.0);
    }

    #[test]
    fn drops_out_of_range_anchors_monotonically() {
        let a = build_anchors(
            &[
                (26.0, 26.0),
                (300.0, 700.0),
                (800.0, 9900.0),
                (900.0, 100.0),
            ],
            500.0,
            400.0,
        );
        let mut prev = -1.0;
        for step in 0..=20 {
            let v = map_scroll_top(step as f32 * 25.6, &a);
            assert!(v >= prev);
            assert!(v <= 400.0);
            prev = v;
        }
        assert_eq!(map_scroll_top(500.0, &a), 400.0);
    }
}
