mod geometry;
mod hud;
mod level;
mod materials;
mod player;
mod sonar;

use bevy::{
    diagnostic::FrameTimeDiagnosticsPlugin,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    prelude::*,
    window::PresentMode,
};

#[derive(Resource, Default)]
pub struct RunState {
    pub glyphs: u8,
    pub cleared: bool,
    pub elapsed: f32,
    pub debug: bool,
}

#[derive(Component)]
pub struct WorldSolid(pub Vec2);

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.015, 0.12, 0.22)))
        // Bound shadow work to one cascade for lit meshes.
        .insert_resource(DirectionalLightShadowMap { size: 1024 })
        .insert_resource(RunState::default())
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    // Cargo runs from the project directory. A distributed binary can also
                    // use an assets folder beside the executable.
                    file_path: if std::path::Path::new("assets/shaders/water.wgsl").is_file() {
                        std::env::current_dir()
                            .unwrap()
                            .join("assets")
                            .to_string_lossy()
                            .into_owned()
                    } else {
                        "assets".into()
                    },
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "The Sunken Arch".into(),
                        resolution: bevy::window::WindowResolution::new(1280, 720)
                            .with_scale_factor_override(1.0),
                        present_mode: PresentMode::AutoVsync,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_systems(PreStartup, materials::bake_field)
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, capture.after(bevy::input::InputSystems))
        .add_systems(Update, (follow_player, ocean_tint))
        .add_plugins((
            MaterialPlugin::<materials::ReefMaterial>::default(),
            MaterialPlugin::<materials::SkinMaterial>::default(),
            level::LevelPlugin,
            player::PlayerPlugin,
            sonar::SonarPlugin,
            hud::HudPlugin,
        ))
        .run();
}

fn follow_player(
    time: Res<Time>,
    player: Query<(&Transform, &player::Velocity, &player::Stroke), With<player::Player>>,
    mut camera: Query<&mut Transform, (With<Camera3d>, Without<player::Player>)>,
) {
    let (Ok((p, v, stroke)), Ok(mut c)) = (player.single(), camera.single_mut()) else {
        return;
    };
    // Lead the rise, then keep the horizon in view at the crest.
    let rise = ((p.translation.y - 4.) / 8.).clamp(0., 1.);
    let lead = v.0.y.clamp(-5., 12.) * 0.19 * rise;
    let target = Vec3::new(
        p.translation.x + 0.55 * stroke.facing,
        (p.translation.y * 0.93 + 1.8 + lead).min(17.45),
        18. + 1.8 * rise,
    );
    c.translation = c
        .translation
        .lerp(target, 1. - (-(3.2 + rise * 3.) * time.delta_secs()).exp());
    let look_target = Vec3::new(c.translation.x, c.translation.y - 2.0, -2.0);
    c.look_at(look_target, Vec3::Y);
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        // A broad, restrained fill keeps the cave readable without costly
        // screen-space ambient occlusion on the Pi target.
        AmbientLight {
            color: Color::srgb(0.22, 0.52, 0.62),
            brightness: 115.0,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            ..default()
        }),
        DistanceFog {
            color: Color::srgb(0.08, 0.31, 0.43),
            directional_light_color: Color::NONE,
            directional_light_exponent: 8.0,
            falloff: FogFalloff::Exponential { density: 0.012 },
        },
        Transform::from_xyz(-13.45, 1.8, 18.0).looking_at(Vec3::new(-13.45, -0.2, -2.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 8500.0,
            shadow_maps_enabled: !cfg!(target_arch = "aarch64") || !cfg!(target_os = "linux"),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.1,
            maximum_distance: 48.0,
            first_cascade_far_bound: 18.0,
            overlap_proportion: 0.1,
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.75, -0.45, 0.0)),
    ));
}

fn ocean_tint(
    player: Query<&Transform, With<player::Player>>,
    mut fog: Query<&mut DistanceFog, With<Camera3d>>,
) {
    let (Ok(p), Ok(mut f)) = (player.single(), fog.single_mut()) else {
        return;
    };
    let breach = (p.translation.y - 11.0).clamp(0.0, 1.0);
    f.color = Color::srgb(
        0.08 + 0.10 * breach,
        0.31 + 0.25 * breach,
        0.43 + 0.20 * breach,
    );
}

fn capture(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if keys.just_pressed(KeyCode::F12) {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("arch-{timestamp}.png")));
    }
}
