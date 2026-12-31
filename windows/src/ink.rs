//! Shared, deterministic geometry for live previews and editable PDF ink.
use eframe::egui::*;
pub const NAMES: [&str; 8] = [
    "Monoline",
    "Fountain",
    "Fineliner",
    "Chisel",
    "Round brush",
    "Flat brush",
    "Soft brush",
    "Dry brush",
];
pub struct Path {
    pub points: Vec<Pos2>,
    pub width: f32,
    pub alpha: u8,
}
pub fn paths(points: &[Pos2], width: f32, nib: usize) -> Vec<Path> {
    if points.is_empty()
        || !width.is_finite()
        || width <= 0.
        || points.iter().any(|p| !p.is_finite())
    {
        return vec![];
    }
    let mut pts = points.to_vec();
    if pts.len() == 1 {
        pts.push(pts[0] + vec2(0.01, 0.));
    }
    let nib = nib.min(7);
    let path = |width, alpha, points| Path {
        width,
        alpha,
        points,
    };
    match nib {
        0 | 2 => vec![path(width * if nib == 2 { 0.45 } else { 1. }, 255, pts)],
        6 => (1..=4)
            .rev()
            .map(|k| path(width * k as f32 * 0.65, 18, pts.clone()))
            .collect(),
        7 => (0..5)
            .map(|k| {
                path(
                    width * 0.13,
                    if k % 2 == 0 { 153 } else { 82 },
                    pts.iter()
                        .map(|p| *p + vec2((k as f32 - 2.) * width * 0.3, 0.))
                        .collect(),
                )
            })
            .collect(),
        _ => {
            let total: f32 = pts.windows(2).map(|p| p[0].distance(p[1])).sum();
            let mut distance = 0.;
            pts.windows(2)
                .map(|p| {
                    let delta = p[1] - p[0];
                    let len = delta.length();
                    let t = if total > 0. {
                        (distance + len * 0.5) / total
                    } else {
                        0.5
                    };
                    let angle = delta.y.atan2(delta.x);
                    let sine = (std::f32::consts::PI * t).sin().max(0.);
                    let factor = match nib {
                        1 => 0.25 + 0.75 * sine.sqrt(),
                        3 => 0.3 + 0.7 * (angle - 0.7).sin().abs(),
                        4 => 1.6 * (0.3 + 0.7 * sine),
                        _ => 1.7 * (0.3 + 0.7 * angle.sin().abs()),
                    };
                    distance += len;
                    path((width * factor).max(0.1), 255, p.to_vec())
                })
                .collect()
        }
    }
}
pub fn paint(painter: &Painter, points: &[Pos2], width: f32, nib: usize, color: Color32) {
    for path in paths(points, width, nib) {
        painter.add(Shape::line(
            path.points,
            Stroke::new(
                path.width,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), path.alpha),
            ),
        ));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_are_finite_and_distinct() {
        let points: Vec<_> = (0..32)
            .map(|i| pos2(i as f32 * 2., (i as f32 * 0.3).sin() * 8.))
            .collect();
        for n in 0..8 {
            let p = paths(&points, 4., n);
            assert!(!p.is_empty());
            assert!(p
                .iter()
                .all(|v| v.width.is_finite() && v.width > 0. && v.points.len() >= 2));
        }
        assert_eq!(paths(&points, 4., 6).len(), 4);
        assert_eq!(paths(&points, 4., 7).len(), 5);
        assert!(paths(&points, 4., 1)[0].width < paths(&points, 4., 1)[15].width);
        assert!(paths(&[pos2(f32::NAN, 0.)], 4., 0).is_empty());
        assert_eq!(paths(&[pos2(1., 1.)], 4., 0)[0].points.len(), 2);
    }
}
