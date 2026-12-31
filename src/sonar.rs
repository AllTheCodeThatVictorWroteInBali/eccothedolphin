use crate::{
    RunState,
    player::{Player, ROSTRUM},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};

pub struct SonarPlugin;
impl Plugin for SonarPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Pulse>::default())
            .add_systems(Startup, build_wave)
            .add_systems(Update, (spawn_ping, update_pings).chain());
    }
}

#[derive(Component)]
pub struct SonarTarget {
    pub activated: bool,
}
#[derive(Component)]
struct Ping(f32);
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
                uvs.push([w, 0.032 + 0.968 * x.max(0.).powi(3)]);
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
    pings: Query<(), With<Ping>>,
    state: Res<RunState>,
) {
    if state.cleared
        || !keys.any_just_pressed([KeyCode::KeyE, KeyCode::KeyF])
        || pings.iter().count() >= 3
    {
        return;
    }
    let Ok(p) = player.single() else { return };
    let origin = p.transform_point(ROSTRUM);
    let dir = p.rotation * Vec3::X;
    commands.spawn((
        Ping(0.),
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
        Without<SonarTarget>,
    >,
    mut targets: Query<
        (
            &Transform,
            &mut SonarTarget,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<Ping>,
    >,
    mut waves: ResMut<Assets<Pulse>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<RunState>,
) {
    for (entity, mut ping, mut t, handle) in &mut pings {
        ping.0 = (ping.0 + time.delta_secs()).min(0.8);
        let radius = ping.0 * 18.;
        t.scale = Vec3::new(radius, radius, 1.);
        if let Some(mut m) = waves.get_mut(handle) {
            m.envelope.x = 1. - (ping.0 / 0.8).powi(2);
        }
        for (target_t, mut target, material) in &mut targets {
            if !target.activated
                && t.translation
                    .truncate()
                    .distance(target_t.translation.truncate())
                    <= radius + 0.65
            {
                target.activated = true;
                state.glyphs = (state.glyphs + 1).min(3);
                if let Some(mut m) = mats.get_mut(material) {
                    m.base_color = Color::srgb(0.08, 0.8, 0.95);
                    m.emissive = LinearRgba::rgb(0.2, 1.4, 2.0);
                }
            }
        }
        if ping.0 >= 0.8 {
            commands.entity(entity).despawn();
        }
    }
}
