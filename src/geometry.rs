use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

fn mesh_from_triangles(tris: &[[Vec3; 3]]) -> Mesh {
    let mut positions = Vec::<[f32; 3]>::with_capacity(tris.len() * 3);
    let mut normals = Vec::<[f32; 3]>::with_capacity(tris.len() * 3);
    let mut colors = Vec::<[f32; 4]>::with_capacity(tris.len() * 3);
    let mut uvs = Vec::<[f32; 2]>::with_capacity(tris.len() * 3);
    for tri in tris {
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
        for p in tri {
            positions.push(p.to_array());
            normals.push(n.to_array());
            uvs.push([p.x * 0.5 + 0.5, p.y * 0.5 + 0.5]);
            // Procedural mineral grain, warm edge wear, and cheap baked occlusion.
            // These vertex colors keep the rock detail texture-free and low bandwidth.
            let grain = ((p.x * 8.1 + p.y * 5.7 + p.z * 4.3).sin()
                * (p.x * 3.2 - p.y * 6.4 + p.z * 2.9).cos())
                * 0.055;
            let edge =
                ((p.x.abs().max(p.y.abs()).max(p.z.abs()) - 0.72) / 0.28).clamp(0.0, 1.0) * 0.12;
            let occlusion = 0.84 + n.y.max(0.0) * 0.12 - (-n.y).max(0.0) * 0.10;
            let shade = (occlusion + grain + edge).clamp(0.68, 1.12);
            colors.push([shade, shade * 0.98, shade * 0.91, 1.0]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}

// Weld seams before calculating normals. Shared indices also reduce the
// vertex work on repeated reef and coral instances.
fn organic(tris: &[[Vec3; 3]]) -> Mesh {
    let mut map = std::collections::HashMap::new();
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::with_capacity(tris.len() * 3);
    for &p in tris.iter().flatten() {
        let key = (p * 10000.).round().as_ivec3();
        indices.push(*map.entry(key).or_insert_with(|| {
            let i = positions.len() as u32;
            positions.push(p.to_array());
            let light = 0.81 + 0.17 * p.y.clamp(-1., 1.) + 0.045 * (p.x * 11. + p.z * 6.).sin();
            colors.push([light, light, light, 1.]);
            i
        }));
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

// Catmull-Rom interpolation preserves the hand-shaped profile at each rib.
fn interpolate(sections: &[[f32; 5]]) -> Vec<[f32; 5]> {
    let mut smooth = Vec::new();
    let last = sections.len() - 1;
    for i in 0..last {
        let [a, b, c, d] = [
            sections[i.saturating_sub(1)],
            sections[i],
            sections[i + 1],
            sections[(i + 2).min(last)],
        ];
        for t in [0., 1. / 3., 2. / 3.] {
            smooth.push(std::array::from_fn(|j| {
                let m = (c[j] - a[j]) * 0.5;
                let n = (d[j] - b[j]) * 0.5;
                let delta = c[j] - b[j];
                b[j] + t * (m + t * (3. * delta - 2. * m - n + t * (m + n - 2. * delta)))
            }));
        }
    }
    smooth.push(sections[last]);
    smooth
}

/// Loft the body, paired fins and flukes from cross sections in a common
/// design grid. Each section is a real ellipse with its own depth and sweep.
pub fn dolphin_body() -> Mesh {
    use bevy::mesh::Indices;
    let mut positions = vec![];
    let mut normals = vec![];
    let mut colors = vec![];
    let mut indices = vec![];
    let mut loft = |sections: &[[f32; 5]], body: bool, shade: f32| {
        let sections = interpolate(sections);
        let sides = if body { 32 } else { 12 };
        let first = positions.len() as u32;
        for (i, &[x, y, rx, rz, z]) in sections.iter().enumerate() {
            for j in 0..sides {
                let a = std::f32::consts::TAU * j as f32 / sides as f32;
                let (s, c) = a.sin_cos();
                let (px, py) = if body {
                    (x, y + rx * s)
                } else {
                    (x + rx * s, y)
                };
                let point = Vec3::new(px, py, z + rz * c) / 64.;
                positions.push(point.to_array());
                let n = if body {
                    Vec3::new(0., s, c)
                } else {
                    Vec3::new(s, 0., c)
                };
                normals.push(n.to_array());
                let dark = Vec3::new(0.19, 0.32, 0.43);
                let mut rgb = dark + Vec3::splat(0.16 + 0.16 * s);
                if body {
                    let base = 0.41 + 0.59 * ((x + 115.) / 144.).clamp(0., 1.);
                    let flank = ((s + 0.18) * 4.0).powi(2);
                    let highlight =
                        1. / (1. + ((s - 0.68) * 6.).powi(2) + ((x - 49.) / 37.).powi(2));
                    rgb = (Vec3::new(0.30, 0.42, 0.53)
                        + Vec3::splat(
                            0.145 * s - 0.082 / (1. + flank)
                                + 0.235 * highlight
                                + 0.009 * (x * 12.7 + s * 47.).sin()
                                + 0.05 * (0.5 + 0.5 * (x * 0.28 + s * 23.).cos()) * highlight,
                        ))
                        * base;
                    let belly = ((-s - 0.39 + 0.13 * (x * 0.047).sin()) * 4.6).clamp(0., 1.);
                    rgb = rgb.lerp(Vec3::new(0.57, 0.71, 0.79) * base, belly * 0.86);
                    if x >= 106. && s.abs() < 0.08 {
                        rgb = Vec3::new(0.038, 0.084, 0.13);
                    }
                    if x >= 112. && s < -0.08 {
                        rgb = rgb.lerp(
                            Vec3::new(0.60, 0.71, 0.74),
                            ((x - 111.) / 14.).clamp(0., 1.),
                        );
                    }
                    rgb += Vec3::splat(0.235 * s.max(0.).powi(16));
                    rgb *= 1. - 0.34 * (-s).max(0.).powi(12);
                } else {
                    rgb += Vec3::splat(0.1 * c.abs() - 0.21 * s.abs().powi(6));
                }
                let linear = (rgb * shade).clamp(Vec3::ZERO, Vec3::ONE);
                colors.push((linear * linear).extend(1.).to_array());
                if i > 0 {
                    let p = first + (i as u32 - 1) * sides + j;
                    let q = first + (i as u32 - 1) * sides + (j + 1) % sides;
                    indices.extend([p, p + sides, q, q, p + sides, q + sides]);
                }
            }
        }
    };
    loft(
        &[
            [-124., -70., 1., 1., 0.],
            [-116., -65., 5., 5., 0.],
            [-108., -58., 8., 7., 0.],
            [-98., -50., 11., 9., 0.],
            [-82., -39., 15., 12., 0.],
            [-61., -26., 20., 16., 0.],
            [-38., -15., 25., 20., 0.],
            [-18., -7., 29., 24., 0.],
            [4., -3., 31., 27., 0.],
            [26., 0., 31., 28., 0.],
            [43., 2., 30., 27., 0.],
            [60., 3., 28., 26., 0.],
            [75., 4., 25., 24., 0.],
            [89., 4., 22., 21., 0.],
            [99., 4., 19., 18., 0.],
            [107., 3., 17., 16., 0.],
            [114., 1., 14., 13., 0.],
            [119., -1., 11.8, 11., 0.],
            [124., -3., 7.8, 10., 0.],
            [128., -3.9, 6.5, 9., 0.],
            [136., -5., 5., 7., 0.],
            [141., -5., 4., 5., 0.],
            [144., -5., 2., 3., 0.],
            [145., -5., 0., 0., 0.],
        ],
        true,
        1.,
    );
    loft(
        &[
            [-3., 13., 32., 10., 0.],
            [0., 24., 23., 7., 0.],
            [-1., 32., 16., 5., 0.],
            [-9., 38., 12., 4., 0.],
            [-15., 43., 9., 3., 0.],
            [-21., 46., 6., 2., 0.],
            [-26., 46., 0., 0., 0.],
        ],
        false,
        0.91,
    );
    for side in [-1., 1.] {
        let dx = if side > 0. { 0. } else { 25. };
        loft(
            &[
                [55. + dx, -9., 11., 5., side * 19.],
                [51. + dx, -17., 13., 5., side * 23.],
                [45. + dx, -26., 12., 4., side * 28.],
                [39. + dx, -34., 10., 3., side * 32.],
                [31. + dx, -40., 7., 2., side * 35.],
                [
                    22. + dx,
                    if side > 0. { -43. } else { -50. },
                    0.,
                    0.,
                    side * 34.,
                ],
            ],
            false,
            if side > 0. { 0.9 } else { 0.5 },
        );
    }
    loft(
        &[
            [-109., -59., 4., 3., 0.],
            [-116., -65., 10., 5., 3.],
            [-126., -71., 16., 5., 11.],
            [-137., -78., 11., 4., 21.],
            [-151., -86., 5., 2., 30.],
            [-158., -91., 0., 0., 35.],
        ],
        false,
        0.59,
    );
    loft(
        &[
            [-111., -60., 6., 4., 0.],
            [-113., -69., 10., 5., -9.],
            [-113., -76., 8., 4., -19.],
            [-118., -83., 5., 2., -30.],
            [-128., -89., 0., 0., -36.],
        ],
        false,
        0.40,
    );
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
pub fn tapered_fin(points: &[(f32, f32)], thickness: f32) -> Mesh {
    let mut tris = Vec::new();
    let front: Vec<Vec3> = points
        .iter()
        .map(|(x, y)| Vec3::new(*x, *y, thickness * 0.5))
        .collect();
    let back: Vec<Vec3> = points
        .iter()
        .map(|(x, y)| Vec3::new(*x, *y, -thickness * 0.5))
        .collect();
    for i in 1..points.len() - 1 {
        tris.push([front[0], front[i], front[i + 1]]);
        tris.push([back[0], back[i + 1], back[i]]);
    }
    for i in 0..points.len() {
        let j = (i + 1) % points.len();
        tris.push([front[i], back[i], front[j]]);
        tris.push([front[j], back[i], back[j]]);
    }
    mesh_from_triangles(&tris)
}

// Identical positions on adjacent faces keep the displaced hull watertight.
pub fn reef_rock(seed: f32) -> Mesh {
    let mut tris = Vec::new();
    for (normal, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y),
    ] {
        let point = |i: i32, j: i32| {
            let q = normal + u * (i as f32 * 0.25 - 1.) + v * (j as f32 * 0.25 - 1.);
            let rough = (q.dot(Vec3::new(7.2, 4.3, 2.8)) + seed).sin();
            let ridge = (q.dot(Vec3::new(3.1, 2.2, 4.9)) - seed).cos().abs();
            let inner = q.clamp(Vec3::splat(-0.39), Vec3::splat(0.39));
            inner
                + (q - inner).normalize()
                    * (0.57
                        + 0.052 * rough
                        + 0.066 * ridge
                        + 0.03 * (q.y * 9. + q.z * 2. + seed).sin())
        };
        for i in 0..8 {
            for j in 0..8 {
                let [a, b, c, d] = [
                    point(i, j),
                    point(i + 1, j),
                    point(i, j + 1),
                    point(i + 1, j + 1),
                ];
                tris.extend([[a, b, c], [b, d, c]]);
            }
        }
    }
    organic(&tris)
}

// Stepped bevels around a stone block. A wider upper edge forms a voussoir.
pub fn masonry(taper: f32) -> Mesh {
    let mut tris = vec![];
    let outline = [
        (-0.86, -1.),
        (0.84, -1.),
        (1., -0.84),
        (1., 0.88),
        (0.9, 1.),
        (-0.82, 1.),
        (-1., 0.78),
        (-1., -0.86),
    ];
    let point = |i: usize, scale: f32, z: f32| {
        let (x, y) = outline[i % 8];
        Vec3::new(x * scale * (1. + taper * y), y * scale, z)
    };
    for i in 0..8 {
        for (a, b, z, w) in [
            (0.89, 1., -1., -0.8),
            (1., 1., -0.8, 0.8),
            (1., 0.89, 0.8, 1.),
        ] {
            let [p, q, r, s] = [
                point(i, a, z),
                point(i + 1, a, z),
                point(i, b, w),
                point(i + 1, b, w),
            ];
            tris.extend([[p, q, r], [q, s, r]]);
        }
        tris.push([Vec3::Z, point(i, 0.89, 1.), point(i + 1, 0.89, 1.)]);
        tris.push([Vec3::NEG_Z, point(i + 1, 0.89, -1.), point(i, 0.89, -1.)]);
    }
    mesh_from_triangles(&tris)
}

pub fn carving(index: usize) -> Mesh {
    let paths: &[&[(f32, f32)]] = &[
        &[
            (-3., -3.),
            (-3., 3.),
            (3., 3.),
            (3., -3.),
            (0., -3.),
            (0., 0.),
            (1., 0.),
        ],
        &[
            (-3., 3.),
            (-3., 0.),
            (3., 0.),
            (3., -3.),
            (-2., -3.),
            (-2., -2.),
        ],
        &[
            (-3., -2.),
            (3., -2.),
            (3., 3.),
            (-3., 3.),
            (-3., 0.),
            (1., 0.),
        ],
        &[(-3., 3.), (2., 3.), (2., -1.), (-1., -1.), (-1., 1.)],
        &[(-3., -3.), (0., -3.), (0., 3.), (3., 3.), (3., -3.)],
    ];
    let mut tris = vec![];
    for line in paths[index % paths.len()].windows(2) {
        let a = Vec2::from(line[0]);
        let b = Vec2::from(line[1]);
        let dir = (b - a).normalize() * 0.34;
        let n = dir.perp();
        let [p, q, r, s] =
            [a - dir - n, b + dir - n, b + dir + n, a - dir + n].map(|p| (p / 3.).extend(0.));
        tris.extend([[p, q, r], [p, r, s]]);
    }
    mesh_from_triangles(&tris)
}

pub fn fluted_pillar(radius: f32, height: f32, segments: usize) -> Mesh {
    let rings = [
        (0.0, 1.24),
        (0.12, 1.24),
        (0.25, 0.90),
        (0.78, 0.90),
        (0.91, 1.20),
        (1.0, 1.20),
    ];
    let mut tris = Vec::new();
    for r in 0..rings.len() - 1 {
        for i in 0..segments {
            let a = i as f32 / segments as f32 * std::f32::consts::TAU;
            let b = (i + 1) as f32 / segments as f32 * std::f32::consts::TAU;
            let flute = 1.0 + 0.045 * (a * 8.0).cos();
            let flute2 = 1.0 + 0.045 * (b * 8.0).cos();
            let p0 = Vec3::new(
                a.cos() * radius * rings[r].1 * flute,
                rings[r].0 * height,
                a.sin() * radius * rings[r].1 * flute,
            );
            let p1 = Vec3::new(
                b.cos() * radius * rings[r].1 * flute2,
                rings[r].0 * height,
                b.sin() * radius * rings[r].1 * flute2,
            );
            let p2 = Vec3::new(
                a.cos() * radius * rings[r + 1].1 * flute,
                rings[r + 1].0 * height,
                a.sin() * radius * rings[r + 1].1 * flute,
            );
            let p3 = Vec3::new(
                b.cos() * radius * rings[r + 1].1 * flute2,
                rings[r + 1].0 * height,
                b.sin() * radius * rings[r + 1].1 * flute2,
            );
            tris.push([p0, p2, p1]);
            tris.push([p1, p2, p3]);
        }
    }
    mesh_from_triangles(&tris)
}

pub fn diamond_fish() -> Mesh {
    let pts = [(-0.42, 0.0), (0.0, 0.19), (0.42, 0.0), (0.0, -0.19)];
    let mut tris = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        tris.push([
            Vec3::new(0.0, 0.0, 0.10),
            Vec3::new(pts[i].0, pts[i].1, 0.0),
            Vec3::new(pts[j].0, pts[j].1, 0.0),
        ]);
        tris.push([
            Vec3::new(0.0, 0.0, -0.10),
            Vec3::new(pts[j].0, pts[j].1, 0.0),
            Vec3::new(pts[i].0, pts[i].1, 0.0),
        ]);
    }
    mesh_from_triangles(&tris)
}

pub fn octahedron(radius: f32) -> Mesh {
    let top = Vec3::Y * radius;
    let bottom = Vec3::NEG_Y * radius;
    let ring = [
        Vec3::X * radius,
        Vec3::Z * radius,
        Vec3::NEG_X * radius,
        Vec3::NEG_Z * radius,
    ];
    let mut tris = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        tris.push([top, ring[j], ring[i]]);
        tris.push([bottom, ring[i], ring[j]]);
    }
    mesh_from_triangles(&tris)
}

fn shoot(tris: &mut Vec<[Vec3; 3]>, start: Vec3, end: Vec3, r: f32, tip: f32) {
    let axis = (end - start).normalize();
    let u = axis.cross(Vec3::Z).normalize();
    let v = axis.cross(u);
    let radial = |i: usize| {
        let a = i as f32 * std::f32::consts::TAU / 6.;
        u * a.cos() + v * a.sin()
    };
    for i in 0..6 {
        let a = radial(i);
        let b = radial(i + 1);
        let p = start + a * r;
        let q = start + b * r;
        let l = end + a * tip;
        let m = end + b * tip;
        let cap = end + axis * tip * 0.68;
        let [e, f] = [a, b].map(|n| cap + n * tip * 0.72);
        tris.extend([
            [p, q, l],
            [q, m, l],
            [l, m, e],
            [m, f, e],
            [e, f, end + axis * tip],
        ]);
    }
}

pub fn coral_cluster() -> Mesh {
    let mut tris = vec![];
    for i in 0..23 {
        let a = i as f32 * 2.4;
        let f = (i as f32 / 23.).sqrt();
        let d = Vec3::new(a.cos() * f, 1. - f * f * 0.78, a.sin() * f);
        let end = d * (0.72 + 0.11 * (i as f32 * 4.3).sin());
        let base = d * 0.12;
        let joint = end * 0.55 + Vec3::new(0.055 * a.cos(), -0.06, 0.);
        shoot(&mut tris, base, joint, 0.057, 0.068);
        shoot(&mut tris, joint, end, 0.066, 0.046);
    }
    organic(&tris)
}

// A mound of overlapping rounded lobes, shared by the ochre colonies.
pub fn brain_coral() -> Mesh {
    let mut tris = vec![];
    for i in 0..28 {
        let a = i as f32 * 2.4;
        let f = (i as f32 / 28.).sqrt();
        let center = Vec3::new(
            0.58 * f * a.cos(),
            0.4 * (1. - f * f).sqrt(),
            0.58 * f * a.sin(),
        );
        let radius = 0.16 + 0.035 * (a * 4.4).sin();
        let point = |j: usize, k: usize| {
            let lon = j as f32 * std::f32::consts::TAU / 7.;
            let lat = k as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
            center + Vec3::new(lon.cos() * lat.cos(), lat.sin(), lon.sin() * lat.cos()) * radius
        };
        for j in 0..7 {
            for k in 0..4 {
                let [a, b, c, d] = [
                    point(j, k),
                    point(j + 1, k),
                    point(j, k + 1),
                    point(j + 1, k + 1),
                ];
                tris.extend([[a, c, b], [b, c, d]]);
            }
        }
    }
    organic(&tris)
}

pub fn branch_coral() -> Mesh {
    let mut tris = vec![];
    for i in -3..=3 {
        let u = i as f32 / 3.;
        let mut p = Vec3::new(0., -0.075, 0.);
        for k in 0..5 {
            let t = (k + 1) as f32 / 5.;
            let a = u * 13. + k as f32 * 1.72;
            let q = Vec3::new(
                u * (t * 1.1 - t * t * 0.53) + 0.042 * a.sin(),
                t * (1.12 - u * u * 0.34),
                0.11 * a.cos(),
            );
            let r = 0.049 - 0.027 * t;
            shoot(&mut tris, p, q, r + 0.012, r);
            if k >= 2 {
                let side = if (i + k) % 2 == 0 { 1. } else { -1. };
                let fork = p + Vec3::new(0.11 * side, 0.092, 0.05 * a.sin());
                shoot(&mut tris, p, fork, r * 0.77, 0.023);
                shoot(
                    &mut tris,
                    fork,
                    fork + Vec3::new(side * 0.03, 0.083, 0.),
                    0.024,
                    0.017,
                );
            }
            p = q;
        }
    }
    organic(&tris)
}

pub fn kelp_blade(height: f32, width: f32, bend: f32) -> Mesh {
    let mut tris = vec![];
    let stem = |u: f32| Vec3::new(bend * u * u + 0.12 * (u * 8.).sin(), height * u, 0.);
    for j in 0..14 {
        let u = j as f32 / 14.;
        let start = stem(u);
        shoot(&mut tris, start, stem(u + 1. / 14.), 0.034, 0.028);
        let side = if j % 2 == 0 { 1. } else { -1. };
        let l = 1. - 0.46 * u;
        let leaf = |t: f32, edge: f32| {
            let w = width * (t * std::f32::consts::PI).sin() * edge;
            start
                + Vec3::new(
                    side * (0.59 * t + 0.09 * (t * 4.).sin()) + w,
                    0.78 * t * t - w * side,
                    0.18 * (t * 4. + j as f32).sin() * t - w.abs(),
                ) * l
        };
        for k in 0..6 {
            let a = k as f32 / 6.;
            let b = (k + 1) as f32 / 6.;
            for (left, right) in [(-1., 0.), (0., 1.)] {
                let [p, q, r, s] = [leaf(a, left), leaf(a, right), leaf(b, left), leaf(b, right)];
                tris.extend([[p, q, r], [q, s, r]]);
            }
        }
    }
    mesh_from_triangles(&tris)
}

pub fn medusa() -> Mesh {
    let mut faces = vec![];
    let point = |i: usize, j: usize| {
        let a = i as f32 * std::f32::consts::TAU / 48.;
        let b = j as f32 * 1.58 / 10.;
        let r = b.cos() * (1.14 + 0.055 * (a * 12.).cos());
        Vec3::new(
            a.cos() * r,
            0.16 + b.sin() * 0.99 + 0.09 * r * (a * 6.).cos(),
            a.sin() * r * 0.79,
        )
    };
    for i in 0..48 {
        for j in 0..10 {
            let [a, b, c, d] = [
                point(i, j),
                point(i + 1, j),
                point(i, j + 1),
                point(i + 1, j + 1),
            ];
            faces.extend([[a, c, b], [b, c, d]]);
        }
    }
    organic(&faces)
}
pub fn tendril() -> Mesh {
    let mut tris = vec![];
    let tip = |i: usize| {
        let f = i as f32 / 12.;
        Vec3::new(0.13 * (f * 8.).sin(), -f * 2.25, 0.14 * (f * 6.).cos())
    };
    for i in 0..12 {
        let r = 0.073 - i as f32 * 0.004;
        shoot(&mut tris, tip(i), tip(i + 1), r, r - 0.004);
    }
    organic(&tris)
}

// An asymmetric spindle with a pronounced brow and a narrow tail wrist.
pub fn hunter() -> Mesh {
    let ribs = interpolate(&[
        [-1.74, 0.12, 0.075, 0.09, 0.],
        [-1.36, 0.09, 0.19, 0.15, 0.],
        [-0.84, 0.06, 0.35, 0.28, 0.],
        [-0.14, 0.01, 0.63, 0.46, 0.],
        [0.5, 0., 0.77, 0.53, 0.],
        [0.99, -0.02, 0.64, 0.48, 0.],
        [1.39, -0.13, 0.34, 0.29, 0.],
        [1.64, -0.23, 0.04, 0.06, 0.],
    ]);
    let point = |i: usize, j: usize| {
        let [x, y, h, d, _] = ribs[i];
        let (s, c) = (j as f32 * std::f32::consts::TAU / 16.).sin_cos();
        Vec3::new(x, y + h * c, d * s)
    };
    let mut tris = vec![];
    for i in 0..ribs.len() - 1 {
        for j in 0..16 {
            let [a, b, c, d] = [
                point(i, j),
                point(i + 1, j),
                point(i, j + 1),
                point(i + 1, j + 1),
            ];
            tris.extend([[a, c, b], [b, c, d]]);
        }
    }
    organic(&tris)
}

// Curl the tip back towards the mantle. Tapered cross sections keep the
// silhouette smooth when the arm pivots and stretches.
pub fn kraken_arm() -> Mesh {
    let mut tris = vec![];
    let bone = |i: usize| {
        let t = i as f32 / 24.;
        Vec3::new(
            0.93 * (t * 5.5).sin() * t,
            -6.4 * t + 1.42 * t.powi(6),
            0.26 * (7. * t).sin(),
        )
    };
    for i in 0..24 {
        let r = 0.49 - 0.018 * i as f32;
        shoot(&mut tris, bone(i), bone(i + 1), r, r - 0.018);
    }
    organic(&tris)
}

pub fn lure() -> Mesh {
    let mut tris = Vec::new();
    let point = |i: usize| {
        let a = i as f32 * 2.65 / 16.;
        Vec3::new(0.85 - 1.27 * a.cos(), 0.69 + 1.34 * a.sin(), 0.)
    };
    for i in 0..16 {
        shoot(&mut tris, point(i), point(i + 1), 0.085, 0.082);
    }
    organic(&tris)
}

pub fn eel_tail() -> Mesh {
    let mut tris = vec![];
    let point = |i: usize, j: usize| {
        let f = i as f32 / 42.;
        let a = j as f32 * std::f32::consts::TAU / 12.;
        let r = 0.77 * (1. - f).powf(0.82) + 0.025;
        Vec3::new(-0.72 - 4.9 * f, r * a.cos(), r * a.sin() * 0.74)
    };
    for i in 0..42 {
        for j in 0..12 {
            let [a, b, c, d] = [
                point(i, j),
                point(i + 1, j),
                point(i, j + 1),
                point(i + 1, j + 1),
            ];
            tris.extend([[a, b, c], [b, d, c]]);
        }
    }
    organic(&tris)
}
