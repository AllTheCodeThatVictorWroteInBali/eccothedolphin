use crate::{
    RunState, WorldSolid,
    maze::{Dive, Enemy, clear_path},
    player::{Player, ROSTRUM},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};

#[derive(SystemSet, Debug, Clone, Hash, Eq, PartialEq)]
pub struct Echoes;
pub struct SonarPlugin;
impl Plugin for SonarPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Pulse>::default())
            .add_systems(Startup, build_wave)
            .add_systems(
                Update,
                (spawn_ping, update_pings)
                    .chain()
                    .in_set(Echoes)
                    .after(crate::player::swim),
            );
    }
}

#[derive(Component)]
pub struct SonarTarget {
    pub activated: bool,
}
#[derive(Component)]
pub struct Ping {
    pub age: f32,
    pub center: Vec2,
    hit: Vec<Entity>,
    run: u32,
}
#[derive(Resource)]
struct Wave(Handle<Mesh>);

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Pulse {
    #[uniform(0)]
    envelope: Vec4,
}
impl Material for Pulse {
    fn fragment_shader() -> ShaderRef {
        "shaders/sonar.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
}

// Three narrow strips leave the centre empty. UVs carry the distance
// across each wave and the strength of the forward lobe.
fn build_wave(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut positions = vec![];
    let mut uvs = vec![];
    for r in [0.23, 0.59, 1.] {
        for i in 0..96 {
            for (j, w) in [(0, -1.), (0, 1.), (1, 1.), (0, -1.), (1, 1.), (1, -1.)] {
                let a = (i + j) as f32 * std::f32::consts::TAU / 96.;
                let (y, x) = a.sin_cos();
                let radius = r * (1. + 0.125 * w);
                positions.push([radius * x, radius * y, 0.]);
                uvs.push([w, 0.135 + 0.865 * x.max(0.).powi(3)]);
            }
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; positions.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    commands.insert_resource(Wave(meshes.add(mesh)));
}

fn spawn_ping(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    wave: Res<Wave>,
    mut mats: ResMut<Assets<Pulse>>,
    player: Query<&Transform, With<Player>>,
    time: Res<Time>,
    pads: Query<&Gamepad>,
    mut dive: ResMut<Dive>,
    walls: Query<(&Transform, &WorldSolid), Without<Player>>,
    state: Res<RunState>,
) {
    dive.cooldown = (dive.cooldown - time.delta_secs()).max(0.);
    if state.cleared
        || dive.cooldown > 0.
        || !(keys.any_pressed([KeyCode::KeyE, KeyCode::KeyF])
            || pads.iter().any(|g| g.pressed(GamepadButton::West)))
    {
        return;
    }
    let Ok(p) = player.single() else { return };
    let nose = p.transform_point(ROSTRUM);
    let origin = if clear_path(p.translation.truncate(), nose.truncate(), &walls) {
        nose
    } else {
        p.translation
    };
    let dir = p.rotation * Vec3::X;
    dive.cooldown = 0.38;
    commands.spawn((
        Ping {
            age: 0.,
            center: origin.truncate(),
            hit: vec![],
            run: state.run,
        },
        Mesh3d(wave.0.clone()),
        MeshMaterial3d(mats.add(Pulse {
            envelope: Vec4::ONE,
        })),
        Transform::from_translation(origin.truncate().extend(0.08))
            .with_rotation(Quat::from_rotation_z(dir.y.atan2(dir.x))),
    ));
}

fn update_pings(
    mut commands: Commands,
    time: Res<Time>,
    mut pings: Query<
        (Entity, &mut Ping, &mut Transform, &MeshMaterial3d<Pulse>),
        (Without<SonarTarget>, Without<WorldSolid>, Without<Enemy>),
    >,
    mut targets: Query<
        (
            &Transform,
            &mut SonarTarget,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<Ping>,
    >,
    mut foes: Query<(Entity, &Transform, &mut Enemy)>,
    walls: Query<(&Transform, &WorldSolid), Without<Player>>,
    mut dive: ResMut<Dive>,
    mut waves: ResMut<Assets<Pulse>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<RunState>,
) {
    for (entity, mut ping, mut t, handle) in &mut pings {
        if ping.run != state.run || state.cleared {
            commands.entity(entity).despawn();
            continue;
        }
        ping.age = (ping.age + time.delta_secs()).min(0.8);
        let radius = ping.age * 21.;
        t.scale = Vec3::new(radius, radius, 1.);
        if let Some(mut m) = waves.get_mut(handle) {
            m.envelope.x = 1. - (ping.age / 0.8).powi(2);
        }
        for (id, foe_t, mut enemy) in &mut foes {
            let at = foe_t.translation.truncate();
            if enemy.hp > 0
                && ping.center.distance(at) <= radius + 1.1
                && !ping.hit.contains(&id)
                && clear_path(ping.center, at, &walls)
            {
                ping.hit.push(id);
                enemy.hp -= 1;
                enemy.stun = match enemy.species {
                    b'O' => 0.16,
                    b'L' => 0.29,
                    b'P' => 0.18,
                    _ => 0.65,
                };
                if enemy.species == b'O' {
                    dive.tell(if enemy.hp == 0 {
                        "Kraken vanquished"
                    } else {
                        "Kraken   /   Keep firing"
                    });
                }
            }
        }
        for (target_t, mut target, material) in &mut targets {
            if !target.activated
                && t.translation
                    .truncate()
                    .distance(target_t.translation.truncate())
                    <= radius + 0.65
                && clear_path(ping.center, target_t.translation.truncate(), &walls)
            {
                target.activated = true;
                dive.tell(if state.glyphs == 2 {
                    "Gate open   /   Return to the eastern arch"
                } else {
                    "Shrine awakened"
                });
                state.glyphs = (state.glyphs + 1).min(3);
                if let Some(mut m) = mats.get_mut(material) {
                    m.base_color = Color::srgb(0.08, 0.8, 0.95);
                    m.emissive = LinearRgba::rgb(0.2, 1.4, 2.0);
                }
            }
        }
        if ping.age >= 0.8 {
            commands.entity(entity).despawn();
        }
    }
}
