use crate::level::AirVent;
use crate::{RunState, WorldSolid};
use crate::{
    geometry,
    materials::{OceanField, SkinMaterial},
};
use bevy::prelude::*;

pub struct PlayerPlugin;
impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player)
            .add_systems(Update, (swim, animate_tail, breath_and_level).chain());
    }
}

#[derive(Component)]
pub struct Player;
#[derive(Component)]
pub struct Velocity(pub Vec2);
#[derive(Component)]
struct Skin {
    rest: Vec<[f32; 3]>,
    phase: f32,
    power: f32,
    glide: f32,
}
pub const SPAWN: Vec3 = Vec3::new(-14., 0., 0.);
pub const SCALE: f32 = 1.32;
pub const ROSTRUM: Vec3 = Vec3::new(145. / 64., -5. / 64., 0.);
#[derive(Component)]
pub struct Breath(pub f32);
#[derive(Component)]
pub struct DashState {
    pub cooldown: f32,
    pub active: f32,
}
#[derive(Component, Default)]
pub(crate) struct TrailEmitter(f32);
#[derive(Component)]
struct Spray {
    velocity: Vec2,
    life: f32,
}
#[derive(Component)]
pub struct Stroke {
    pub facing: f32,
    pitch: f32,
    bank: f32,
    bend: f32,
    yaw: f32,
    flight: Option<Flight>,
    recovery: f32,
}
impl Default for Stroke {
    fn default() -> Self {
        Self {
            facing: 1.,
            pitch: 0.,
            bank: 0.,
            bend: 0.,
            yaw: 0.,
            flight: None,
            recovery: 0.,
        }
    }
}
struct Flight {
    age: f32,
    duration: f32,
    launch_pitch: f32,
    flip_at: Option<f32>,
}
impl Stroke {
    pub fn can_flip(&self) -> bool {
        self.flight
            .as_ref()
            .is_some_and(|f| f.duration - f.age > 0.43 && f.flip_at.is_none())
    }
}
pub const SURFACE: f32 = 12.;
const GRAVITY: f32 = 21.;

#[derive(Resource)]
pub(crate) struct TrailAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    drop: Handle<Mesh>,
    foam: Handle<StandardMaterial>,
}

pub fn spawn_player(
    shared: Res<OceanField>,
    mut skins: ResMut<Assets<SkinMaterial>>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = geometry::dolphin_body();
    let rest = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .to_vec();
    let body = meshes.add(mesh);
    let eye_mesh = meshes.add(Sphere::new(0.049).mesh().uv(12, 8));
    let eye_glint_mesh = meshes.add(Sphere::new(0.013).mesh().uv(8, 5));
    let body_mat = skins.add(SkinMaterial {
        light: Vec4::ZERO,
        field: shared.0.clone(),
    });
    let eye_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.012, 0.035, 0.045),
        unlit: true,
        fog_enabled: false,
        perceptual_roughness: 0.18,
        ..default()
    });
    let eye_glint_mat = mats.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(0.18, 0.25, 0.25),
        unlit: true,
        ..default()
    });
    let trail_assets = TrailAssets {
        mesh: meshes.add(Rectangle::new(0.17, 0.17)),
        material: mats.add(crate::materials::bubble(&mut images)),
        drop: meshes.add(Circle::new(0.055)),
        foam: mats.add(StandardMaterial {
            base_color: Color::srgba(0.82, 0.99, 1., 0.84),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
    };
    commands.insert_resource(trail_assets);
    commands
        .spawn((
            Player,
            Velocity(Vec2::ZERO),
            Breath(1.0),
            DashState {
                cooldown: 0.0,
                active: 0.0,
            },
            Stroke::default(),
            TrailEmitter::default(),
            Transform::from_translation(SPAWN).with_scale(Vec3::splat(SCALE)),
            Visibility::Visible,
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(body),
                MeshMaterial3d(body_mat),
                Skin {
                    rest,
                    phase: 0.,
                    power: 0.,
                    glide: 0.,
                },
            ));
            for side in [-1.0, 1.0] {
                let z = side * 0.306;
                p.spawn((
                    Mesh3d(eye_mesh.clone()),
                    MeshMaterial3d(eye_mat.clone()),
                    Transform::from_xyz(1.46, 0.056, z),
                ));
                p.spawn((
                    Mesh3d(eye_glint_mesh.clone()),
                    MeshMaterial3d(eye_glint_mat.clone()),
                    Transform::from_xyz(1.47, 0.077, z + side * 0.044),
                ));
            }
        });
}

fn splash(commands: &mut Commands, assets: &TrailAssets, x: f32, carry: f32) {
    for i in 0..22 {
        let k = i as f32;
        let speed = 4.4 + 2.7 * (k * 1.741).sin();
        let angle = 0.36 + 1.13 * (k * 0.618).fract();
        let dir = if i % 2 == 0 { 1. } else { -1. };
        commands.spawn((
            Mesh3d(assets.drop.clone()),
            MeshMaterial3d(assets.foam.clone()),
            Transform::from_xyz(x + dir * 0.27, SURFACE, 0.7),
            Spray {
                life: 0.78,
                velocity: Vec2::new(
                    dir * speed * angle.cos() + carry * 0.22,
                    2.6 + speed * angle.sin(),
                ),
            },
        ));
    }
}

pub(crate) fn swim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    dive: Res<crate::maze::Dive>,
    mut q: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut DashState,
            &mut TrailEmitter,
            &mut Stroke,
        ),
        With<Player>,
    >,
    mut commands: Commands,
    trail_assets: Res<TrailAssets>,
    bubbles: Query<(), With<DashBubble>>,
    solids: Query<(&Transform, &WorldSolid), Without<Player>>,
    state: Res<RunState>,
) {
    let Ok((mut t, mut v, mut dash, mut emitter, mut stroke)) = q.single_mut() else {
        return;
    };
    if state.cleared {
        return;
    }
    let dt = time.delta_secs();
    dash.cooldown = (dash.cooldown - dt).max(0.0);
    dash.active = (dash.active - dt).max(0.0);
    let mut input = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        input.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        input.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        input.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        input.y -= 1.0;
    }
    let pad = pads.iter().next();
    if let Some(stick) = pad.map(Gamepad::left_stick).filter(|s| s.length() > 0.18) {
        input = stick;
    }
    let action = keys.any_just_pressed([KeyCode::Space, KeyCode::ShiftLeft, KeyCode::ShiftRight])
        || pad.is_some_and(|g| g.just_pressed(GamepadButton::South));
    let facing = stroke.facing;
    let request_flip = action && stroke.can_flip();
    let start = t.translation;
    let nose_before = t.transform_point(ROSTRUM);
    if let Some(flight) = stroke.flight.as_mut() {
        // The same launch impulse drives position, the dive angle and the
        // available time for a somersault. Air steering only changes drift.
        if request_flip {
            flight.flip_at = Some(flight.age);
        }
        flight.age += dt;
        let u = (flight.age / flight.duration).clamp(0., 1.);
        let flip = flight.flip_at.map_or(0., |start| {
            let t = ((flight.age - start) / (flight.duration - start)).clamp(0., 1.);
            std::f32::consts::TAU * t * t * (3. - 2. * t)
        });
        let pitch = flight.launch_pitch * (1. - 2. * u) - flip;
        t.translation.y += dt * (v.0.y - 0.5 * GRAVITY * dt);
        v.0.y -= GRAVITY * dt;
        v.0.x = (v.0.x + input.x * 3.5 * dt).clamp(-12., 12.);
        stroke.pitch = pitch;
        if t.translation.y <= SURFACE && v.0.y < 0. {
            stroke.flight = None;
            stroke.pitch = pitch.sin().atan2(pitch.cos());
            stroke.recovery = 0.26;
            v.0.y *= 0.76;
            for i in 0..10.min(32usize.saturating_sub(bubbles.iter().count())) {
                let a = i as f32 * 2.4;
                let p = Vec3::new(
                    t.translation.x + a.cos() * 0.55,
                    SURFACE - 0.22 * i as f32,
                    0.65,
                );
                commands.spawn((
                    DashBubble {
                        life: 0.48 + 0.26 * a.sin(),
                    },
                    Mesh3d(trail_assets.mesh.clone()),
                    MeshMaterial3d(trail_assets.material.clone()),
                    Transform::from_translation(p),
                ));
            }
        }
    } else {
        stroke.recovery = (stroke.recovery - dt).max(0.);
        if action && dash.cooldown <= 0. {
            dash.active = 0.24;
            dash.cooldown = 0.68;
            v.0 = input.try_normalize().unwrap_or(
                (t.rotation * Vec3::X)
                    .truncate()
                    .normalize_or(Vec2::X * facing),
            ) * if dive.rush > 0. { 42. } else { 34. };
        }
        if stroke.recovery > 0. {
            input.y = input.y.min(0.);
        }
        // Preserve glide on release, bite into turns, and let the dash
        // shed momentum continuously instead of clamping it at timeout.
        let drive = input.clamp_length_max(1.);
        let speed = if dive.rush > 0. { 24. } else { 16.5 };
        let turn = 1. - drive.dot(v.0.normalize_or_zero());
        let drag = if drive == Vec2::ZERO {
            1.65
        } else if dash.active > 0. {
            1.7 + turn * 3.
        } else {
            5.1 + turn * 2.1
        };
        let old = v.0;
        let blend = 1. - (-drag * dt).exp();
        let next = old.lerp(drive * speed, blend);
        // Carry part of the forward impulse into a curved turn.
        let carry = (1. - turn).max(0.) * old.length().min(speed);
        v.0 = next.normalize_or_zero() * next.length().max(carry * drive.length());
        let bend = old.normalize_or_zero().perp_dot(drive) * stroke.facing;
        stroke.bend += (bend - stroke.bend) * (1. - (-8. * dt).exp());
        t.translation.y += v.0.y * dt;
        if v.0.x.abs() > 0.95 {
            stroke.facing = v.0.x.signum();
        }
        let pitch = if v.0.length() > 0.6 {
            v.0.y.atan2(v.0.x.abs())
        } else {
            0.
        };
        let pitch = pitch * (v.0.length() / 3.).min(1.);
        let turn = pitch - stroke.pitch;
        stroke.pitch += turn * (1. - (-12. * dt).exp());
        stroke.bank += (turn.clamp(-0.42, 0.42) - stroke.bank) * (1. - (-6. * dt).exp());
        if t.translation.y >= SURFACE && v.0.y > 0. {
            t.translation.y = SURFACE;
            let boost = dash.active > 0.;
            v.0.y = if boost {
                17.
            } else {
                (v.0.y + 3.6).clamp(9., 14.)
            };
            v.0.x = stroke.facing * v.0.x.abs().clamp(4.2, 10.);
            stroke.pitch = v.0.y.atan2(v.0.x.abs());
            stroke.flight = Some(Flight {
                age: 0.,
                duration: 2. * v.0.y / GRAVITY,
                launch_pitch: stroke.pitch,
                flip_at: keys.pressed(KeyCode::Space).then_some(0.),
            });
            dash.active = 0.;
            splash(&mut commands, &trail_assets, t.translation.x, v.0.x);
        }
    }
    t.translation.x += v.0.x * dt;
    // Resolve long boosts in short steps, including after a slow frame.
    // Keep motion tangent to a wall so diagonal steering slides around corners.
    let displacement = t.translation - start;
    let steps = (displacement.length() / 0.62).ceil().max(1.) as usize;
    let mut step = displacement / steps as f32;
    t.translation = start;
    for _ in 0..steps {
        t.translation += step;
        for (solid, half) in &solids {
            let offset = (t.translation - solid.translation).truncate();
            let overlap = half.0 + Vec2::new(0.83, 0.63) - offset.abs();
            if overlap.min_element() > 0. {
                let k = usize::from(overlap.y <= overlap.x);
                t.translation[k] += offset[k].signum() * overlap[k];
                v.0[k] = 0.;
                step[k] = 0.;
            }
        }
        if t.translation.y > -11.5 {
            t.translation.x = t.translation.x.clamp(-34., 34.);
        }
        if state.glyphs < 3
            && (t.translation.y + 0.8).abs() < 4.5
            && (t.translation.x - 27.).abs() < 3.
        {
            t.translation.x = if t.translation.x < 27. { 24. } else { 30. };
            v.0.x = 0.;
            step.x = 0.;
        }
    }
    let yaw = if stroke.facing < 0. {
        std::f32::consts::PI
    } else {
        0.
    };
    stroke.yaw += (yaw - stroke.yaw) * (1. - (-14. * dt).exp());
    let goal = Quat::from_rotation_y(stroke.yaw)
        * Quat::from_rotation_z(stroke.pitch)
        * Quat::from_rotation_x(stroke.bank);
    let response = if stroke.flight.is_some() { 52. } else { 23. };
    t.rotation = t.rotation.slerp(goal, 1. - (-response * dt).exp());
    let nose = t.transform_point(ROSTRUM);
    if nose_before.y >= SURFACE && nose.y < SURFACE && v.0.y < -4. {
        splash(&mut commands, &trail_assets, nose.x, v.0.x);
    }
    let underwater = stroke.flight.is_none() && stroke.recovery <= 0.;
    let bubble_interval = if dash.active > 0. || dive.rush > 0. {
        0.015
    } else {
        0.048
    };
    emitter.0 += dt;
    if underwater
        && v.0.length() > 2.0
        && emitter.0 >= bubble_interval
        && bubbles.iter().count() < 27
    {
        let behind = (t.rotation
            * Vec3::new(-2.32, -0.44 + 0.34 * (time.elapsed_secs() * 11.).sin(), 0.))
        .truncate();
        let p = t.translation + behind.extend(0.0) + Vec3::Z * 0.32;
        commands.spawn((
            DashBubble { life: 0.48 },
            Mesh3d(trail_assets.mesh.clone()),
            MeshMaterial3d(trail_assets.material.clone()),
            Transform::from_translation(p)
                .with_scale(Vec3::splat(0.65 + (v.0.length() / 22.0).min(0.45))),
        ));
        emitter.0 = 0.0;
    }
}

#[derive(Component)]
pub(crate) struct DashBubble {
    life: f32,
}
fn animate_tail(
    time: Res<Time>,
    mut skin: Query<(&Mesh3d, &mut Skin)>,
    mut meshes: ResMut<Assets<Mesh>>,
    players: Query<(&Velocity, &Stroke), With<Player>>,
    mut spray: Query<(Entity, &mut Spray, &mut Transform), Without<DashBubble>>,
    mut bubbles: Query<(Entity, &mut DashBubble, &mut Transform)>,
    mut commands: Commands,
) {
    for (e, mut drop, mut transform) in &mut spray {
        let dt = time.delta_secs();
        drop.life -= dt;
        drop.velocity.y -= 27. * dt;
        transform.translation += drop.velocity.extend(0.) * dt;
        transform.rotation = Quat::from_rotation_z(drop.velocity.to_angle());
        transform.scale = Vec3::new(1. + drop.velocity.length() * 0.26, 0.63, 1.)
            * (drop.life * 4.).clamp(0., 1.);
        if drop.life <= 0. || transform.translation.y < SURFACE {
            commands.entity(e).despawn();
        }
    }
    let Ok((velocity, stroke)) = players.single() else {
        return;
    };
    let speed = velocity.0.length();
    let airborne = stroke.flight.is_some();
    for (handle, mut body) in &mut skin {
        let power = if airborne { 0. } else { (speed / 17.).min(1.) };
        body.power += (power - body.power) * (1. - (-7. * time.delta_secs()).exp());
        let glide_target = if airborne { 1. } else { 0. };
        body.glide += (glide_target - body.glide) * (1. - (-10. * time.delta_secs()).exp());
        body.phase += time.delta_secs() * (2.3 + 7.2 * body.power);
        let Some(mut mesh) = meshes.get_mut(&handle.0) else {
            continue;
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        for (v, p) in vertices.iter_mut().zip(&body.rest) {
            // Flex from the ribcage through the peduncle. The tip follows
            // the stroke with a phase lag and a shorter lever on the upstroke.
            let u = ((0.65 - p[0]) / 3.1).clamp(0., 1.);
            let beat = (body.phase - 4.15 * u).sin();
            let wave = u * u * (3. - 2. * u);
            let curve = if airborne {
                0.
            } else {
                stroke.bend * 0.97 * wave
            };
            let lift = 0.86 * body.glide + 0.78 * body.power * (1. - body.glide);
            v[1] = p[1] + curve + u * u * lift + wave * beat * (0.104 + body.power * 0.72);
            v[1] += 0.058 * (body.phase - 1.8 * u).sin() * body.power * (1. - u);
            v[0] = p[0] + u * u * body.power * (0.16 * beat * beat - 0.17);
            v[2] = p[2] + u * u * stroke.bank * 0.43;
        }
    }
    for (e, mut b, mut t) in &mut bubbles {
        b.life -= time.delta_secs();
        t.translation.y += time.delta_secs() * 0.92;
        t.scale = Vec3::splat((b.life * 3.).clamp(0., 1.));
        if b.life <= 0.0 || t.translation.y >= SURFACE {
            commands.entity(e).despawn();
        }
    }
}

fn breath_and_level(
    time: Res<Time>,
    mut q: Query<(&Transform, &mut Breath), With<Player>>,
    vents: Query<&Transform, With<AirVent>>,
    mut state: ResMut<RunState>,
) {
    let Ok((t, mut breath)) = q.single_mut() else {
        return;
    };
    if state.cleared {
        return;
    }
    if t.translation.y >= SURFACE
        || vents
            .iter()
            .any(|v| v.translation.truncate().distance(t.translation.truncate()) < 1.8)
    {
        breath.0 = 1.0;
    } else {
        breath.0 = (breath.0 - time.delta_secs() * 0.019).max(0.0);
    }
    state.elapsed += time.delta_secs();
}
