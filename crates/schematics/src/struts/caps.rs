use crate::mesh::{
    self, cross, dot, is_same_place, is_within, minus, ring_normal, unit, Corner, EPSILON,
};

const WELD: f32 = 0.01;
const ALONG: f32 = 0.999;
const ACROSS: f32 = 0.01;

#[derive(Default)]
pub(crate) struct Caps {
    edges: Vec<[[f32; 3]; 2]>,
}

struct Edge {
    start: usize,
    end: usize,
    used: bool,
}

impl Caps {
    pub(crate) fn add(&mut self, edges: &[[[f32; 3]; 2]]) {
        self.edges.extend(
            edges
                .iter()
                .filter(|[start, end]| !is_same_place(*start, *end)),
        );
    }

    pub(crate) fn close(self, plane_normal: [f32; 3], out: &mut Vec<f32>) {
        if self.edges.is_empty() || dot(plane_normal, plane_normal) <= EPSILON {
            return;
        }
        let normal = unit(plane_normal);
        let mut points: Vec<[f32; 3]> = Vec::new();
        let mut index_of = |point: [f32; 3]| {
            points
                .iter()
                .position(|known| is_within(*known, point, WELD))
                .unwrap_or_else(|| {
                    points.push(point);
                    points.len() - 1
                })
        };
        let mut edges: Vec<Edge> = Vec::with_capacity(self.edges.len());
        for [start, end] in self.edges {
            let (start, end) = (index_of(start), index_of(end));
            if start != end {
                edges.push(Edge {
                    start,
                    end,
                    used: false,
                });
            }
        }
        while let Some(first) = edges.iter().position(|edge| !edge.used) {
            edges[first].used = true;
            let mut ring = vec![edges[first].start, edges[first].end];
            let mut current = edges[first].end;
            let mut closed = false;
            for _ in 0..=edges.len() {
                if current == ring[0] {
                    closed = true;
                    break;
                }
                let next = edges
                    .iter()
                    .position(|edge| !edge.used && (edge.start == current || edge.end == current));
                let Some(next) = next else {
                    closed = joined_across(&mut ring, &mut edges, &points, current);
                    break;
                };
                edges[next].used = true;
                current = if edges[next].start == current {
                    edges[next].end
                } else {
                    edges[next].start
                };
                ring.push(current);
            }
            if closed && ring.len() > 2 {
                ring.pop();
                fill(&ring, &points, normal, out);
            }
        }
    }
}

// The mod's `GirderCapAccumulator` step by step, its quirks and tolerances included: tidied up, a cut no longer closes where the game closes it.
fn joined_across(
    ring: &mut Vec<usize>,
    edges: &mut [Edge],
    points: &[[f32; 3]],
    current: usize,
) -> bool {
    let before = ring[ring.len() - 2];
    let last = ring[ring.len() - 1];
    let heading = unit(minus(points[last], points[before]));
    let mut joined = false;
    for edge in edges.iter_mut() {
        if edge.used || edge.start == current || edge.end == current {
            continue;
        }
        let along = unit(minus(points[edge.end], points[edge.start]));
        if dot(heading, along).abs() <= ALONG {
            continue;
        }
        let pairs = [(last, before), (ring[0], ring[1])];
        for (to_start, to_end) in pairs {
            let start = unit(minus(points[edge.start], points[to_start]));
            let end = unit(minus(points[edge.end], points[to_end]));
            if dot(start, end) < ACROSS {
                edge.used = true;
                ring.extend([edge.end, edge.start, edge.end]);
                joined = true;
            }
        }
    }
    joined
}

fn fill(ring: &[usize], points: &[[f32; 3]], normal: [f32; 3], out: &mut Vec<f32>) {
    let mut up = cross([0.0, 1.0, 0.0], normal);
    if dot(up, up) <= EPSILON {
        up = [1.0, 0.0, 0.0];
    }
    let up = unit(up);
    let right = unit(cross(normal, up));
    let mut middle = [0.0f32; 3];
    for index in ring {
        for (sum, part) in middle.iter_mut().zip(points[*index]) {
            *sum += part;
        }
    }
    let middle = middle.map(|sum| sum * (1.0 / ring.len() as f32));
    let across =
        |point: [f32; 3], axis: [f32; 3]| 0.5 + dot(minus(point, middle), axis).clamp(-0.5, 0.5);
    let mut corners: Vec<Corner> = Vec::with_capacity(ring.len());
    for index in ring {
        let at = points[*index];
        if corners
            .last()
            .is_none_or(|last| !is_same_place(last.at, at))
        {
            corners.push(Corner {
                at,
                uv: [across(at, right), across(at, up)],
            });
        }
    }
    if corners.len() >= 2 && is_same_place(corners[0].at, corners[corners.len() - 1].at) {
        corners.pop();
    }
    if corners.len() < 3 {
        return;
    }
    let facing = normal.map(|part| -part);
    let places: Vec<[f32; 3]> = corners.iter().map(|corner| corner.at).collect();
    let wound = ring_normal(&places);
    if dot(wound, wound) > EPSILON && dot(wound, facing) < 0.0 {
        corners.reverse();
    }
    mesh::fan(&corners, out);
}
