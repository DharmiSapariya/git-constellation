//! One six-second timeline, rendered as CSS for image viewers or concrete SVG
//! attributes for raster export. All coordinates are relative to the M6 pose.
mod clearance;
mod plan;

use crate::layout::anchors::SeededRng;
use crate::model::Point;
use crate::svg::fmt;
use std::ops::Range;

pub const LOOP_SECONDS: f64 = 6.0;
const BOB: f64 = 3.0;
const TRAVEL: f64 = 14.0;
const TWINKLES: usize = 24;

#[derive(Clone, Copy)]
struct Pose {
    offset: Point,
    alpha: f64,
}
impl Pose {
    fn new(x: f64, y: f64, alpha: f64) -> Self {
        Self {
            offset: (x, y),
            alpha,
        }
    }
    fn interpolate(self, other: Self, t: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Self::new(
            mix(self.offset.0, other.offset.0),
            mix(self.offset.1, other.offset.1),
            mix(self.alpha, other.alpha),
        )
    }
}

struct Track {
    range: Range<usize>,
    period: f64,
    delay: f64,
    keys: Vec<(f64, Pose)>,
}
impl Track {
    fn sample(&self, time: f64) -> Pose {
        let phase = ((time + self.delay) / self.period).rem_euclid(1.0);
        let right = self
            .keys
            .partition_point(|(p, _)| *p <= phase)
            .clamp(1, self.keys.len() - 1);
        let (start, a) = self.keys[right - 1];
        let (end, b) = self.keys[right];
        a.interpolate(b, (phase - start) / (end - start))
    }
    fn keyframes(&self) -> String {
        let mut css = String::new();
        let moves = self.keys.iter().any(|(_, v)| v.offset != (0.0, 0.0));
        let fades = self.keys.iter().any(|(_, v)| v.alpha != 1.0);
        for (phase, pose) in &self.keys {
            css.push_str(&format!("{}%{{", fmt(phase * 100.0)));
            if moves {
                css.push_str(&format!(
                    "transform:translate({}px,{}px);",
                    fmt(pose.offset.0),
                    fmt(pose.offset.1)
                ));
            }
            if fades {
                css.push_str(&format!("opacity:{};", fmt(pose.alpha)));
            }
            css.push('}');
        }
        css
    }
}

pub(crate) struct Timeline {
    pub reference: String,
    tracks: Vec<Track>,
}

impl Timeline {
    pub(crate) fn still(reference: String) -> Self {
        Self {
            reference,
            tracks: Vec::new(),
        }
    }

    fn pulse(
        &mut self,
        range: Range<usize>,
        seed: u64,
        kind: &str,
        index: usize,
        ends: (Pose, Pose),
        short: bool,
    ) {
        let mut rng = SeededRng::for_layer(seed, kind, index as u64, 0);
        let period = if short && rng.unit() < 0.5 {
            3.0
        } else {
            LOOP_SECONDS
        };
        let delay = (rng.unit() * period * 100.0).floor() / 100.0;
        self.tracks.push(Track {
            range,
            period,
            delay,
            keys: vec![(0.0, ends.0), (0.5, ends.1), (1.0, ends.0)],
        });
    }

    pub fn playback(&self) -> String {
        self.render(None)
    }
    pub fn frame(&self, time: f64) -> String {
        self.render(Some(time))
    }

    fn render(&self, time: Option<f64>) -> String {
        let mut out = String::with_capacity(self.reference.len() + self.tracks.len() * 240);
        let mut cursor = 0;
        for (i, track) in self.tracks.iter().enumerate() {
            out.push_str(&self.reference[cursor..track.range.start]);
            if let Some(t) = time {
                let p = track.sample(t);
                out.push_str(&format!(
                    "<g opacity=\"{}\" transform=\"translate({} {})\">",
                    fmt(p.alpha),
                    fmt(p.offset.0),
                    fmt(p.offset.1)
                ));
            } else {
                out.push_str(&format!("<g class=\"gc-m{i}\">"));
            }
            out.push_str(&self.reference[track.range.clone()]);
            out.push_str("</g>");
            cursor = track.range.end;
        }
        out.push_str(&self.reference[cursor..]);
        if time.is_none() {
            let mut css = String::from("<style>@media (prefers-reduced-motion: no-preference){");
            let mut definitions = std::collections::BTreeMap::new();
            for (i, t) in self.tracks.iter().enumerate() {
                let keys = t.keyframes();
                let next = definitions.len();
                let id = *definitions.entry(keys).or_insert(next);
                css.push_str(&format!(
                    ".gc-m{i}{{animation:gc-k{id} {}s linear -{}s infinite}}",
                    fmt(t.period),
                    fmt(t.delay)
                ));
            }
            for (keys, id) in definitions {
                css.push_str(&format!("@keyframes gc-k{id}{{{keys}}}"));
            }
            css.push_str("}</style>");
            if let Some(at) = out.find("<defs>") {
                out.insert_str(at, &css);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sampled_triangle_wraps_and_staggers() {
        let mut sky = Timeline::still(String::new());
        for i in 0..2 {
            sky.pulse(
                0..0,
                7,
                "halo",
                i,
                (Pose::new(0., 0., 0.8), Pose::new(0., 0., 1.0)),
                false,
            );
        }
        assert_ne!(sky.tracks[0].delay, sky.tracks[1].delay);
        let t = &sky.tracks[0];
        for (seconds, want) in [(0., 0.8), (1.5, 0.9), (3., 1.), (6., 0.8)] {
            let p = t.sample(seconds - t.delay);
            assert!((p.alpha - want).abs() < 1e-9);
            assert_eq!(p.offset, (0., 0.));
        }
    }
}
