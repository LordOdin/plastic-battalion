use crate::{EDGE, MapSize, ONE, Obstacle, unit};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const CELL: i32 = 2 * ONE;
const CLEARANCE: i32 = ONE + ONE / 2;
const WALL: u32 = u32::MAX;

pub struct Ground {
    pub(crate) size: MapSize,
    state: Vec<u8>,
    pub(crate) danger: Vec<u8>,
}

pub struct Field {
    size: MapSize,
    pub goal: [i32; 2],
    steer: Vec<[i16; 2]>,
}

fn cell(size: MapSize, p: [i32; 2]) -> usize {
    let x = ((p[0] + size.x() * ONE) / CELL).clamp(0, size.x() - 1);
    let z = ((p[1] + size.z() * ONE) / CELL).clamp(0, size.z() - 1);
    (x + z * size.x()) as usize
}

fn middle(size: MapSize, x: i32, z: i32) -> [i32; 2] {
    [x * CELL + CELL / 2 - size.x() * ONE, z * CELL + CELL / 2 - size.z() * ONE]
}

impl Ground {
    pub fn new(obstacles: &[Obstacle], size: MapSize) -> Ground {
        let mut state = vec![0u8; size.cells()];
        for z in 0..size.z() {
            for x in 0..size.x() {
                let p = middle(size, x, z);
                let off = p[0].abs() > size.x() * ONE - EDGE || p[1].abs() > size.z() * ONE - EDGE;
                let blocked = off || obstacles.iter().any(|o| o.covers(p[0], p[1], CLEARANCE));
                let close = obstacles.iter().any(|o| o.covers(p[0], p[1], CLEARANCE + 3 * CELL));
                state[(x + z * size.x()) as usize] = if blocked { 2 } else { close as u8 };
            }
        }
        Ground { size, state, danger: Vec::new() }
    }

    pub fn open(&self, p: [i32; 2]) -> bool {
        let size = self.size;
        p[0].abs() <= size.x() * ONE - EDGE && p[1].abs() <= size.z() * ONE - EDGE && self.state[cell(size, p)] != 2
    }

    // Follow the route around bends, but spread across a local cross-section
    // of the path. Narrow gaps automatically compress the group. Never steer
    // through the scenery to reach an offset on the other side of a corner.
    pub fn swarm_direction(&self, p: [i32; 2], [x,z]: [i32; 2], lane: i32) -> [i32; 2] {
        let ahead = [p[0] + 7*x, p[1] + 7*z];
        if !self.sees(p, ahead) { return [x,z]; }
        let edge = |side: i32| {
            let mut width = 0;
            for step in 1..=10 {
                let d = side * step * 2;
                if !self.open([ahead[0] - z*d, ahead[1] + x*d]) { break; }
                width = step * 2;
            }
            width
        };
        let (left,right) = (edge(-1),edge(1));
        let offset = ((right - left) * 100 + lane * (right + left)).clamp(-1200,1200);
        let target = [ahead[0] - z*offset/200, ahead[1] + x*offset/200];
        if !self.sees(p, target) { return [x,z]; }
        unit((target[0]-p[0]) as i64, (target[1]-p[1]) as i64)
    }

    pub fn sees(&self, a: [i32; 2], b: [i32; 2]) -> bool {
        self.clear_line(a,b,false)
    }

    pub fn direct_route(&self, a: [i32; 2], b: [i32; 2]) -> bool {
        self.clear_line(a,b,!self.danger.is_empty())
    }

    fn clear_line(&self, a: [i32; 2], b: [i32; 2], avoid: bool) -> bool {
        let (dx, dz) = ((b[0] - a[0]) as i64, (b[1] - a[1]) as i64);
        let steps = (dx.abs().max(dz.abs()) * 2 / CELL as i64 + 1) as i32;
        let step = [(dx * 256 / steps as i64) as i32, (dz * 256 / steps as i64) as i32];
        (1..=steps).all(|i| {
            let at = cell(self.size, [a[0] + step[0] * i / 256, a[1] + step[1] * i / 256]);
            self.state[at] != 2 && (!avoid || self.danger[at] == 0)
        })
    }
}

impl Field {
    pub fn new(ground: &Ground, goal: [i32; 2]) -> Field {
        let state = &ground.state;
        let size = ground.size;
        let mut cost = vec![WALL; state.len()];
        let mut heap = BinaryHeap::new();
        cost[cell(size, goal)] = 0;
        heap.push(Reverse((0u32, cell(size, goal) as u32)));
        while let Some(Reverse((c, at))) = heap.pop() {
            if c > cost[at as usize] {
                continue;
            }
            let (x, z) = (at as i32 % size.x(), at as i32 / size.x());
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= size.x() || nz >= size.z() {
                    continue;
                }
                let next = (nx + nz * size.x()) as usize;
                let corner = dx != 0 && dz != 0;
                if state[next] == 2 || (corner && (state[(nx + z * size.x()) as usize] == 2 || state[(x + nz * size.x()) as usize] == 2)) {
                    continue;
                }
                let extra = ground.danger.get(next).copied().unwrap_or(0) as u32;
                let total = c + if corner { 14 } else { 10 } + state[next] as u32 * 4 + extra;
                if total < cost[next] {
                    cost[next] = total;
                    heap.push(Reverse((total, next as u32)));
                }
            }
        }
        let mut steer = vec![[0i16; 2]; state.len()];
        for z in 0..size.z() {
            for x in 0..size.x() {
                let at = (x + z * size.x()) as usize;
                let mut pull = [0i64; 2];
                let mut best = cost[at];
                let mut lowest = [0i32; 2];
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= size.x() || nz >= size.z() {
                        continue;
                    }
                    let c = cost[(nx + nz * size.x()) as usize];
                    if c == WALL {
                        continue;
                    }
                    if c < best {
                        best = c;
                        lowest = [dx, dz];
                    }
                    if cost[at] != WALL {
                        let gain = cost[at] as i64 - c as i64;
                        pull[0] += dx as i64 * gain;
                        pull[1] += dz as i64 * gain;
                    }
                }
                let smooth = unit(pull[0], pull[1]);
                let sharp = unit(lowest[0] as i64, lowest[1] as i64);
                let blend = if state[at] == 0 { smooth } else { unit((smooth[0] + sharp[0] * 2) as i64, (smooth[1] + sharp[1] * 2) as i64) };
                steer[at] = blend.map(|v| v as i16);
            }
        }
        Field { size, goal, steer }
    }

    pub fn direction(&self, p: [i32; 2]) -> [i32; 2] {
        self.steer[cell(self.size, p)].map(|v| v as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn danger_affects_routing_without_blocking_vision() {
        let mut ground = Ground::new(&[], MapSize::Standard);
        let start = [-23 * ONE, ONE];
        let end = [23 * ONE, ONE];
        let direct = Field::new(&ground, end).direction(start);
        ground.danger = vec![0; ground.state.len()];
        for x in -10..10 {
            for z in -5..=5 {
                ground.danger[cell(ground.size, [x * ONE, z * ONE])] = 60;
            }
        }
        assert!(ground.open([0, 0]));
        assert!(ground.sees(start, end));
        assert!(!ground.direct_route(start, end));
        assert_ne!(Field::new(&ground, end).direction(start), direct);
    }
}
