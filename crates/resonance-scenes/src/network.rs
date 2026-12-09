use std::f32::consts::TAU;

use crate::Seed;

const SIDE: usize = 10;
pub const MAX_NODES: usize = 256;
pub const MAX_INSTANCES: usize = MAX_NODES * 7;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Link {
    pub start: [f32; 4],
    pub end: [f32; 4],
}

pub struct Network {
    base: [[f32; 4]; MAX_NODES],
    positions: [[f32; 2]; MAX_NODES],
    cells: [Vec<usize>; SIDE * SIDE],
    draw: Vec<Link>,
}

impl Network {
    pub fn new(seed: u32) -> Self {
        let mut rng = Seed::new(seed);
        let base = std::array::from_fn(|_| {
            let angle = rng.unit() * TAU;
            let radius = 0.23 + rng.unit().sqrt() * 0.76;
            [
                angle.cos() * radius,
                angle.sin() * radius * 0.70,
                rng.unit(),
                rng.unit(),
            ]
        });
        Self {
            base,
            positions: [[0.0; 2]; MAX_NODES],
            cells: std::array::from_fn(|_| Vec::with_capacity(MAX_NODES)),
            draw: Vec::with_capacity(MAX_INSTANCES),
        }
    }

    pub fn update(&mut self, time: f32, radius: f32, count: usize) -> &[Link] {
        let count = count.clamp(1, MAX_NODES);
        let radius = radius.clamp(0.07, 0.25);
        let sq_radius = radius * radius;
        self.draw.clear();
        for cell in &mut self.cells {
            cell.clear();
        }
        for i in 0..count {
            let [x, y, seed, speed] = self.base[i];
            let phase = seed * TAU + time * (0.13 + speed * 0.32);
            let p = [x + phase.sin() * 0.08, y + (phase + 2.0).cos() * 0.065];
            self.positions[i] = p;
            let [x, y] = grid(p);
            self.cells[y * SIDE + x].push(i);
        }
        for i in 0..count {
            let p = self.positions[i];
            let [x, y] = grid(p);
            let mut links = 0;
            'neighbors: for row in y.saturating_sub(1)..=(y + 1).min(SIDE - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(SIDE - 1) {
                    for &neighbor in &self.cells[row * SIDE + col] {
                        if neighbor <= i {
                            continue;
                        }
                        let q = self.positions[neighbor];
                        let dist = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                        if dist > sq_radius {
                            continue;
                        }
                        let seed = self.base[neighbor][2];
                        let strength = 1.0 - dist.sqrt() / radius;
                        self.draw.push(Link {
                            start: [p[0], p[1], 0.0, strength],
                            end: [q[0], q[1], seed, 0.0],
                        });
                        links += 1;
                        if links >= 6 {
                            break 'neighbors;
                        }
                    }
                }
            }
        }
        for i in 0..count {
            let [x, y] = self.positions[i];
            self.draw.push(Link {
                start: [x, y, 1.0, 1.0],
                end: [x, y, self.base[i][2], self.base[i][3]],
            });
        }
        &self.draw
    }
}

fn grid(point: [f32; 2]) -> [usize; 2] {
    point.map(|p| (((p + 1.4) / 0.28).floor() as usize).min(SIDE - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_is_deterministic_and_obeys_radius_and_capacity() {
        let mut network = Network::new(135);
        let a = network.update(1.5, 0.19, 180).to_vec();
        assert_eq!(a, network.update(1.5, 0.19, 180));
        assert!(a.len() <= 180 * 7 && a.len() > 180);
        assert_eq!(a.iter().filter(|link| link.start[2] == 1.0).count(), 180);
        assert!(a.iter().filter(|link| link.start[2] == 0.0).all(|link| {
            (link.start[0] - link.end[0]).hypot(link.start[1] - link.end[1]) <= 0.190001
        }));
    }
}
