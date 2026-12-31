use crate::sonar::SonarTarget;
use crate::{
    RunState, WorldSolid, geometry,
    materials::{OceanField, ReefMaterial},
};
use bevy::prelude::*;

pub struct LevelPlugin;
impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build_level).add_systems(
            Update,
            (
                update_gate,
                open_portal,
                animate_glyphs,
                animate_fins,
                animate_kelp,
            ),
        );
    }
}

#[derive(Component)]
pub struct Gate;
#[derive(Component)]
struct Portal;
#[derive(Component)]
pub struct AirVent;
#[derive(Component)]
struct Fish {
    phase: f32,
    base: Vec3,
}
#[derive(Component)]
pub struct GlyphRune {
    pub phase: f32,
}
#[derive(Component)]
struct VentBubble {
    base: Vec3,
    phase: f32,
}
#[derive(Component)]
struct Kelp {
    phase: f32,
    base_rotation: Quat,
}

fn stone(base: Color, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: base,
        perceptual_roughness: roughness,
        metallic: 0.05,
        ..default()
    }
}

fn build_level(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut reef: ResMut<Assets<ReefMaterial>>,
    shared: Res<OceanField>,
) {
    let field = &shared.0;
    let mut surface = |r, g, b, k| {
        reef.add(ReefMaterial {
            tint: Vec4::new(r, g, b, k),
            field: field.clone(),
        })
    };
    let ocean = surface(0., 0., 0., -1.);
    let basalt = surface(0.11, 0.21, 0.27, 0.72);
    let cliff = surface(0.20, 0.31, 0.35, 0.90);
    let ledge = surface(0.30, 0.43, 0.41, 0.84);
    let ashlar = surface(0.20, 0.28, 0.28, 0.89);
    let trim = surface(0.25, 0.34, 0.33, 0.81);
    let night = surface(0.15, 0.22, 0.29, 0.70);
    let far = surface(0.08, 0.15, 0.21, 0.95);
    let reef_meshes = [0.31, 1.22, 2.73, 4.04].map(|s| meshes.add(geometry::reef_rock(s)));
    let block = meshes.add(geometry::masonry(0.));
    let wedge = meshes.add(geometry::masonry(0.22));
    let runes: Vec<_> = (0..5).map(|i| meshes.add(geometry::carving(i))).collect();
    let rune_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.73, 0.81),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let stone_mat = mats.add(stone(Color::srgb(0.23, 0.36, 0.39), 0.75));

    let tr = |x, y, z, w, h, d, a| {
        Transform::from_xyz(x, y, z)
            .with_scale(Vec3::new(w, h, d))
            .with_rotation(Quat::from_rotation_z(a))
    };
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(190., 110.))),
        MeshMaterial3d(ocean),
        Transform::from_xyz(0., 0., -38.),
    ));
    // Open the skylight above the channel, framing it with broken basalt.
    for (i, (x, y, z, w, h, d, a)) in [
        (-29., 8.5, -9., 9., 5., 2., 0.18),
        (-22., 8.4, -7., 5.7, 3.5, 2., 0.46),
        (-20., 9., -4., 4.7, 3.2, 2., 0.66),
        (-23.8, 3.8, -11., 3.7, 4., 2., -0.45),
        (-0.5, 8., -4., 5., 3.5, 2., -0.34),
        (0.8, 4.1, -4., 3.0, 5.5, 2.5, 0.46),
        (2., 0., -5., 3.4, 6., 2., 0.21),
        (8., 7.9, -6., 6., 3., 3., 0.18),
        (19., 8., -7., 4., 4., 2., -0.2),
        (36., 5., -5.5, 4., 7., 2., 0.6),
        (-29., -3., -8., 4., 4., 2., 0.2),
        (-24., -2., -11., 3.6, 6., 2., -0.3),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((
            Mesh3d(reef_meshes[i % 4].clone()),
            MeshMaterial3d(basalt.clone()),
            tr(x, y, z, w, h, d, a),
        ));
    }
    // Broken colonnades recede in three bands, with gaps between the pillars.
    let column = meshes.add(geometry::fluted_pillar(0.75, 9., 12));
    for (x, y, z) in [
        (-19., 4.1, -16.),
        (1.8, 1.4, -23.),
        (19., 3.4, -15.),
        (-37., 0., -20.),
        (4., -10., -13.),
    ] {
        for j in -1..=1 {
            commands.spawn((
                Mesh3d(column.clone()),
                MeshMaterial3d(far.clone()),
                Transform::from_xyz(x + j as f32 * 2.8, y - 9., z),
            ));
        }
        for j in 0..2 {
            commands.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(far.clone()),
                tr(
                    x,
                    y + j as f32 * 0.74,
                    z,
                    4.1 + j as f32 * 0.3,
                    0.42,
                    1.2,
                    -0.08,
                ),
            ));
        }
        commands.spawn((
            Mesh3d(reef_meshes[1].clone()),
            MeshMaterial3d(far.clone()),
            tr(x, y - 13., z, 6., 4.7, 3., 0.12),
        ));
    }

    // A darker second arcade is visible through the gap between shelves.
    for x in [-34., -23., -8., 4., 18., 29.] {
        for offset in [-3.5, 3.5] {
            commands.spawn((
                Mesh3d(column.clone()),
                MeshMaterial3d(far.clone()),
                tr(x + offset, -20., -17., 1.4, 1., 1.4, 0.),
            ));
        }
        commands.spawn((
            Mesh3d(block.clone()),
            MeshMaterial3d(far.clone()),
            tr(x, -11., -17., 5., 0.7, 1.6, 0.09),
        ));
    }
    for i in 0..30 {
        let x = -38. + i as f32 * 2.6;
        let k = (x * 5.4).sin();
        commands.spawn((
            Mesh3d(reef_meshes[i % 4].clone()),
            MeshMaterial3d(far.clone()),
            tr(x, -18.4, -10., 2.9, 3. + k * 1.7, 3., 0.14 * k),
        ));
    }
    // Shelf positions also define the collision boxes on the swim plane.
    for (i, (x, w, top)) in [
        (-25., 8.45, -5.45),
        (-4., 7.65, -5.45),
        (13., 5.8, -3.8),
        (29., 6.5, -5.),
    ]
    .into_iter()
    .enumerate()
    {
        let count = (w as f32 / 1.4).ceil() as usize;
        for j in 0..count {
            let u = (j as f32 + 0.5) / count as f32;
            let cx = x + w * (u * 2. - 1.);
            let angle = (j as f32 * 17.2).sin();
            commands.spawn((
                Mesh3d(reef_meshes[(i + j) % 4].clone()),
                MeshMaterial3d(cliff.clone()),
                tr(cx, top - 3., -4., 1.95, 2.94, 3.8, 0.13 * angle),
            ));
            commands.spawn((
                Mesh3d(reef_meshes[(i + j + 1) % 4].clone()),
                MeshMaterial3d(ledge.clone()),
                tr(
                    cx,
                    top - 0.38,
                    -4.5,
                    2.0,
                    0.48,
                    4.47 + angle * 0.32,
                    angle * 0.044,
                ),
            ));
        }
        commands.spawn((
            WorldSolid(Vec2::new(w, 3.)),
            Transform::from_xyz(x, top - 3., 0.),
        ));
    }
    for i in 0..20 {
        let x = -38. + 4. * i as f32;
        commands.spawn((
            Mesh3d(reef_meshes[i % 4].clone()),
            MeshMaterial3d(cliff.clone()),
            tr(x, -20., -3.5, 3.5, 2.3, 4., 0.1),
        ));
    }
    // Carved piers and separate wedge stones around each vault.
    for (x, y, z) in [
        (-5.03, 0.32, -5.),
        (-26.18, 0.04, -5.),
        (13., 1.85, -5.0),
        (27., 0.7, -4.5),
    ] {
        for side in [-1., 1.] {
            let cx = x + 3.3 * side;
            for (dy, w, h) in [
                (-5.37, 1.38, 0.35),
                (-4.96, 1.15, 0.17),
                (-0.46, 1.19, 0.15),
                (-0.12, 1.40, 0.23),
            ] {
                commands.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(trim.clone()),
                    tr(cx, y + dy, z, w, h, 1.15, 0.),
                ));
            }
            for j in 0..2 {
                let cy = y - 3.76 + j as f32 * 2.10;
                commands.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(ashlar.clone()),
                    tr(cx, cy, z, 0.98, 1.04, 0.92, 0.014 * side),
                ));
                commands.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(basalt.clone()),
                    tr(cx, cy, z + 0.92, 0.59, 0.97, 0.09, 0.),
                ));
                for r in 0..2 {
                    commands.spawn((
                        Mesh3d(runes[(j * 2 + r + usize::from(side > 0.)) % 5].clone()),
                        MeshMaterial3d(rune_mat.clone()),
                        tr(
                            cx,
                            cy - 0.44 + r as f32 * 0.90,
                            z + 1.02,
                            0.32,
                            0.33,
                            1.,
                            0.,
                        ),
                    ));
                }
            }
        }
        for i in 0..15 {
            let a = (i as f32 + 0.5) * std::f32::consts::PI / 15.;
            let pose = |r: f32, depth, w, h, d| {
                tr(
                    x + r * a.cos(),
                    y + r * a.sin(),
                    z + depth,
                    w,
                    h,
                    d,
                    a - std::f32::consts::FRAC_PI_2,
                )
            };
            commands.spawn((
                Mesh3d(wedge.clone()),
                MeshMaterial3d(ashlar.clone()),
                pose(3.29, 0., 0.345, 0.79, 0.84),
            ));
            commands.spawn((
                Mesh3d(wedge.clone()),
                MeshMaterial3d(trim.clone()),
                pose(4.12, 0., 0.43, 0.24, 0.98),
            ));
            if i == 7 {
                commands.spawn((
                    Mesh3d(wedge.clone()),
                    MeshMaterial3d(trim.clone()),
                    pose(3.62, 0.92, 0.62, 1.05, 0.26),
                ));
                commands.spawn((
                    Mesh3d(wedge.clone()),
                    MeshMaterial3d(ashlar.clone()),
                    pose(3.62, 1.18, 0.45, 0.78, 0.07),
                ));
                commands.spawn((
                    Mesh3d(runes[0].clone()),
                    MeshMaterial3d(trim.clone()),
                    pose(3.62, 1.26, 0.29, 0.44, 1.),
                ));
            } else {
                commands.spawn((
                    Mesh3d(wedge.clone()),
                    MeshMaterial3d(basalt.clone()),
                    pose(3.29, 0.84, 0.34, 0.43, 0.05),
                ));
                commands.spawn((
                    Mesh3d(runes[i % 5].clone()),
                    MeshMaterial3d(rune_mat.clone()),
                    pose(3.29, 0.90, 0.235, 0.27, 1.),
                ));
            }
        }
    }

    // Eroded coping blocks break up the silhouette of the outer crown.
    for i in -3..=3 {
        let a = i as f32 * 0.246;
        commands.spawn((
            Mesh3d(block.clone()),
            MeshMaterial3d(trim.clone()),
            tr(
                -5.03 + 4.59 * a.sin(),
                0.32 + 4.59 * a.cos(),
                -5.24,
                0.58,
                0.32,
                0.89,
                -a + 0.028 * (i as f32 * 4.).sin(),
            ),
        ));
    }
    let rune_bar = meshes.add(Cuboid::new(0.075, 0.34, 0.045));
    // Three rune crystals sit in small octagonal frames.
    let ring_mesh = meshes.add(Torus::new(0.66, 0.73));
    for (i, (x, y)) in [(-14.0, -12.3), (0.0, 8.0), (10.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        let rune_mat = mats.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.36, 0.40),
            emissive: LinearRgba::rgb(0.015, 0.15, 0.20),
            metallic: 0.16,
            perceptual_roughness: 0.22,
            ..default()
        });
        commands.spawn((
            SonarTarget { activated: false },
            GlyphRune {
                phase: i as f32 * 1.7,
            },
            Mesh3d(meshes.add(geometry::octahedron(0.58))),
            MeshMaterial3d(rune_mat.clone()),
            Transform::from_xyz(x, y, -0.5).with_rotation(Quat::from_rotation_z(0.1 * i as f32)),
        ));
        commands.spawn((
            Mesh3d(ring_mesh.clone()),
            MeshMaterial3d(mats.add(StandardMaterial {
                base_color: Color::srgb(0.24, 0.44, 0.46),
                metallic: 0.5,
                perceptual_roughness: 0.32,
                ..default()
            })),
            Transform::from_xyz(x, y, -0.7).with_rotation(Quat::from_rotation_x(1.57)),
        ));
        commands.spawn((
            Mesh3d(reef_meshes[0].clone()),
            MeshMaterial3d(stone_mat.clone()),
            Transform::from_xyz(x, y - 0.93, -0.65).with_scale(Vec3::new(0.9, 0.24, 0.66)),
        ));
        for mark in 0..3 {
            commands.spawn((
                Mesh3d(rune_bar.clone()),
                MeshMaterial3d(rune_mat.clone()),
                Transform::from_xyz(x - 0.22 + mark as f32 * 0.22, y - 0.93, 0.04)
                    .with_scale(Vec3::new(0.72, 0.58, 1.0))
                    .with_rotation(Quat::from_rotation_z((mark as f32 - 1.0) * 0.52)),
            ));
        }
    }

    let coral = meshes.add(geometry::branch_coral());
    let mound = meshes.add(geometry::brain_coral());
    let ochre = surface(0.58, 0.40, 0.29, 0.76);
    let bulbs = meshes.add(geometry::coral_cluster());
    let blade = meshes.add(geometry::kelp_blade(3.7, 0.091, 0.32));
    let pink = surface(0.69, 0.41, 0.40, 0.78);
    let lilac = surface(0.48, 0.38, 0.56, 0.91);
    let olive = surface(0.27, 0.33, 0.11, 0.76);
    for (i, (x, y, z)) in [
        (-20.9, -5.32, -2.8),
        (-18.3, -5.4, -2.),
        (-10.4, -5.4, -2.),
        (-3., -5.4, -2.),
        (-26., -5.4, -2.),
        (9., -3.8, -2.),
        (17., -3.8, -2.),
        (25., -5., -2.),
        (-7., 4.66, -5.6),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..8 {
            let t = (i * 5 + j) as f32 * 5.13;
            let size = (0.91
                + 0.34 * t.cos()
                + if j == 0 {
                    0.85 + 0.42 * (x * 4.6_f32).sin()
                } else {
                    0.
                })
                * if y > 0. {
                    0.68
                } else if j == 5 {
                    0.83
                } else {
                    1.
                };
            let (m, color) = match j % 3 {
                _ if j == 5 => (&reef_meshes[i % 4], &cliff),
                0 if j == 0 && (i % 3 != 1 || y > 0.) => (&coral, &pink),
                0 if j == 3 => (&mound, &ochre),
                0 => (&bulbs, &pink),
                1 => (&bulbs, &lilac),
                _ => (&bulbs, &olive),
            };
            commands.spawn((
                Mesh3d(m.clone()),
                MeshMaterial3d(color.clone()),
                tr(
                    x + t.sin() * if y > 0. { 0.56 } else { 1.32 },
                    y + if y > 0. { 0.42 * t.sin() - 0.18 } else { 0.1 },
                    z + j as f32 * 0.14,
                    size,
                    if j == 5 { size * 0.37 } else { size },
                    size,
                    t.sin() * 0.41,
                ),
            ));
        }
    }
    let sponge_tint = surface(0.47, 0.30, 0.24, 0.7);
    let twilight = surface(0.30, 0.24, 0.39, 0.72);
    // A few colonies trail from the underside of the cave.
    for (i, (x, y, z)) in [
        (-20.4, 4.5, -4.6),
        (-21.5, 3.9, -5.1),
        (-0.65, 4.9, -4.4),
        (-1.15, 5.8, -4.1),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((
            Mesh3d(bulbs.clone()),
            MeshMaterial3d(if i % 2 == 0 {
                sponge_tint.clone()
            } else {
                twilight.clone()
            }),
            tr(x, y, z, 1.04, 0.86, 1., 2.8),
        ));
    }
    for (i, x) in [-26., -0.6, 8., 19., 24., 32.].into_iter().enumerate() {
        for j in 0..3 {
            let a = j as f32 * 0.27 - 0.26;
            let h = 1.05 + 0.36 * (j as f32 * 2.24).sin();
            commands.spawn((
                Mesh3d(blade.clone()),
                MeshMaterial3d(olive.clone()),
                tr(x, -5.5, -0.9, 1., h, 1., a),
                Kelp {
                    base_rotation: Quat::from_rotation_z(a),
                    phase: i as f32 + a,
                },
            ));
        }
    }
    for x in [-25., -23., -19., -7., -4., -2., 9., 18., 24.] {
        commands.spawn((
            Mesh3d(reef_meshes[0].clone()),
            MeshMaterial3d(night.clone()),
            tr(
                x,
                -7.25,
                2.5,
                2.4,
                1.72 + 0.43 * x.cos(),
                1.,
                0.19 * x.sin(),
            ),
        ));
        commands.spawn((
            Mesh3d(coral.clone()),
            MeshMaterial3d(night.clone()),
            tr(
                x,
                -6.45,
                2.55,
                2.6,
                1.72 + 0.84 * x.cos(),
                2.,
                x.sin() * 0.4,
            ),
        ));
    }
    let sponge = surface(0.49, 0.32, 0.34, 0.60);
    for i in 0..24 {
        let x = if i < 12 { -25. } else { -3.3 } + ((i % 12) as f32 - 5.) * 0.57;
        let size = 1.85 + 0.64 * (x * 3.71).cos();
        commands.spawn((
            Mesh3d(bulbs.clone()),
            MeshMaterial3d(if i % 3 == 0 {
                sponge.clone()
            } else {
                night.clone()
            }),
            tr(x, -5.98, 2.82, size, size, size, x.sin()),
        ));
    }
    for (i, x) in [-30., -18., -11., -7., 0., 2., 7., 12., 16., 22., 28.]
        .into_iter()
        .enumerate()
    {
        let size = 1.3 + 0.57 * (i as f32 * 4.5).sin();
        commands.spawn((
            Mesh3d(coral.clone()),
            MeshMaterial3d(lilac.clone()),
            tr(x, -17.7, -1.8, size, size, size, 0.31),
        ));
        commands.spawn((
            Mesh3d(blade.clone()),
            MeshMaterial3d(olive.clone()),
            tr(x - 1., -17.7, -2., 1., size * 0.42, 1., -0.12),
        ));
    }
    // The sliding seal retracts into the lintel. The portal sits behind it.
    let disk = meshes.add(Circle::new(2.45));
    commands.spawn((
        Portal,
        Mesh3d(disk),
        MeshMaterial3d(surface(0., 0., 0., -2.)),
        Transform::from_xyz(27., -0.8, -3.2),
        Visibility::Hidden,
    ));
    commands
        .spawn((
            Gate,
            Transform::from_xyz(27., -4.95, -3.64),
            Visibility::Visible,
        ))
        .with_children(|gate| {
            for j in 0..6 {
                gate.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(ashlar.clone()),
                    tr(
                        0.,
                        0.62 + j as f32 * 1.24,
                        0.,
                        if j == 5 { 1.64 } else { 2.50 },
                        0.62,
                        0.39,
                        0.,
                    ),
                ));
                gate.spawn((
                    Mesh3d(runes[j % 5].clone()),
                    MeshMaterial3d(rune_mat.clone()),
                    tr(0., 0.62 + j as f32 * 1.24, 0.4, 0.43, 0.42, 1., 0.),
                ));
            }
        });

    let vent_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.20, 0.82, 0.84),
        emissive: LinearRgba::rgb(0.05, 0.40, 0.46),
        metallic: 0.15,
        ..default()
    });
    commands.spawn((
        AirVent,
        Mesh3d(meshes.add(geometry::octahedron(0.58))),
        MeshMaterial3d(vent_mat),
        Transform::from_xyz(2.0, -12., -0.3),
    ));

    // Fixed small fish school with dart-shaped bodies and articulated fork tails.
    let fish_mesh = meshes.add(geometry::diamond_fish());
    let fish_tail = meshes.add(geometry::tapered_fin(
        &[(0.0, 0.0), (-0.27, 0.20), (-0.19, 0.0), (-0.27, -0.20)],
        0.055,
    ));
    let fish_mats = [
        mats.add(stone(Color::srgb(0.33, 0.46, 0.43), 0.5)),
        mats.add(stone(Color::srgb(0.17, 0.38, 0.42), 0.4)),
    ];
    for i in 0..12 {
        let base = Vec3::new(
            -13.0 + (i % 4) as f32 * 0.62,
            2.1 + (i / 4) as f32 * 0.32,
            -3.0 - (i % 3) as f32,
        );
        commands
            .spawn((
                Fish {
                    phase: i as f32 * 0.7,
                    base,
                },
                Mesh3d(fish_mesh.clone()),
                MeshMaterial3d(fish_mats[i % 2].clone()),
                Transform::from_translation(base).with_scale(Vec3::splat(0.44)),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(fish_tail.clone()),
                    MeshMaterial3d(fish_mats[i % 2].clone()),
                    Transform::from_xyz(-0.38, 0.0, 0.0),
                    FishTail,
                ));
            });
    }

    let bubble_mat = mats.add(crate::materials::bubble(&mut images));
    let bubble_mesh = meshes.add(Rectangle::new(0.17, 0.17));
    for (x, z) in [
        (-14.6, -1.0),
        (2.0, -0.4),
        (15.0, -1.0),
        (-17., -1.1),
        (-18.2, -1.2),
    ] {
        for i in 0..10 {
            let pos = Vec3::new(
                x + (i as f32 * 2.3).cos() * 0.52,
                if x < -16. { -3.9 } else { -12. },
                z,
            );
            commands.spawn((
                Mesh3d(bubble_mesh.clone()),
                MeshMaterial3d(bubble_mat.clone()),
                Transform::from_translation(pos),
                VentBubble {
                    base: pos,
                    phase: i as f32 * 0.73,
                },
            ));
        }
    }
}

#[derive(Component)]
struct FishTail;
fn animate_glyphs(time: Res<Time>, mut glyphs: Query<(&GlyphRune, &SonarTarget, &mut Transform)>) {
    for (g, target, mut t) in &mut glyphs {
        t.rotation = Quat::from_rotation_y(time.elapsed_secs() * 0.85 + g.phase)
            * Quat::from_rotation_z((time.elapsed_secs() * 0.55 + g.phase).sin() * 0.08);
        let pulse = 1.0
            + (time.elapsed_secs() * 2.0 + g.phase).sin()
                * if target.activated { 0.075 } else { 0.025 };
        t.scale = Vec3::splat(pulse);
    }
}
fn animate_kelp(time: Res<Time>, mut kelp: Query<(&Kelp, &mut Transform)>) {
    for (blade, mut transform) in &mut kelp {
        let sway = (time.elapsed_secs() * 0.72 + blade.phase).sin() * 0.13;
        transform.rotation = blade.base_rotation * Quat::from_rotation_z(sway);
    }
}
fn animate_fins(time: Res<Time>, mut fish_tails: Query<&mut Transform, With<FishTail>>) {
    for mut t in &mut fish_tails {
        t.rotation = Quat::from_rotation_z((time.elapsed_secs() * 9.0).sin() * 0.24);
    }
}

fn open_portal(state: Res<RunState>, mut portals: Query<&mut Visibility, With<Portal>>) {
    if let Ok(mut v) = portals.single_mut() {
        *v = if state.glyphs == 3 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_gate(
    time: Res<Time>,
    mut state: ResMut<RunState>,
    mut gate: Query<
        &mut Transform,
        (
            With<Gate>,
            Without<Fish>,
            Without<VentBubble>,
            Without<Kelp>,
            Without<crate::player::Player>,
        ),
    >,
    mut fish: Query<
        (&Fish, &mut Transform),
        (
            Without<Gate>,
            Without<VentBubble>,
            Without<Kelp>,
            Without<crate::player::Player>,
        ),
    >,
    mut bubbles: Query<
        (&VentBubble, &mut Transform),
        (
            Without<Gate>,
            Without<Fish>,
            Without<Kelp>,
            Without<crate::player::Player>,
        ),
    >,
    player: Query<
        &Transform,
        (
            With<crate::player::Player>,
            Without<Gate>,
            Without<Fish>,
            Without<VentBubble>,
            Without<Kelp>,
        ),
    >,
) {
    let player_pos = player.single().ok().map(|p| p.translation);
    for (f, mut t) in &mut fish {
        let wander = (time.elapsed_secs() * 0.7 + f.phase).sin() * 1.5;
        let flee = player_pos
            .map(|p| {
                let d = p.truncate().distance(f.base.truncate());
                if d < 6.0 {
                    (f.base.x - p.x).signum() * (6.0 - d) * 0.30
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        let x = f.base.x + wander + flee;
        t.translation.x = x;
        t.translation.y = f.base.y + (time.elapsed_secs() * 1.3 + f.phase).sin() * 0.28;
        t.rotation = Quat::from_rotation_z(if (time.elapsed_secs() * 0.7 + f.phase).cos() >= 0.0 {
            0.0
        } else {
            std::f32::consts::PI
        });
    }
    for (b, mut t) in &mut bubbles {
        let f = (b.phase + time.elapsed_secs() * 0.14).fract();
        t.translation.y = b.base.y + f * 6.;
        t.translation.x = b.base.x + (f * 6. + b.phase).sin() * 0.25;
        t.scale = Vec3::splat((f * 3.14).sin() * (0.68 + 0.32 * (b.phase * 7.).cos()));
    }
    for mut t in &mut gate {
        if state.glyphs >= 3 {
            t.scale.y = (t.scale.y - time.delta_secs() * 2.2).max(0.04);
        }
    }
    if let (Ok(p), true) = (player.single(), state.glyphs >= 3) {
        if p.translation.x > 26.5 && (p.translation.y + 0.8).abs() < 3.0 {
            state.cleared = true;
        }
    }
}
