use crate::{
    RunState, WorldSolid, geometry,
    materials::{OceanField, ReefMaterial, SkinMaterial},
    maze::{Dive, Enemy, clear_path},
    player::{Player, SURFACE, Velocity},
    sonar::{Echoes, Ping},
};
use bevy::prelude::*;

pub struct AbyssPlugin;
impl Plugin for AbyssPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (spawn_abyss, parallax))
            .add_systems(Update, (reveal, undulate).after(Echoes))
            .add_systems(PostUpdate, lighting);
    }
}
pub const VAULTS: [Vec2; 3] = [
    Vec2::new(-64., -26.5),
    Vec2::new(36., -66.5),
    Vec2::new(-44., -106.5),
];
pub fn secret_at(pos: Vec2) -> Option<u8> {
    VAULTS
        .iter()
        .position(|p| pos == *p || pos == *p + Vec2::X * 10.)
        .map(|i| 1 << i)
}
#[derive(Component)]
pub struct Seal(pub u8);
#[derive(Component)]
struct Cache(u8);

fn reveal(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut dive: ResMut<Dive>,
    pings: Query<&Ping>,
    state: Res<RunState>,
    player: Query<&Transform, With<Player>>,
    mut walls: Query<(Entity, &Seal, Option<&mut Visibility>, Has<WorldSolid>), Without<Cache>>,
    mut caches: Query<(&Cache, &mut Visibility, &mut Transform), Without<Player>>,
    mut last: Local<(u32, u8)>,
) {
    if keys.just_pressed(KeyCode::KeyT) {
        dive.calm = !dive.calm;
        let msg = if dive.calm {
            "Puffer visuals off"
        } else {
            "Puffer visuals on"
        };
        dive.tell(msg);
    }
    let Ok(t) = player.single() else {
        return;
    };
    if state.cleared {
        return;
    }
    for (i, origin) in VAULTS.iter().enumerate() {
        let flag = 1u8 << i;
        if dive.secrets & flag == 0
            && pings.iter().any(|p| {
                let offset = (p.center - *origin - Vec2::X * 5.).abs();
                (offset - Vec2::new(10., 5.)).max(Vec2::ZERO).length() < p.age * 21.
            })
        {
            dive.secrets |= flag;
            dive.tell("Hidden passage   /   Collect the violet relic");
        }
    }
    if *last != (state.run, dive.secrets) {
        *last = (state.run, dive.secrets);
        for (id, flag, vis, solid) in &mut walls {
            let closed = dive.secrets & flag.0 == 0;
            if let Some(mut v) = vis {
                *v = if closed {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            } else if closed && !solid {
                commands.entity(id).insert(WorldSolid(Vec2::splat(5.)));
            } else if !closed && solid {
                commands.entity(id).remove::<WorldSolid>();
            }
        }
    }
    for (cache, mut vis, mut pose) in &mut caches {
        let active = dive.secrets & cache.0 != 0 && dive.treasures & cache.0 == 0;
        *vis = if active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if !active {
            continue;
        }
        pose.rotation = Quat::from_rotation_z(state.elapsed * 0.82);
        if pose
            .translation
            .truncate()
            .distance(t.translation.truncate())
            < 2.2
        {
            dive.treasures |= cache.0;
            dive.health = 1.;
            dive.shield = 22.;
            dive.tell("Abyss relic   /   Full health and shield");
            *vis = Visibility::Hidden;
        }
    }
}

#[derive(Default)]
struct LightState {
    waves: [Vec4; 3],
    wake: Vec4,
    above: bool,
    run: u32,
    previous: Vec4,
    next: f32,
}
fn lighting(
    time: Res<Time>,
    state: Res<RunState>,
    dive: Res<Dive>,
    mut fx: Local<LightState>,
    player: Query<&Transform, With<Player>>,
    pings: Query<&Ping, Added<Ping>>,
    mut reef: ResMut<Assets<ReefMaterial>>,
    mut skins: ResMut<Assets<SkinMaterial>>,
) {
    let Ok(t) = player.single() else {
        return;
    };
    let pos = t.translation.truncate();
    let now = time.elapsed_secs_wrapped();
    if fx.run != state.run || now < fx.wake.y || now < fx.waves[0].z {
        *fx = LightState {
            run: state.run,
            ..default()
        };
    }
    let changed = !pings.is_empty() || fx.above != (pos.y >= SURFACE) || fx.next == 0.;
    for ping in &pings {
        fx.waves.rotate_right(1);
        fx.waves[0] = Vec4::new(ping.center.x, ping.center.y, now, 1.);
    }
    let above = pos.y >= SURFACE;
    if above != fx.above {
        fx.wake = Vec4::new(pos.x, now, 1., 0.);
        fx.above = above;
    }
    let deep = ((-pos.y - 20.) / 110.).clamp(0., 1.);
    let water = Vec4::new(pos.x, pos.y, deep, dive.vision());
    // Skip redundant material uploads near the surface. Animation is
    // evaluated on the GPU using the same wrapped Bevy clock.
    if !changed
        && (time.elapsed_secs() < fx.next
            || (deep == 0. && fx.previous.z == 0. && water.w == fx.previous.w))
    {
        return;
    }
    fx.next = time.elapsed_secs() + 0.027;
    fx.previous = water;
    for (_, mat) in reef.iter_mut() {
        mat.water = water;
        mat.echoes = fx.waves;
        mat.wake = fx.wake;
    }
    for (_, mat) in skins.iter_mut() {
        mat.light = Vec4::new(deep, dive.vision(), fx.waves[0].z, fx.waves[0].w);
    }
}

pub fn strength(kind: u8) -> u8 {
    match kind {
        b'O' => 8,
        b'L' => 4,
        b'P' => 3,
        b'H' => 2,
        _ => 1,
    }
}
pub fn hunt(
    x: &mut Transform,
    foe: &mut Enemy,
    dive: &mut Dive,
    velocity: &mut Velocity,
    gap: Vec2,
    clock: f32,
    dt: f32,
    walls: &Query<(&Transform, &WorldSolid), Without<Player>>,
) {
    let here = x.translation.truncate();
    let phase = clock * 2.5 + foe.home.x;
    let dist = gap.length();
    let octopus = foe.species == b'O';
    let puffer = foe.species == b'P';
    let sees = dist < 16. && clear_path(here, here + gap, walls);
    foe.stun = (foe.stun - dt).max(0.);
    let free = foe.stun <= 0.;
    let direction = gap.normalize_or_zero();
    let lunge = phase.sin().max(0.).powi(6);
    let drift = Vec2::new(1.25 * (phase * 0.5).cos(), 0.66 * phase.sin());
    let target = if !free {
        Vec2::ZERO
    } else if sees && !octopus && (here + gap).distance(foe.home) < 16. {
        direction * if puffer { 3.1 } else { 4.5 + lunge * 11. }
    } else {
        (foe.home + drift - here).clamp_length_max(3.8)
    };
    foe.speed = foe.speed.lerp(target, 1. - (-6. * dt).exp());
    let mut next = here + foe.speed * dt;
    for (wall, half) in walls {
        let delta = next - wall.translation.truncate();
        let overlap = half.0 + Vec2::splat(if octopus { 3. } else { 1.5 }) - delta.abs();
        if overlap.min_element() > 0. {
            let k = usize::from(overlap.y < overlap.x);
            next[k] += overlap[k] * delta[k].signum();
            foe.speed[k] = 0.;
        }
    }
    x.translation = next.extend(0.);
    let grow = if puffer && sees {
        1. + 0.84 * (1. - dist / 9.).clamp(0., 1.)
    } else {
        1.
    };
    let size = grow * (1. + 0.043 * phase.cos()) * if free { 1. } else { 0.90 };
    x.scale = x.scale.lerp(Vec3::splat(size), 1. - (-9. * dt).exp());
    let yaw = if !octopus && foe.speed.x < 0. {
        std::f32::consts::PI
    } else {
        0.
    };
    x.rotation = x.rotation.slerp(
        Quat::from_rotation_y(yaw) * Quat::from_rotation_z(phase.cos() * 0.086),
        1. - (-9. * dt).exp(),
    );
    if !sees || !free || dive.shield > 0. || (puffer && dive.venom > 0.) {
        return;
    }
    if octopus && dist < 12. {
        velocity.0 -= direction * (18. + 85. * lunge) * dt;
    }
    if dist
        < (if octopus {
            4.7
        } else if puffer {
            3.3
        } else {
            2.65
        })
        && dive.hurt <= 0.
    {
        foe.stun = 1.1;
        dive.hurt = 1.45;
        velocity.0 = direction * 14.;
        if puffer {
            dive.venom = 7.;
            dive.tell("Prism venom   /   T toggles visuals");
        } else {
            dive.health -= if octopus { 0.43 } else { 0.28 };
            dive.tell(if octopus {
                "Kraken   /   Ping to break its pull"
            } else {
                "Lantern eel   /   Dash out of reach"
            });
        }
    }
}

#[derive(Component)]
struct Arm {
    base: f32,
    index: f32,
}
#[derive(Resource)]
struct EelTail(Handle<Mesh>, Vec<[f32; 3]>);
#[derive(Component)]
struct Drifter {
    base: Vec3,
    phase: f32,
}
fn undulate(
    time: Res<Time>,
    tail: Res<EelTail>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(&mut Transform, Option<&Arm>, Option<&Drifter>), Or<(With<Arm>, With<Drifter>)>>,
) {
    let t = time.elapsed_secs();
    if let Some(mut mesh) = meshes.get_mut(&tail.0)
        && let Some(bevy::mesh::VertexAttributeValues::Float32x3(verts)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for (p, base) in verts.iter_mut().zip(&tail.1) {
            let u = (-base[0] - 0.72) / 4.9;
            p[1] = base[1] + u * (t * 4.1 - u * 6.).sin() * 1.03;
        }
    }
    for (mut tr, arm, drift) in &mut q {
        if let Some(arm) = arm {
            let wave = t * 2.8 + arm.index * 0.79;
            tr.rotation = Quat::from_rotation_z(arm.base + 0.17 * wave.sin())
                * Quat::from_rotation_y(0.21 * wave.cos());
            tr.scale.y = 0.96 + 0.15 * (wave * 0.84).cos();
        }
        if let Some(d) = drift {
            tr.translation = d.base
                + Vec3::new(
                    1.5 * (d.phase + t * 0.55).sin(),
                    2. * (d.phase + t * 0.42).cos(),
                    0.,
                );
            tr.rotation = Quat::from_rotation_z(0.24 * (t + d.phase).cos());
        }
    }
}

fn spawn_abyss(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let orb = meshes.add(Sphere::new(1.).mesh().uv(20, 12));
    let spike = meshes.add(geometry::octahedron(1.));
    let arm = meshes.add(geometry::kraken_arm());
    let lure = meshes.add(geometry::lure());
    let tail = meshes.add(geometry::eel_tail());
    let positions = meshes
        .get(&tail)
        .unwrap()
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .to_vec();
    commands.insert_resource(EelTail(tail.clone(), positions));
    let fin = meshes.add(geometry::tapered_fin(
        &[(0., 0.), (-0.96, 0.83), (-0.61, 0.), (-0.83, -0.7)],
        0.1,
    ));
    let fang = meshes.add(Cone::new(0.13, 0.64));
    let ring = meshes.add(Annulus::new(0.9, 1.).mesh().resolution(40));
    let mut paint = |r, g, b, glow| {
        mats.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            emissive: LinearRgba::rgb(r * glow, g * glow, b * glow),
            fog_enabled: false,
            perceptual_roughness: 0.68,
            ..default()
        })
    };
    let purple = paint(0.24, 0.043, 0.29, 0.056);
    let ink = paint(0.05, 0.012, 0.11, 0.);
    let flesh = paint(0.52, 0.072, 0.23, 0.095);
    let yellow = paint(1., 0.55, 0.04, 0.89);
    let skin = paint(0.23, 0.51, 0.14, 0.17);
    let lime = paint(0.59, 1., 0.13, 0.81);
    let teal = paint(0.023, 0.22, 0.28, 0.16);
    let ice = paint(0.13, 0.96, 1., 0.96);
    let pink = paint(0.95, 0.18, 0.65, 0.83);
    let violet = paint(0.52, 0.14, 1., 0.8);
    let shine = meshes.add(Rectangle::new(1., 1.));
    let haze = mats.add(StandardMaterial {
        base_color_texture: Some(crate::materials::halo(&mut images)),
        base_color: Color::srgba(0.84, 0.09, 0.64, 0.54),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, x, y, z, w, h, d, a| {
        (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(x, y, z)
                .with_scale(Vec3::new(w, h, d))
                .with_rotation(Quat::from_rotation_z(a)),
        )
    };
    for (i, pos) in VAULTS.iter().enumerate() {
        commands
            .spawn((
                Cache(1 << i),
                Visibility::Hidden,
                Transform::from_translation((*pos + Vec2::X * 5.).extend(0.)),
            ))
            .with_children(|p| {
                p.spawn(part(&shine, &haze, 0., 0., -0.8, 11., 11., 1., 0.));
                for j in 0..3 {
                    p.spawn(part(
                        &spike,
                        &violet,
                        0.,
                        0.,
                        0.,
                        0.46,
                        1.6,
                        0.34,
                        j as f32 * 1.047,
                    ));
                }
                p.spawn(part(&ring, &pink, 0., 0., 0., 1.25, 1.25, 1., 0.));
                p.spawn(part(&orb, &ice, 0., 0., 0.29, 0.38, 0.38, 0.24, 0.));
            });
    }
    for (kind, x, y) in [
        (b'P', -65., -16.5),
        (b'P', -64., -76.5),
        (b'P', 16., -96.5),
        (b'P', 70., -116.5),
        (b'L', -14., -76.5),
        (b'L', -38., -116.5),
        (b'L', 26., -136.5),
        (b'O', 6., -131.5),
    ] {
        commands
            .spawn((
                Enemy {
                    home: Vec2::new(x, y),
                    species: kind,
                    hp: strength(kind),
                    stun: 0.,
                    speed: Vec2::ZERO,
                },
                Transform::from_xyz(x, y, 0.),
                Visibility::Visible,
            ))
            .with_children(|p| match kind {
                b'O' => {
                    p.spawn(part(&shine, &haze, 0., 0., -2.7, 17., 17., 1., 0.));
                    for j in 0..8 {
                        let f = j as f32;
                        let a = (f - 3.5) * 0.49;
                        p.spawn((
                            part(
                                &arm,
                                if j % 3 == 0 { &flesh } else { &purple },
                                a.sin() * 1.24,
                                -0.55,
                                0.38 - (f - 3.5).abs() * 0.27,
                                1.,
                                1.,
                                1.,
                                a,
                            ),
                            Arm { index: f, base: a },
                        ))
                        .with_children(|q| {
                            for i in 1..10 {
                                let u = i as f32 / 11.;
                                let r = 0.16 - 0.12 * u;
                                q.spawn(part(
                                    &orb,
                                    if i % 3 == 0 { &pink } else { &flesh },
                                    0.93 * (u * 5.5).sin() * u,
                                    -6.4 * u + 1.42 * u.powi(6),
                                    0.23 * (u * 7.).sin() + 0.47 - 0.41 * u,
                                    r,
                                    r * 1.45,
                                    r,
                                    0.,
                                ));
                            }
                        });
                    }
                    p.spawn(part(&orb, &purple, 0., 1.44, -0.14, 2.2, 2.91, 1.69, 0.));
                    p.spawn(part(&orb, &purple, 0., 0., 0.26, 2.38, 1.53, 1.73, 0.));
                    for sign in [-1., 1.] {
                        for j in 0..5 {
                            let f = j as f32;
                            p.spawn(part(
                                &spike,
                                &flesh,
                                sign * (1.95 - f * 0.21),
                                1.1 + f * 0.6,
                                0.,
                                0.29,
                                1.,
                                0.26,
                                -sign * 0.85,
                            ));
                            p.spawn(part(
                                &orb,
                                &pink,
                                sign * (1.46 - f * 0.23),
                                1.45 + 0.34 * f,
                                1.32,
                                0.105,
                                0.15,
                                0.09,
                                sign * 0.27,
                            ));
                        }
                        p.spawn(part(
                            &orb,
                            &ink,
                            sign * 1.19,
                            0.16,
                            1.66,
                            0.93,
                            0.65,
                            0.33,
                            sign * 0.34,
                        ));
                        p.spawn(part(
                            &orb,
                            &yellow,
                            sign * 1.21,
                            0.16,
                            1.94,
                            0.71,
                            0.44,
                            0.19,
                            sign * 0.34,
                        ));
                        p.spawn(part(
                            &orb,
                            &ink,
                            sign * 1.17,
                            0.16,
                            2.12,
                            0.43,
                            0.12,
                            0.06,
                            sign * 0.34,
                        ));
                        p.spawn(part(
                            &orb,
                            &flesh,
                            sign * 1.15,
                            0.77,
                            1.95,
                            1.08,
                            0.19,
                            0.22,
                            sign * 0.41,
                        ));
                    }
                    p.spawn(part(&orb, &ink, 0., -0.98, 1.78, 0.66, 0.67, 0.31, 0.));
                    for j in 0..12 {
                        let a = j as f32 * 0.5236;
                        p.spawn(part(
                            &fang,
                            &yellow,
                            0.46 * a.sin(),
                            -0.98 - 0.46 * a.cos(),
                            2.,
                            0.74,
                            0.55,
                            0.87,
                            a,
                        ));
                    }
                }
                b'P' => {
                    p.spawn(part(&orb, &skin, 0., 0., 0., 1.11, 1.07, 0.96, 0.));
                    p.spawn(part(&orb, &lime, 0.07, -0.45, 0., 0.94, 0.63, 0.89, 0.));
                    p.spawn(part(&fin, &violet, -0.96, 0., 0., 0.9, 0.87, 0.8, 0.));
                    for i in 0..18 {
                        let a = i as f32 * 0.34907;
                        p.spawn(part(
                            &fang,
                            if i % 2 == 0 { &lime } else { &pink },
                            -1.17 * a.sin(),
                            1.17 * a.cos(),
                            0.,
                            1.12,
                            1.04,
                            1.,
                            a,
                        ));
                    }
                    for sign in [-1., 1.] {
                        p.spawn(part(
                            &orb,
                            &ink,
                            0.61,
                            0.18,
                            sign * 0.75,
                            0.42,
                            0.44,
                            0.2,
                            0.,
                        ));
                        p.spawn(part(
                            &orb,
                            &yellow,
                            0.61,
                            0.18,
                            sign * 0.9,
                            0.32,
                            0.31,
                            0.15,
                            0.,
                        ));
                        p.spawn(part(
                            &orb,
                            &ink,
                            0.67,
                            0.19,
                            sign * 1.04,
                            0.19,
                            0.21,
                            0.08,
                            0.,
                        ));
                        p.spawn(part(
                            &orb,
                            &pink,
                            1.04,
                            -0.2,
                            0.,
                            0.19,
                            0.11,
                            0.29,
                            sign * 0.43,
                        ));
                        for j in 0..9 {
                            let a = j as f32 * 2.4;
                            p.spawn(part(
                                &orb,
                                &violet,
                                -0.34 + 0.42 * a.cos(),
                                0.53 * a.sin(),
                                sign * 0.87,
                                0.108,
                                0.11,
                                0.08,
                                0.,
                            ));
                        }
                    }
                }
                _ => {
                    p.spawn(part(&orb, &teal, 0., 0.1, 0., 1.46, 0.96, 0.73, 0.));
                    p.spawn(part(&orb, &ink, 0.93, -0.21, 0., 0.8, 0.66, 0.78, 0.));
                    for sign in [-1., 1.] {
                        p.spawn(part(
                            &orb,
                            &ice,
                            0.66,
                            0.56,
                            sign * 0.61,
                            0.23,
                            0.2,
                            0.18,
                            0.,
                        ));
                        for j in 0..7 {
                            let f = j as f32;
                            p.spawn(part(
                                &fang,
                                &ice,
                                0.59 + f * 0.17,
                                -0.22 + sign * (0.34 - f * 0.025),
                                0.73,
                                0.51,
                                0.56,
                                0.5,
                                if sign > 0. { 3.27 } else { -0.14 },
                            ));
                        }
                    }
                    p.spawn(part(&tail, &teal, 0., 0., 0., 1., 1., 1., 0.));
                    p.spawn(part(&lure, &teal, 0., 0., 0., 1., 1., 1., 0.));
                    for side in [-1., 1.] {
                        p.spawn(part(
                            &fin,
                            &teal,
                            -0.38,
                            -0.06,
                            0.5 * side,
                            1.,
                            0.64,
                            0.9,
                            0.78,
                        ));
                        for i in 0..5 {
                            let f = i as f32;
                            p.spawn(part(
                                &orb,
                                &ice,
                                0.12 - f * 0.18,
                                0.18 - f * 0.075,
                                0.72 * side,
                                0.049,
                                0.14,
                                0.046,
                                0.52,
                            ));
                        }
                    }
                    p.spawn(part(&orb, &ice, 1.98, 1.32, 0., 0.29, 0.29, 0.29, 0.));
                }
            });
    }
}

fn parallax(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<ReefMaterial>>,
    field: Res<OceanField>,
) {
    let mut paint = |r, g, b, k| {
        mats.add(ReefMaterial {
            tint: Vec4::new(r, g, b, k),
            field: field.0.clone(),
            water: Vec4::ZERO,
            echoes: [Vec4::ZERO; 3],
            wake: Vec4::ZERO,
        })
    };
    let colors = [
        paint(0.07, 0.21, 0.29, 0.81),
        paint(0.11, 0.24, 0.39, 0.97),
        paint(0.025, 0.064, 0.113, 0.56),
    ];
    let frond = meshes.add(geometry::kelp_blade(4.4, 0.16, 0.88));
    let fan = meshes.add(geometry::branch_coral());
    let spine = meshes.add(geometry::kraken_arm());
    let drift = meshes.add(geometry::medusa());
    for i in 0..146 {
        let f = i as f32;
        let x = -99. + (f * 39.43) % 186.;
        let y = -21. - (f * 13.77) % 127.;
        let z = [-23., -8.4, -5.5][i % 3];
        let size = 1. + 0.51 * (f * 3.71).sin();
        let m = if i % 3 == 0 {
            &drift
        } else if y < -78. {
            &spine
        } else {
            &frond
        };
        let pose = Transform::from_xyz(x, y, z)
            .with_scale(Vec3::splat(size * 1.46))
            .with_rotation(Quat::from_rotation_z(f.sin() * 0.56));
        let mut entity = commands.spawn((
            Mesh3d(m.clone()),
            MeshMaterial3d(colors[i % 2].clone()),
            pose,
        ));
        if i % 3 == 0 {
            entity.insert(Drifter {
                base: pose.translation,
                phase: f,
            });
        }
    }
    for (i, (p, c)) in crate::maze::cells().enumerate() {
        if c != b'#' || i % 2 == 0 || secret_at(p).is_some() {
            continue;
        }
        commands.spawn((
            Mesh3d(if i % 3 == 0 {
                frond.clone()
            } else {
                fan.clone()
            }),
            MeshMaterial3d(colors[2].clone()),
            Transform::from_xyz(p.x, p.y + 2.2, 2.7)
                .with_scale(Vec3::splat(if i % 3 == 0 { 0.82 } else { 2.88 }))
                .with_rotation(Quat::from_rotation_z((i as f32).cos() * 0.6)),
        ));
    }
}
