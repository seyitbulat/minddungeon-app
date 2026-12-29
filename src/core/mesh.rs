use emath::{Pos2, Rect, Vec2, pos2, vec2};
use std::f32::consts::PI;

const CAP_STEPS: usize = 8;

/// Triangulated stroke geometry in canvas coordinates.
pub struct StrokeMesh {
    pub vertices: Vec<Pos2>,
    pub indices: Vec<u32>,
    pub bounds: Rect,
}

/// Computes the stroke width for a base width and normalized pressure `[0, 1]`.
pub fn width_at(base: f32, pressure: f32) -> f32 {
    base * (0.25 + 1.5 * pressure)
}

/// Converts stroke polyline points into a triangle mesh with round joins and end caps.
pub fn stroke_mesh(points: &[[f32; 3]], base: f32) -> StrokeMesh {
    let mut m = StrokeMesh { vertices: vec![], indices: vec![], bounds: Rect::NOTHING };
    let at = |i: usize| pos2(points[i][0], points[i][1]);
    let radius = |i: usize| width_at(base, points[i][2]) / 2.0;
    if points.is_empty() {
        return m;
    }
    if points.len() == 1 {
        fan(&mut m, at(0), radius(0), 0.0, 2.0 * PI, CAP_STEPS * 2);
    } else {
        let dir = |i: usize| (at(i + 1) - at(i)).normalized();
        let last = points.len() - 1;
        for i in 0..=last {
            let before = if i > 0 { dir(i - 1) } else { dir(0) };
            let after = if i < last { dir(i) } else { dir(last - 1) };
            let sum = before + after;
            // On a near U-turn the average direction is meaningless: use a round join.
            let sharp = before.dot(after) < 0.2;
            let along = if sharp { after } else { sum.normalized() };
            let side = vec2(-along.y, along.x) * radius(i);
            if sharp {
                // Close the previous part along its own direction, add a disc, start a new part.
                let s = vec2(-before.y, before.x) * radius(i);
                ribbon(&mut m, at(i), s, i > 0);
                fan(&mut m, at(i), radius(i), 0.0, 2.0 * PI, CAP_STEPS * 2);
                ribbon(&mut m, at(i), side, false);
            } else {
                ribbon(&mut m, at(i), side, i > 0);
            }
        }
        let (d0, d1) = (dir(0), dir(last - 1));
        fan(&mut m, at(0), radius(0), (-d0).angle() - PI / 2.0, PI, CAP_STEPS);
        fan(&mut m, at(last), radius(last), d1.angle() - PI / 2.0, PI, CAP_STEPS);
    }
    for v in &m.vertices {
        m.bounds.extend_with(*v);
    }
    m
}

/// Adds two vertices to the ribbon. `join` connects them to the previous `ribbon` call.
fn ribbon(m: &mut StrokeMesh, p: Pos2, side: Vec2, join: bool) {
    let n = m.vertices.len() as u32;
    m.vertices.push(p + side);
    m.vertices.push(p - side);
    if join {
        m.indices.extend([n - 2, n - 1, n, n, n - 1, n + 1]);
    }
}

fn fan(m: &mut StrokeMesh, c: Pos2, r: f32, start: f32, sweep: f32, steps: usize) {
    let n = m.vertices.len() as u32;
    m.vertices.push(c);
    for k in 0..=steps {
        let a = start + sweep * k as f32 / steps as f32;
        m.vertices.push(c + Vec2::angled(a) * r);
    }
    for k in 0..steps as u32 {
        m.indices.extend([n, n + 1 + k, n + 2 + k]);
    }
}

/// Tests whether `pos` falls within `radius` plus half the stroke width of any segment.
pub fn stroke_hit(points: &[[f32; 3]], base: f32, pos: Pos2, radius: f32) -> bool {
    if points.is_empty() {
        return false;
    }
    if points.len() == 1 {
        let p = points[0];
        return pos.distance(pos2(p[0], p[1])) <= width_at(base, p[2]) * 0.5 + radius;
    }
    for w in points.windows(2) {
        let a = pos2(w[0][0], w[0][1]);
        let b = pos2(w[1][0], w[1][1]);
        let ab = b - a;
        let len2 = ab.length_sq();
        let t = if len2 == 0.0 { 0.0 } else { ((pos - a).dot(ab) / len2).clamp(0.0, 1.0) };
        let closest = a + ab * t;
        let pressure = w[0][2] + (w[1][2] - w[0][2]) * t;
        if pos.distance(closest) <= width_at(base, pressure) * 0.5 + radius {
            return true;
        }
    }
    false
}
