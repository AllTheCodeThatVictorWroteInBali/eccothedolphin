use crate::{
    RunState, WorldSolid, geometry,
    level::AirVent,
    materials::{OceanField, ReefMaterial},
    player::{Breath, DashState, Player, SPAWN, Stroke, Velocity},
};
use bevy::prelude::*;

pub struct MazePlugin;
impl Plugin for MazePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dive>()
            .add_systems(Startup, (build_caverns, populate))
            .add_systems(
                Update,
                (encounters, animate_life)
                    .chain()
                    .after(crate::sonar::Echoes),
            )
            .add_systems(PostUpdate, reset_dive.before(crate::chart::draw_chart));
    }
}

// 10 m chambers. Every occupied tile has the same origin in the simulation,
// the environment and the chart. J jelly, H hunter, V air, G shrine,
// * pearl, R current, A armour.
const REEF: [&[u8; 19]; 14] = [
    b"#..*..J.*.V..H*..R#",
    b"#.###.#.#####.#.#.#",
    b"#.V.#.*.R.H.#.J.#*#",
    b"###.#####.#.#.###.#",
    b"#G*.J.*V..#.*H.A..#",
    b"#.#.###.###.#####.#",
    b"#.#...#.A.*.V.J.*G#",
    b"#.###.#.###.#.#####",
    b"#.R.*.H..V#.#.J*..#",
    b"###.#.###.#.#####.#",
    b"#*..J..*#.*.H..V.R#",
    b"#.#####.#...#.###.#",
    b"#.H.*..V..G.*.J.*.#",
    b"###################",
];
pub fn cells() -> impl Iterator<Item = (Vec2, u8)> {
    REEF.iter().enumerate().flat_map(|(row, line)| {
        line.iter().enumerate().map(move |(col, c)| {
            (
                Vec2::new(-94. + 10. * col as f32, -16.5 - 10. * row as f32),
                *c,
            )
        })
    })
}
pub fn pearl_count() -> usize {
    cells().filter(|(_, c)| *c == b'*').count() + 2
}

#[derive(Resource)]
pub struct Dive {
    pub health: f32,
    pub venom: f32,
    pub calm: bool,
    pub secrets: u8,
    pub treasures: u8,
    pub pearls: usize,
    pub kills: usize,
    pub rush: f32,
    pub shield: f32,
    pub hurt: f32,
    pub notice: &'static str,
    pub notice_time: f32,
    pub cooldown: f32,
    checkpoint: Vec3,
}
impl Default for Dive {
    fn default() -> Self {
        Self {
            health: 1.,
            venom: 0.,
            calm: false,
            secrets: 0,
            treasures: 0,
            pearls: 0,
            kills: 0,
            rush: 0.,
            shield: 0.,
            hurt: 0.,
            notice: "Dive below the arch   /   Hold E to scan and fire",
            notice_time: 6.,
            cooldown: 0.,
            checkpoint: SPAWN,
        }
    }
}
impl Dive {
    pub fn vision(&self) -> f32 {
        if self.calm {
            return 0.;
        }
        (self.venom / 1.7).min(1.) * ((7. - self.venom) * 2.).clamp(0., 1.)
    }
    pub fn tell(&mut self, s: &'static str) {
        self.notice = s;
        self.notice_time = 2.;
    }
}

fn build_caverns(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ReefMaterial>>,
    field: Res<OceanField>,
) {
    let mut paint = |r, g, b, k| {
        mats.add(ReefMaterial {
            water: Vec4::ZERO,
            echoes: [Vec4::ZERO; 3],
            wake: Vec4::ZERO,
            field: field.0.clone(),
            tint: Vec4::new(r, g, b, k),
        })
    };
    let granite = [
        paint(0.19, 0.34, 0.38, 0.94),
        paint(0.29, 0.24, 0.43, 0.94),
        paint(0.11, 0.34, 0.32, 0.96),
    ];
    let fan = [
        paint(0.97, 0.42, 0.36, 1.32),
        paint(0.57, 0.40, 1., 1.38),
        paint(0.1, 0.92, 0.71, 1.2),
    ];
    let night = paint(0.08, 0.11, 0.24, 0.69);
    let rocks = [1.2, 2.1, 4.7].map(|s| meshes.add(geometry::reef_rock(s)));
    let coral = [
        meshes.add(geometry::branch_coral()),
        meshes.add(geometry::coral_cluster()),
    ];
    let pillar = meshes.add(geometry::fluted_pillar(0.77, 9., 10));
    let block = meshes.add(geometry::masonry(0.));
    let mut walls: Vec<_> = cells()
        .filter_map(|(p, c)| (c == b'#').then_some(p))
        .collect();
    // Seal the shoulders outside the three passages in the original reef.
    for col in 0..19 {
        if !(6..=12).contains(&col) {
            walls.push(Vec2::new(-94. + 10. * col as f32, -6.5));
        }
    }
    for (i, p) in walls.into_iter().enumerate() {
        let secret = crate::abyss::secret_at(p);
        let mut collider = commands.spawn((
            WorldSolid(Vec2::splat(5.)),
            Transform::from_translation(p.extend(0.)),
        ));
        if let Some(id) = secret {
            collider.insert(crate::abyss::Seal(id));
        }
        let k = (p.x * 4.8 + p.y * 7.1).sin();
        let zone = if p.y < -101. {
            2
        } else if p.y < -51. {
            1
        } else {
            0
        };
        let mut part = |m: &Handle<Mesh>, mat: &Handle<ReefMaterial>, x, y, z, w, h, d, a| {
            let mut piece = commands.spawn((
                Mesh3d(m.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(p.x + x, p.y + y, z)
                    .with_scale(Vec3::new(w, h, d))
                    .with_rotation(Quat::from_rotation_z(a)),
            ));
            if let Some(id) = secret {
                piece.insert(crate::abyss::Seal(id));
            }
        };
        part(
            &rocks[i % 3],
            &granite[zone],
            0.,
            0.,
            -4.4,
            5.1,
            5.,
            3.95,
            k * 0.055,
        );
        // Overlapping strata break up the grid silhouette.
        for j in 0..3 {
            let f = (j as f32 - 1.) * 3.25;
            part(
                &rocks[(i + j) % 3],
                &granite[zone],
                f,
                3.4 + k * 0.24,
                -2.83,
                2.03,
                1.45,
                2.64,
                k * 0.18,
            );
            part(
                &rocks[(i + j + 1) % 3],
                &night,
                f,
                -2.14,
                -2.85,
                2.15,
                2.8,
                2.63,
                -k * 0.29,
            );
        }
        part(
            &coral[i % 2],
            &fan[zone],
            k * 2.8,
            4.55,
            -1.48,
            1.9,
            2.25,
            1.9,
            k * 0.46,
        );
        part(
            &coral[(i + 1) % 2],
            &fan[(zone + 1) % 3],
            k * 2.8 + 1.,
            4.62,
            -1.12,
            1.27,
            1.13,
            1.,
            -k * 0.28,
        );
        part(
            &rocks[(i + 1) % 3],
            &night,
            3. * k,
            6.,
            -16.,
            8.,
            10.,
            4.,
            k * 0.6,
        );
        if i % 3 == 0 {
            part(&block, &granite[zone], 0., 3.7, -10., 4.5, 0.6, 1.6, -0.024);
            for dx in [-3., 3.] {
                part(&pillar, &granite[zone], dx, 4., -10., 1.18, 1.3, 1., 0.);
            }
            part(&block, &granite[zone], 0., 16., -10., 4.5, 0.61, 1.6, 0.048);
        }
    }
}

#[derive(Component)]
pub struct Relic {
    pub kind: u8,
    pub taken: bool,
    origin: Vec2,
}
#[derive(Component)]
pub struct Enemy {
    pub hp: u8,
    pub stun: f32,
    pub home: Vec2,
    pub species: u8,
    pub speed: Vec2,
}
#[derive(Component)]
struct Tendril(f32);
#[derive(Component)]
struct Orbit;
#[derive(Component)]
struct Aura;
#[derive(Resource)]
struct Sparks {
    mesh: Handle<Mesh>,
    palette: [Handle<StandardMaterial>; 3],
}
#[derive(Component)]
struct Spark(Vec2, f32);

fn populate(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut lit = |r, g, b| {
        mats.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            fog_enabled: false,
            unlit: true,
            ..default()
        })
    };
    let gold = lit(1., 0.68, 0.16);
    let white = lit(1., 0.99, 0.79);
    let mint = lit(0.25, 1., 0.87);
    let orange = lit(1., 0.23, 0.17);
    let pink = lit(1., 0.31, 0.67);
    let blue = lit(0.34, 0.74, 1.);
    let dark = lit(0.09, 0.045, 0.22);
    let bell = mats.add(StandardMaterial {
        base_color: Color::srgb(0.82, 0.14, 0.46),
        emissive: LinearRgba::rgb(0.24, 0.012, 0.12),
        perceptual_roughness: 0.32,
        fog_enabled: false,
        ..default()
    });
    let shell = mats.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.14, 0.4),
        emissive: LinearRgba::rgb(0.04, 0.013, 0.085),
        fog_enabled: false,
        ..default()
    });
    let light = crate::materials::halo(&mut images);
    let glow = [
        (1., 0.46, 0.05),
        (0.05, 0.95, 1.),
        (1., 0.05, 0.27),
        (0.2, 0.4, 1.),
    ]
    .map(|(r, g, b)| {
        mats.add(StandardMaterial {
            base_color_texture: Some(light.clone()),
            base_color: Color::srgba(r, g, b, 0.6),
            unlit: true,
            fog_enabled: false,
            alpha_mode: AlphaMode::Add,
            ..default()
        })
    });
    let quad = meshes.add(Rectangle::new(1., 1.));
    let hunter_body = meshes.add(geometry::hunter());
    let tooth = meshes.add(geometry::octahedron(1.));
    let orb = meshes.add(Sphere::new(1.).mesh().uv(16, 10));
    let ring = meshes.add(Annulus::new(0.92, 1.).mesh().resolution(48));
    let crystal = meshes.add(geometry::octahedron(1.));
    let spine = meshes.add(geometry::tapered_fin(
        &[(0., 0.), (-0.45, 0.84), (-0.54, 0.16), (-0.98, -0.35)],
        0.095,
    ));
    let thread = meshes.add(geometry::tendril());
    let bell_mesh = meshes.add(geometry::medusa());
    commands.insert_resource(Sparks {
        mesh: orb.clone(),
        palette: [gold.clone(), mint.clone(), pink.clone()],
    });
    commands.spawn((
        Aura,
        Mesh3d(quad.clone()),
        MeshMaterial3d(mats.add(crate::materials::shield(&mut images))),
        Visibility::Hidden,
        Transform::default(),
    ));
    let pickups = cells().chain([(Vec2::new(-14., -6.5), b'*'), (Vec2::new(5., -7.), b'*')]);
    for (pos, kind) in pickups {
        let pose = Transform::from_translation(pos.extend(0.));
        let part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, x, y, z, w, h, d, a| {
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(x, y, z)
                    .with_scale(Vec3::new(w, h, d))
                    .with_rotation(Quat::from_rotation_z(a)),
            )
        };
        if matches!(kind, b'J' | b'H') {
            let hunter = kind == b'H';
            commands
                .spawn((
                    Enemy {
                        home: pos,
                        species: kind,
                        hp: if hunter { 2 } else { 1 },
                        speed: Vec2::ZERO,
                        stun: 0.,
                    },
                    pose,
                    Visibility::Visible,
                ))
                .with_children(|p| {
                    if hunter {
                        p.spawn(part(&hunter_body, &shell, 0., 0., 0., 1., 1., 1., 0.));
                        for i in 0..6 {
                            let f = i as f32;
                            p.spawn(part(
                                &spine,
                                if i % 2 == 0 { &orange } else { &bell },
                                0.76 - f * 0.29,
                                0.61 - 0.055 * f,
                                0.,
                                0.78,
                                0.94 - f * 0.107,
                                0.9,
                                0.36,
                            ));
                            for side in [-1., 1.] {
                                p.spawn(part(
                                    &orb,
                                    &pink,
                                    0.45 - 0.245 * f,
                                    0.16,
                                    side * (0.52 - 0.011 * f * f),
                                    0.056,
                                    0.31 - f * 0.027,
                                    0.042,
                                    0.43,
                                ));
                            }
                        }
                        for sign in [-1., 1.] {
                            p.spawn(part(
                                &spine,
                                &bell,
                                -1.46,
                                0.1,
                                0.,
                                1.33,
                                sign * 1.06,
                                1.,
                                0.,
                            ));
                            p.spawn(part(
                                &spine,
                                &orange,
                                -1.56,
                                0.1,
                                0.,
                                1.12,
                                sign * 0.9,
                                1.,
                                0.,
                            ));
                            p.spawn(part(
                                &orb,
                                &dark,
                                1.02,
                                0.18,
                                0.45 * sign,
                                0.33,
                                0.235,
                                0.09,
                                -0.46,
                            ));
                            p.spawn(part(
                                &orb,
                                &orange,
                                1.03,
                                0.16,
                                0.52 * sign,
                                0.25,
                                0.144,
                                0.065,
                                -0.46,
                            ));
                            p.spawn(part(
                                &orb,
                                &white,
                                1.06,
                                0.15,
                                0.58 * sign,
                                0.052,
                                0.133,
                                0.039,
                                -0.16,
                            ));
                            p.spawn(part(
                                &orb,
                                &dark,
                                1.27,
                                -0.26,
                                0.36 * sign,
                                0.42,
                                0.1,
                                0.05,
                                -0.08,
                            ));
                            for i in 0..4 {
                                let x = 1.04 + i as f32 * 0.14;
                                p.spawn(part(
                                    &tooth,
                                    &white,
                                    x,
                                    -0.27,
                                    0.43 * sign,
                                    0.058,
                                    0.103,
                                    0.036,
                                    0.33,
                                ));
                            }
                            p.spawn(part(
                                &spine,
                                &bell,
                                0.43,
                                -0.17,
                                0.47 * sign,
                                1.3,
                                0.77,
                                1.,
                                0.94,
                            ));
                            p.spawn(part(
                                &spine,
                                &shell,
                                0.42,
                                -0.12,
                                0.52 * sign,
                                1.18,
                                0.76,
                                1.,
                                0.87,
                            ));
                        }
                    } else {
                        p.spawn(part(&quad, &glow[2], 0., 0.13, -0.2, 5.3, 5.3, 1., 0.));
                        p.spawn(part(&bell_mesh, &bell, 0., 0., 0., 1., 1., 1., 0.));
                        p.spawn(part(&orb, &dark, 0., 0.08, 0., 1.11, 0.35, 0.78, 0.));
                        p.spawn(part(&orb, &pink, 0., 0.16, 0., 1.2, 0.12, 0.86, 0.));
                        for j in -3..=3 {
                            let a = j as f32;
                            p.spawn((
                                part(
                                    &thread,
                                    if j % 2 == 0 { &pink } else { &bell },
                                    a * 0.28,
                                    0.,
                                    0.,
                                    1.,
                                    1. - 0.09 * a.abs(),
                                    1.,
                                    0.,
                                ),
                                Tendril(a),
                            ));
                            p.spawn(part(
                                &orb,
                                &white,
                                a * 0.31,
                                0.48 - 0.016 * a * a,
                                0.79 - 0.039 * a * a,
                                0.064,
                                0.093,
                                0.05,
                                0.,
                            ));
                        }
                    }
                });
        } else if matches!(kind, b'*' | b'A' | b'R' | b'V' | b'G') {
            let color = match kind {
                b'*' => &gold,
                b'A' => &blue,
                b'R' => &pink,
                _ => &mint,
            };
            let size = if kind == b'*' { 0.56 } else { 1.1 };
            let mut root = commands.spawn((
                Relic {
                    kind,
                    taken: false,
                    origin: pos,
                },
                pose,
                Visibility::Visible,
            ));
            if kind == b'V' {
                root.insert(AirVent);
            }
            root.with_children(|p| {
                let aura = match kind {
                    b'*' => 0,
                    b'A' => 3,
                    b'R' => 2,
                    _ => 1,
                };
                let radius = size * 5.4;
                p.spawn(part(
                    &quad,
                    &glow[aura],
                    0.,
                    0.,
                    -0.12,
                    radius,
                    radius,
                    1.,
                    0.,
                ));
                p.spawn((part(&ring, color, 0., 0., -0.05, size, size, 1., 0.), Orbit));
                match kind {
                    b'*' => {
                        p.spawn(part(&orb, &gold, 0., 0., 0., 0.31, 0.31, 0.31, 0.));
                        p.spawn(part(
                            &orb, &white, -0.05, 0.07, 0.12, 0.216, 0.216, 0.21, 0.,
                        ));
                    }
                    b'V' => {
                        for i in 0..3 {
                            let s = 0.36 - 0.065 * i as f32;
                            p.spawn(part(
                                &ring,
                                &mint,
                                0.19 * (i as f32 * 3.).cos(),
                                -0.42 + 0.46 * i as f32,
                                0.,
                                s,
                                s,
                                1.,
                                0.,
                            ));
                        }
                    }
                    b'A' | b'R' => {
                        p.spawn(part(
                            &crystal,
                            color,
                            0.,
                            0.,
                            0.,
                            0.48,
                            0.81,
                            0.49,
                            if kind == b'R' { -0.52 } else { 0. },
                        ));
                        p.spawn(part(&ring, &white, 0., 0., -0.08, 0.85, 0.85, 1., 0.));
                    }
                    _ => {}
                }
                for i in 0..6 {
                    let a = i as f32 * std::f32::consts::TAU / 6.;
                    p.spawn(part(
                        &crystal,
                        color,
                        size * a.cos(),
                        size * a.sin(),
                        -0.05,
                        0.06,
                        0.125,
                        0.06,
                        a - 1.57,
                    ));
                }
            });
        }
    }
}

pub fn clear_path(
    a: Vec2,
    b: Vec2,
    walls: &Query<(&Transform, &WorldSolid), Without<Player>>,
) -> bool {
    // Intersect the finite segment with both slabs of each wall.
    let d = b - a;
    !walls.iter().any(|(t, h)| {
        let offset = t.translation.truncate() - a;
        let mut lo = 0f32;
        let mut hi = 1f32;
        for k in 0..2 {
            if d[k].abs() < 0.0001 {
                if offset[k].abs() > h.0[k] {
                    return false;
                }
            } else {
                let mid = offset[k] / d[k];
                let width = h.0[k] / d[k].abs();
                lo = lo.max(mid - width);
                hi = hi.min(mid + width);
            }
        }
        lo <= hi
    })
}
fn burst(commands: &mut Commands, assets: &Sparks, pos: Vec2, color: usize) {
    for i in 0..12 {
        let v = Vec2::from_angle(i as f32 * 2.4) * (3. + (i % 4) as f32);
        commands.spawn((
            Spark(v, 0.47),
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.palette[color].clone()),
            Transform::from_translation(pos.extend(0.8)).with_scale(Vec3::splat(0.086)),
        ));
    }
}

fn encounters(
    time: Res<Time>,
    mut state: ResMut<RunState>,
    mut dive: ResMut<Dive>,
    mut commands: Commands,
    sparks: Res<Sparks>,
    mut player: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut Breath,
            &mut Stroke,
            &mut DashState,
        ),
        With<Player>,
    >,
    mut foes: Query<
        (&mut Transform, &mut Enemy, &mut Visibility),
        (Without<Player>, Without<Relic>, Without<WorldSolid>),
    >,
    mut loot: Query<
        (&mut Transform, &mut Relic, &mut Visibility),
        (Without<Player>, Without<WorldSolid>),
    >,
    walls: Query<(&Transform, &WorldSolid), Without<Player>>,
) {
    if state.cleared {
        return;
    }
    let Ok((mut t, mut velocity, mut breath, mut stroke, mut dash)) = player.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    let pos = t.translation.truncate();
    let clock = state.elapsed;
    dive.hurt = (dive.hurt - dt).max(0.);
    dive.venom = (dive.venom - dt).max(0.);
    dive.shield = (dive.shield - dt).max(0.);
    dive.rush = (dive.rush - dt).max(0.);
    dive.notice_time = (dive.notice_time - dt).max(0.);
    if breath.0 <= 0. {
        dive.health -= dt * 0.125;
    }
    for (mut x, mut item, mut visible) in &mut loot {
        if item.taken || pos.distance_squared(item.origin) > 900. {
            continue;
        }
        let phase = clock * 2.6 + item.origin.x;
        if item.kind != b'G' {
            x.translation.x = item.origin.x;
            x.translation.y = item.origin.y + 0.22 * phase.sin();
        }
        let distance = pos.distance(x.translation.truncate());
        if distance > if item.kind == b'*' { 2.25 } else { 1.85 } {
            continue;
        }
        match item.kind {
            b'G' => continue,
            b'V' => {
                if dive.checkpoint.truncate() != item.origin {
                    dive.checkpoint = item.origin.extend(0.);
                    dive.tell("Air vent   /   Checkpoint saved");
                    burst(&mut commands, &sparks, item.origin, 1);
                }
                breath.0 = 1.;
                continue;
            }
            b'*' => {
                dive.pearls += 1;
                dive.health = (dive.health + 0.12).min(1.);
                breath.0 = (breath.0 + 0.13).min(1.);
            }
            b'A' => {
                dive.shield = 18.;
                dive.tell("Reef shield   /   Contact protection");
            }
            b'R' => {
                dive.rush = 14.;
                dive.tell("Jet current   /   Speed boost");
            }
            _ => continue,
        }
        burst(
            &mut commands,
            &sparks,
            item.origin,
            if item.kind == b'*' { 0 } else { 1 },
        );
        item.taken = true;
        *visible = Visibility::Hidden;
    }
    for (mut x, mut foe, mut visible) in &mut foes {
        let here = x.translation.truncate();
        if foe.hp == 0 {
            if *visible != Visibility::Hidden {
                burst(&mut commands, &sparks, here, 2);
                *visible = Visibility::Hidden;
                dive.kills += 1;
                if foe.species == b'O' {
                    dive.health = 1.;
                    breath.0 = 1.;
                    dive.tell("Kraken vanquished   /   Air restored");
                }
            }
            continue;
        }
        let gap = pos - here;
        if gap.length_squared() > 32. * 32. {
            continue;
        }
        if !matches!(foe.species, b'J' | b'H') {
            crate::abyss::hunt(
                &mut x,
                &mut foe,
                &mut dive,
                &mut velocity,
                gap,
                clock,
                dt,
                &walls,
            );
            continue;
        }
        let beat = clock * 3.7 + foe.home.x;
        let chasing =
            gap.length() < 12. && pos.distance(foe.home) < 15. && clear_path(here, pos, &walls);
        foe.stun = (foe.stun - dt).max(0.);
        let drift = if foe.species == b'H' {
            Vec2::new(2.73 * (beat * 0.49).sin(), 0.66 * beat.cos())
        } else {
            Vec2::new(1.7 * (beat * 0.34).cos(), 1.25 * beat.sin())
        };
        let target = if foe.stun > 0. {
            Vec2::ZERO
        } else if chasing {
            gap.normalize_or_zero() * if foe.species == b'H' { 8.7 } else { 3.6 }
        } else {
            (foe.home + drift - here).clamp_length_max(5.)
        };
        foe.speed = foe.speed.lerp(target, 1. - (-5. * dt).exp());
        let mut next = here + foe.speed * dt;
        for (wall, half) in &walls {
            let delta = next - wall.translation.truncate();
            let overlap = half.0 + Vec2::splat(1.13) - delta.abs();
            if overlap.min_element() > 0. {
                let k = usize::from(overlap.y < overlap.x);
                next[k] += overlap[k] * delta[k].signum();
                foe.speed[k] = 0.;
            }
        }
        x.translation = next.extend(0.);
        x.rotation = if foe.species == b'H' {
            Quat::from_rotation_y(if foe.speed.x < 0. {
                std::f32::consts::PI
            } else {
                0.
            }) * Quat::from_rotation_z(foe.speed.y * 0.085)
        } else {
            Quat::from_rotation_z(-foe.speed.x * 0.105)
        };
        let flex = if foe.species == b'H' { 0.04 } else { 0.125 } * beat.sin();
        x.scale = Vec3::new(1. + flex, 1. - flex, 1.) * if foe.stun > 0. { 0.75 } else { 1. };
        if gap.length() < 2.2 && dive.hurt <= 0. && foe.stun <= 0. {
            foe.stun = 0.85;
            foe.speed = -gap.normalize_or_zero() * 12.;
            if dive.shield <= 0. {
                dive.health -= if foe.species == b'H' { 0.34 } else { 0.24 };
                dive.hurt = 1.45;
                velocity.0 = gap.normalize_or_zero() * 13.;
                dive.tell("Hit   /   Fire sonar with E");
                burst(&mut commands, &sparks, pos, 2);
            }
        }
    }
    if dive.health <= 0. {
        t.translation = dive.checkpoint;
        t.rotation = Quat::IDENTITY;
        velocity.0 = Vec2::ZERO;
        *stroke = default();
        dash.active = 0.;
        dash.cooldown = 0.;
        breath.0 = 1.;
        dive.health = 1.;
        dive.venom = 0.;
        dive.hurt = 2.;
        dive.rush = 0.;
        dive.shield = 0.;
        state.elapsed += 10.;
        dive.tell("Recovered   /   +10 seconds");
    }
}

fn animate_life(
    time: Res<Time>,
    dive: Res<Dive>,
    mut commands: Commands,
    player: Query<&Transform, With<Player>>,
    mut pieces: Query<
        (
            Entity,
            &mut Transform,
            Option<&Tendril>,
            Option<&mut Spark>,
            Option<&mut Visibility>,
            Has<Aura>,
        ),
        (
            Without<Player>,
            Or<(With<Tendril>, With<Orbit>, With<Spark>, With<Aura>)>,
        ),
    >,
) {
    let now = time.elapsed_secs();
    for (e, mut t, thread, spark, vis, aura) in &mut pieces {
        if let Some(f) = thread {
            t.rotation = Quat::from_rotation_z(0.16 * (now * 4. + f.0 * 0.45).sin() + 0.047 * f.0);
        } else if let Some(mut s) = spark {
            s.1 -= time.delta_secs();
            t.translation += s.0.extend(0.) * time.delta_secs();
            t.scale = Vec3::splat((s.1 * 0.23).max(0.));
            if s.1 <= 0. {
                commands.entity(e).despawn();
            }
        } else if aura {
            let active = dive.shield > 0. || (dive.hurt > 0. && (now * 20.).sin() > 0.);
            if let Some(mut v) = vis {
                *v = if active {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok(p) = player.single() {
                t.translation = p.translation + Vec3::Z * 0.8;
            }
            t.scale = Vec3::splat(6.7 + 0.23 * (now * 6.).cos());
            t.rotation = Quat::from_rotation_z(now * 0.81);
        } else {
            t.rotation =
                Quat::from_rotation_y(0.78 * (now * 2.).sin()) * Quat::from_rotation_x(0.33);
        }
    }
}

fn reset_dive(
    state: Res<RunState>,
    mut dive: ResMut<Dive>,
    mut last: Local<u32>,
    mut actors: Query<
        (
            &mut Transform,
            &mut Visibility,
            Option<&mut Enemy>,
            Option<&mut Relic>,
        ),
        Or<(With<Enemy>, With<Relic>)>,
    >,
) {
    if state.run == *last {
        return;
    }
    *last = state.run;
    let calm = dive.calm;
    *dive = default();
    dive.calm = calm;
    for (mut t, mut v, enemy, item) in &mut actors {
        *v = Visibility::Visible;
        if let Some(mut f) = enemy {
            f.hp = crate::abyss::strength(f.species);
            f.speed = Vec2::ZERO;
            f.stun = 0.;
            t.translation = f.home.extend(0.);
        }
        if let Some(mut i) = item {
            i.taken = false;
            t.translation = i.origin.extend(0.);
        }
    }
}
