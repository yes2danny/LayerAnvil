//! Millimetres in assembled coordinates. Invert the lid for the print plate.
use anyhow::{ensure, Result};
use manifold3d::{CrossSection, Manifold};
use rayon::prelude::*;
use serde_json::{json, Value};

use super::maze::{Cell, Maze, ANGLE, COLS, PITCH};
use super::Project;

const DEPTH: f64 = 3.;
const ROOF: f64 = 3.4;
const HALF: f64 = 6.; // degrees

fn sector(profile: &[[f64; 2]], start: f64, sweep: f64) -> Manifold {
    let section = CrossSection::from_polygons(&[profile.to_vec()]);
    Manifold::revolve(&section, 360, sweep).rotate(0., 0., start)
}

fn band(r: f64, outer: f64, low: f64, high: f64, start: f64, width: f64) -> Manifold {
    sector(
        &[[r, low], [outer, low], [outer, high], [r, high]],
        start,
        width,
    )
}

fn twin(shape: Manifold) -> Manifold {
    shape.union(&shape.rotate(0., 0., 180.))
}

pub(super) struct Design<'a> {
    pub maze: &'a Maze,
    project: &'a Project,
    outer: f64,
    radius: f64,
    pub bore: f64,
    base: f64,
    zero: f64,
    pub height: f64,
    pub top: f64,
}

impl<'a> Design<'a> {
    pub fn new(maze: &'a Maze, project: &'a Project) -> Self {
        let outer = project.diameter as f64 / 2.;
        let radius = outer - 3.5;
        let bore = radius - 5.5;
        let base = if maze.rows == 1 { 3.2 } else { 7.2 };
        let zero = base + 4.4;
        let height = zero + ((maze.rows - 1) * PITCH) as f64 + 8.4;
        let top = if maze.rows == 1 {
            zero + 6.
        } else {
            height + 3.4
        };
        Self {
            maze,
            project,
            outer,
            radius,
            bore,
            base,
            zero,
            height,
            top,
        }
    }

    fn sample(&self) -> bool {
        self.maze.rows == 1
    }

    // Matching sloping end profiles keep the shaft and track aligned at T junctions.
    fn groove(&self, [x, y]: Cell, [u, v]: Cell) -> Manifold {
        let r = self.radius;
        let floor = self.zero + (y * PITCH) as f64 - 1.4 - self.project.gap - 0.1;
        let roof = self.zero + (v * PITCH) as f64 + ROOF + self.project.gap + 0.3;
        sector(
            &[
                [r - DEPTH, floor],
                [r + 1., floor],
                [r + 1., roof + 1.],
                [r - DEPTH, roof - DEPTH],
            ],
            (x * ANGLE) as f64 - HALF,
            ((u - x) * ANGLE) as f64 + 2. * HALF,
        )
    }

    pub fn core(&self) -> Manifold {
        let (outer, r, bore, base, h) =
            (self.outer, self.radius, self.bore, self.base, self.height);
        let inner = if self.sample() { bore } else { 0. };
        let mut profile = vec![
            [inner, 0.],
            [outer - 0.6, 0.],
            [outer, 0.6],
            [outer, base - 0.5],
            [outer - 0.5, base],
            [r, base],
            [r, h - 0.55],
            [r - 0.55, h],
            [bore + 0.6, h],
            [bore, h - 0.6],
        ];
        if !self.sample() {
            profile.extend([[bore, 3.6], [bore - 1., 2.6], [0., 2.6]]);
        }
        let body = sector(&profile, 0., 360.);
        let mut tracks: Vec<_> = self
            .maze
            .edges
            .iter()
            .map(|&[a, b]| self.groove(a, b))
            .collect();
        tracks.push(self.groove([0, self.maze.rows - 1], [0, self.maze.rows]));
        // Wide home keyway, then 18° reference marks.
        let mut cuts = vec![
            body,
            twin(Manifold::batch_union(&tracks)),
            band(outer - 1.1, outer + 1., -1., base + 1., -2.6, 5.2),
        ];
        for i in 1..2 * COLS {
            cuts.push(band(
                outer - 0.65,
                outer + 1.,
                base - 2.,
                base + 1.,
                (i * ANGLE - 1) as f64,
                2.,
            ));
        }
        Manifold::batch_difference(&cuts).simplify(0.00001)
    }

    // A 45° face grows inward from the inverted shell, under the groove ceiling.
    fn pins(&self, start: f64, sweep: f64, lift: f64, travel: f64) -> Manifold {
        let (r, z, gap) = (self.radius, self.zero + lift, self.project.gap);
        let tip = r - DEPTH + gap + 0.35;
        let width = HALF - (gap + 0.16) * 2.1 * (26.5 / (r - DEPTH));
        twin(sector(
            &[
                [tip, z - 1.4],
                [r + 1., z - 1.4],
                [r + 1., z + ROOF + 1. + travel],
                [tip, z + ROOF + tip - r + travel],
            ],
            start - width,
            2. * width + sweep,
        ))
    }

    pub fn lid(&self) -> Result<Manifold> {
        let (outer, lo, hi, r) = (
            self.outer,
            self.base + 0.6,
            self.top,
            self.radius + self.project.gap,
        );
        let mut profile = vec![
            [r + 0.45, lo],
            [outer - 0.5, lo],
            [outer, lo + 0.5],
            [outer, hi - 0.65],
            [outer - 0.65, hi],
        ];
        if self.sample() {
            profile.extend([[r + 0.5, hi], [r, hi - 0.5]]);
        } else {
            profile.extend([[0., hi], [0., hi - 2.6], [r, hi - 2.6]]);
        }
        profile.push([r, lo + 0.45]);
        let shell = sector(&profile, 0., 360.).union(&self.pins(0., 0., 0., 0.));
        let mut cuts = vec![
            shell,
            band(outer - 1.1, outer + 1., lo - 1., lo + 4., -2.6, 5.2),
        ];
        if !self.sample() {
            let finish = self.project.finish.as_str();
            let count = match finish {
                "orbit" => 20,
                "solar" => 30,
                _ => {
                    for z in [lo + 7., hi - 6.] {
                        cuts.push(sector(
                            &[
                                [outer - 0.6, z],
                                [outer + 0.6, z - 1.2],
                                [outer + 0.6, z + 2.4],
                                [outer - 0.6, z + 1.2],
                            ],
                            0.,
                            360.,
                        ));
                    }
                    0
                }
            };
            for i in 0..count {
                cuts.push(sector(
                    &[
                        [outer - 0.85, lo + 6.],
                        [outer + 1., lo + 4.15],
                        [outer + 1., hi - 2.15],
                        [outer - 0.85, hi - 4.],
                    ],
                    (i as f64 + 1. / 6.) * 360. / count as f64,
                    240. / count as f64,
                ));
            }
            // Keep the artwork inside the first 0.6 mm of the cap on all sizes.
            let mark = &self.project.initials;
            if !mark.is_empty() {
                cuts.push(crate::geometry::engrave(mark, hi)?);
            }
            if finish == "orbit" {
                for (i, radius) in (5..(outer - 3.) as i32).step_by(5).enumerate() {
                    if !mark.is_empty() && radius < 15 {
                        continue;
                    }
                    for phase in [0., 180.] {
                        cuts.push(band(
                            radius as f64 - 0.7,
                            radius as f64 + 0.7,
                            hi - 0.6,
                            hi + 1.,
                            phase + 39. * i as f64,
                            150.,
                        ));
                    }
                }
            } else if finish == "solar" {
                cuts.push(band(13., 14.2, hi - 0.6, hi + 1., 0., 360.));
                for i in 0..36 {
                    let length = outer - 19. - (i % 3) as f64 * 1.6;
                    cuts.push(
                        Manifold::cube(length, 1.2, 1.6, true)
                            .translate(16. + length / 2., 0., hi + 0.2)
                            .rotate(0., 0., (i * 10) as f64),
                    );
                }
            }
        }
        Ok(Manifold::batch_difference(&cuts).simplify(0.00001))
    }

    pub fn printable_lid(&self) -> Result<Manifold> {
        Ok(self.lid()?.rotate(180., 0., 0.).translate(0., 0., self.top))
    }

    /// Sweep both pins through every legal motion. Probe *every* omitted edge,
    /// including the seam between the mirrored halves, for a positive stop.
    pub fn verify(&self, core: &Manifold) -> Result<Value> {
        core.status()?;
        let rows = self.maze.rows;
        let mut probes = Vec::new();
        for y in 0..rows {
            for x in 0..COLS {
                if self.sample() && !self.maze.path.contains(&[x, y]) {
                    continue;
                }
                for [dx, dy] in [[1, 0], [0, 1]] {
                    probes.push([[x, y], [x + dx, y + dy]]);
                }
            }
        }
        let clear = probes
            .par_iter()
            .map(|&edge| -> Result<usize> {
                let [[x, y], [u, v]] = edge;
                let (angle, z) = ((x * ANGLE) as f64, (y * PITCH) as f64);
                let (sweep, travel) = (((u - x) * ANGLE) as f64, ((v - y) * PITCH) as f64);
                let (pins, allowed) = if self.maze.edges.binary_search(&edge).is_ok() {
                    (self.pins(angle, sweep, z, travel), true)
                } else if v == rows {
                    if x == 0 {
                        (self.pins(0., 0., z, 13.), true)
                    } else {
                        (self.pins(angle, 0., z + 4.5, 0.), false)
                    }
                } else {
                    (
                        self.pins(angle + sweep / 2., 0., z + travel / 2., 0.),
                        false,
                    )
                };
                let overlap = pins.intersection(core);
                overlap.status()?;
                let interference = overlap.volume();
                if allowed {
                    ensure!(
                        interference <= 1e-5,
                        "Pin fouls {edge:?} ({interference} mm³)"
                    );
                } else {
                    ensure!(
                        interference >= 1.,
                        "Insufficient stop at {edge:?} ({interference} mm³)"
                    );
                }
                Ok(usize::from(allowed))
            })
            .sum::<Result<usize>>()?;
        ensure!(
            self.sample() || clear == self.maze.edges.len() + 1,
            "Missing track coverage"
        );
        Ok(json!({"clear_sweeps":clear,"blocked_probes":probes.len()-clear}))
    }
}
