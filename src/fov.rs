//! Recursive shadowcasting field of view.

use crate::map::Map;
use macroquad::prelude::{IVec2, ivec2};

/// The eight octant transforms, as (xx, xy, yx, yy).
#[rustfmt::skip]
const OCTANTS: [[i32; 4]; 8] = [
    [1, 0, 0, 1],
    [0, 1, 1, 0],
    [0, -1, 1, 0],
    [-1, 0, 0, 1],
    [-1, 0, 0, -1],
    [0, -1, -1, 0],
    [0, 1, -1, 0],
    [1, 0, 0, -1],
];

/// Recomputes `map.visible` from `origin` and marks newly seen tiles explored.
pub fn compute(map: &mut Map, origin: IVec2, radius: i32) {
    map.visible.fill(false);
    mark(map, origin);
    for [xx, xy, yx, yy] in OCTANTS {
        let t = Transform { xx, xy, yx, yy };
        cast(map, origin, radius, 1, 1.0, 0.0, t);
    }
}

#[derive(Clone, Copy)]
struct Transform {
    xx: i32,
    xy: i32,
    yx: i32,
    yy: i32,
}

fn mark(map: &mut Map, p: IVec2) {
    if map.in_bounds(p) {
        let i = map.idx(p);
        map.visible[i] = true;
        map.explored[i] = true;
    }
}

fn cast(map: &mut Map, o: IVec2, radius: i32, row: i32, mut start: f32, end: f32, t: Transform) {
    if start < end {
        return;
    }
    let mut new_start = 0.0;
    for j in row..=radius {
        let dy = -j;
        let mut dx = -j - 1;
        let mut blocked = false;
        while dx <= 0 {
            dx += 1;
            let p = ivec2(o.x + dx * t.xx + dy * t.xy, o.y + dx * t.yx + dy * t.yy);
            let l_slope = (dx as f32 - 0.5) / (dy as f32 + 0.5);
            let r_slope = (dx as f32 + 0.5) / (dy as f32 - 0.5);
            if start < r_slope {
                continue;
            }
            if end > l_slope {
                break;
            }
            if dx * dx + dy * dy <= radius * radius {
                mark(map, p);
            }
            let opaque = map.tile(p).opaque();
            if blocked {
                if opaque {
                    new_start = r_slope;
                    continue;
                }
                blocked = false;
                start = new_start;
            } else if opaque && j < radius {
                blocked = true;
                cast(map, o, radius, j + 1, start, l_slope, t);
                new_start = r_slope;
            }
        }
        if blocked {
            break;
        }
    }
}
