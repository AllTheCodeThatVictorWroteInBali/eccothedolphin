use crate::{
    RunState,
    level::Gate,
    player::{Breath, DashState, Player},
    sonar::SonarTarget,
};
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

pub struct HudPlugin;
impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build_hud)
            .add_systems(Update, update_hud);
    }
}

#[derive(Component)]
struct BreathFill(bool);
#[derive(Component)]
struct SonarReady;
#[derive(Component)]
struct DepthReadout;
#[derive(Component)]
struct DebugReadout;
#[derive(Component)]
struct BottomReadout;
#[derive(Component)]
struct GlyphPip(u8);
#[derive(Component)]
struct ClearPanel;
#[derive(Component)]
struct GlyphCounter;
#[derive(Component)]
struct ClearReadout;

fn text_style(size: f32, color: Color) -> (TextFont, TextColor) {
    (
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

// Draw badges once at double resolution, including their soft outer halos.
fn badge(kind: usize) -> Image {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let mut data = Vec::new();
    let accent = [
        Vec3::new(0.42, 0.81, 1.),
        Vec3::new(0.33, 1., 0.89),
        Vec3::new(0.26, 0.86, 1.),
    ][kind];
    for j in 0..144 {
        for i in 0..144 {
            let p = Vec2::new(i as f32 - 72., j as f32 - 72.) * 0.5;
            let r = p.length();
            let line = |d: f32| (1.4 - d.abs()).clamp(0., 1.);
            let glow = 1. / (1. + 0.09 * (r - 26.).powi(2));
            let mut rgb =
                Vec3::new(0.018, 0.084, 0.16) + accent * (0.32 * glow + 0.6 * line(r - 25.5));
            let mut alpha = if r < 26. { 0.94 } else { glow };
            let (x, y) = (p.x, p.y);
            let ink = match kind {
                0 => {
                    if x < 0. && r > 30. && r < 35. {
                        rgb = accent * (0.70 + y * 0.008);
                        alpha = 0.98;
                    }
                    (y > -15. && y <= 4. && x.abs() < 0.49 * (y + 15.)
                        || (p - Vec2::new(0., 4.)).length() < 9.2)
                        && !((p - Vec2::new(-1., 3.)).length() < 7.
                            && (p - Vec2::new(1., 1.)).length() > 8.)
                }
                1 => {
                    let spine = 0.041 * (x - 4.).powi(2) - 6.;
                    let body =
                        x > -13. && x < 15. && (y - spine).abs() < 4.9 * (1. - (x / 15.).powi(2));
                    body || (x + 2.).abs() < (y + 14.) * 0.55 && y < -6.
                        || (x + 12.).abs() < 5. && (y - 10.).abs() < 1.6 && x < -9.
                        || (x - 4.).abs() < 2. && y < 3. && y > -5.
                }
                _ => {
                    r < 3. || x.abs() > y.abs() && [8., 13., 18.].iter().any(|a| line(r - a) > 0.68)
                }
            };
            if ink {
                rgb = accent * (0.92 - y * 0.012);
            }
            data.extend((rgb.extend(alpha) * 255.).to_array().map(|c| c as u8));
        }
    }
    Image::new(
        Extent3d {
            width: 144,
            height: 144,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn build_hud(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let at = |x: f32, y: f32| Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        ..default()
    };
    let blue = Color::srgb(0.56, 0.84, 1.);
    let mint = Color::srgb(0.4, 1., 0.9);
    for (i, x, y, width, label, color) in [
        (0, 68., 65., 138., "BREATH", blue),
        (1, 104., 109., 166., "HEALTH", mint),
    ] {
        let mut fill = commands.spawn((
            Node {
                width: percent(100),
                height: percent(100),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundGradient::from(LinearGradient::new(
                LinearGradient::TO_RIGHT,
                vec![
                    ColorStop::new(
                        if i == 0 {
                            Color::srgb(0.16, 0.51, 0.93)
                        } else {
                            Color::srgb(0., 0.66, 0.73)
                        },
                        percent(0),
                    ),
                    ColorStop::new(color, percent(92)),
                    ColorStop::new(Color::WHITE, percent(100)),
                ],
            )),
        ));
        fill.insert(BreathFill(i == 0));
        let child = fill.id();
        commands
            .spawn((
                Node {
                    width: px(width),
                    height: px(19),
                    padding: UiRect::all(px(3)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::MAX,
                    ..at(x + 27., if i == 0 { 58. } else { 87. })
                },
                BackgroundColor(Color::srgba(0., 0.09, 0.16, 0.76)),
                BorderColor::all(color),
            ))
            .add_child(child);
        commands.spawn((
            at(x + 34., if i == 0 { 35. } else { 110. }),
            Text::new(label),
            TextShadow {
                offset: Vec2::new(1., 1.),
                color: Color::srgb(0.01, 0.12, 0.21),
            },
            text_style(16., color),
        ));
        commands.spawn((
            Node {
                width: px(72),
                height: px(72),
                ..at(x - 36., y - 36.)
            },
            ImageNode::new(images.add(badge(i))),
            ZIndex(2),
        ));
    }
    commands.spawn((
        Node {
            width: px(66),
            height: px(66),
            ..at(28., 115.)
        },
        ImageNode::new(images.add(badge(2))),
        BackgroundColor(Color::NONE),
        SonarReady,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(0),
            top: px(36),
            border: UiRect::vertical(px(1)),
            padding: UiRect::axes(px(33), px(9)),
            ..default()
        },
        BorderColor::all(Color::srgba(0.42, 0.72, 0.89, 0.62)),
        BackgroundColor(Color::srgba(0.01, 0.09, 0.16, 0.58)),
        children![(
            Text::new(""),
            text_style(21., Color::srgb(0.78, 0.93, 1.)),
            DepthReadout
        )],
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(10),
            top: px(6),
            ..default()
        },
        Text::new(""),
        text_style(10., Color::srgba(0.78, 0.93, 1., 0.72)),
        DebugReadout,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(18),
            right: px(18),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            padding: UiRect::axes(px(14), px(10)),
            border_radius: BorderRadius::all(px(16)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.06, 0.11, 0.28)),
        children![
            (
                Text::new("SONAR  [E]"),
                text_style(18.0, Color::WHITE),
                BottomReadout
            ),
            (
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(7),
                    ..default()
                },
                children![
                    (
                        Text::new("GLYPHS"),
                        text_style(12.0, Color::srgb(0.62, 0.85, 0.87))
                    ),
                    (
                        Node {
                            width: px(9),
                            height: px(9),
                            border_radius: BorderRadius::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.35, 0.39)),
                        GlyphPip(0)
                    ),
                    (
                        Node {
                            width: px(9),
                            height: px(9),
                            border_radius: BorderRadius::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.35, 0.39)),
                        GlyphPip(1)
                    ),
                    (
                        Node {
                            width: px(9),
                            height: px(9),
                            border_radius: BorderRadius::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.35, 0.39)),
                        GlyphPip(2)
                    ),
                    (
                        Text::new("0 / 3"),
                        text_style(12.0, Color::srgb(0.76, 0.96, 0.96)),
                        GlyphCounter
                    )
                ]
            )
        ],
    ));
    commands.spawn((
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.08, 0.13, 0.72)),
        ClearPanel,
        ZIndex(5),
        children![(
            Node {
                padding: UiRect::axes(px(42), px(30)),
                border_radius: BorderRadius::all(px(25)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.28, 0.32, 0.82)),
            children![(
                Text::new("LEVEL CLEAR\n\nThe Sunken Arch restored\n\nPress R to swim again"),
                text_style(28.0, Color::srgb(0.69, 0.98, 1.0)),
                ClearReadout
            )]
        )],
    ));
}

fn update_hud(
    keys: Res<ButtonInput<KeyCode>>,
    (dive, diagnostics): (Res<crate::maze::Dive>, Res<DiagnosticsStore>),
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<RunState>,
    mut player: Query<
        (
            &mut Transform,
            &mut Breath,
            &mut DashState,
            &mut crate::player::Velocity,
            &mut crate::player::Stroke,
        ),
        (With<Player>, Without<Gate>),
    >,
    mut targets: Query<(&mut SonarTarget, &MeshMaterial3d<StandardMaterial>)>,
    mut gates: Query<&mut Transform, (With<Gate>, Without<Player>)>,
    mut breath_fill: Query<(&mut Node, &BreathFill), (With<BreathFill>, Without<ClearPanel>)>,
    mut sonar_ready: Query<&mut ImageNode, (With<SonarReady>, Without<GlyphPip>)>,
    mut depth: Query<
        &mut Text,
        (
            With<DepthReadout>,
            Without<BottomReadout>,
            Without<GlyphCounter>,
            Without<ClearReadout>,
            Without<DebugReadout>,
        ),
    >,
    mut debug_text: Query<
        &mut Text,
        (
            With<DebugReadout>,
            Without<DepthReadout>,
            Without<BottomReadout>,
            Without<GlyphCounter>,
            Without<ClearReadout>,
        ),
    >,
    mut bottom: Query<
        &mut Text,
        (
            With<BottomReadout>,
            Without<DepthReadout>,
            Without<GlyphCounter>,
            Without<ClearReadout>,
            Without<DebugReadout>,
        ),
    >,
    mut counter: Query<
        &mut Text,
        (
            With<GlyphCounter>,
            Without<DepthReadout>,
            Without<BottomReadout>,
            Without<ClearReadout>,
            Without<DebugReadout>,
        ),
    >,
    mut clear_text: Query<
        &mut Text,
        (
            With<ClearReadout>,
            Without<DepthReadout>,
            Without<BottomReadout>,
            Without<GlyphCounter>,
            Without<DebugReadout>,
        ),
    >,
    mut pips: Query<(&GlyphPip, &mut BackgroundColor), Without<SonarReady>>,
    mut panels: Query<&mut Node, (With<ClearPanel>, Without<BreathFill>)>,
) {
    if keys.just_pressed(KeyCode::F3) {
        state.debug = !state.debug;
    }
    if state.cleared && keys.just_pressed(KeyCode::KeyR) {
        state.glyphs = 0;
        state.run += 1;
        state.cleared = false;
        state.elapsed = 0.0;
        for (mut glyph, material) in &mut targets {
            glyph.activated = false;
            if let Some(mut m) = mats.get_mut(&material.0) {
                m.base_color = Color::srgb(0.08, 0.36, 0.40);
                m.emissive = LinearRgba::rgb(0.015, 0.15, 0.20);
            }
        }
        for mut gate in &mut gates {
            gate.scale.y = 1.0;
        }
        if let Ok((mut t, mut b, mut dash, mut velocity, mut stroke)) = player.single_mut() {
            t.translation = crate::player::SPAWN;
            t.rotation = Quat::IDENTITY;
            b.0 = 1.0;
            dash.cooldown = 0.0;
            dash.active = 0.;
            velocity.0 = Vec2::ZERO;
            *stroke = default();
        }
    }
    let Ok((t, breath, _dash, _, stroke)) = player.single_mut() else {
        return;
    };
    for (mut node, bar) in &mut breath_fill {
        node.width = percent((if bar.0 { breath.0 } else { dive.health }).clamp(0., 1.) * 100.);
    }
    let pulse = 0.5 + 0.5 * (state.elapsed * 2.8).sin();
    for mut color in &mut sonar_ready {
        color.color = Color::srgba(
            1.,
            1.,
            1.,
            if dive.cooldown > 0. {
                0.36
            } else {
                0.78 + 0.22 * pulse
            },
        );
    }
    let depth_m = ((12.0 - t.translation.y).max(0.0)).round() as i32;
    let count = state.glyphs as usize;
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    for mut txt in &mut depth {
        txt.0 = format!("DEPTH: {depth_m}m");
    }
    for mut txt in &mut debug_text {
        txt.0 = if state.debug {
            format!("{fps:.0} FPS - 1280×720 - Z {:.0}", t.translation.z)
        } else {
            format!("{fps:.0} FPS - 720p")
        };
    }
    for mut txt in &mut bottom {
        txt.0 = if stroke.can_flip() {
            "SPIN  [SPACE]"
        } else if t.translation.y >= crate::player::SURFACE {
            "AIRBORNE"
        } else if t.translation.y > 7. && t.translation.y < 11.8 {
            "JUMP  [W+SPACE]"
        } else {
            "SONAR  [E]"
        }
        .into();
    }
    for mut txt in &mut counter {
        txt.0 = format!("{count} / 3");
    }
    for (pip, mut color) in &mut pips {
        *color = BackgroundColor(if (pip.0 as usize) < count {
            Color::srgb(0.28, 0.95, 0.94)
        } else {
            Color::srgb(0.15, 0.35, 0.39)
        });
    }
    for mut panel in &mut panels {
        panel.display = if state.cleared {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut txt in &mut clear_text {
        txt.0 = format!(
            "LEVEL CLEAR\n\nThe Sunken Arch restored\n\nPearls  {} / {}      Defeated  {}\nRelics  {} / 3\nTime  {:02}:{:02}\n\nPress R to swim again",
            dive.pearls,
            crate::maze::pearl_count(),
            dive.kills,
            dive.treasures.count_ones(),
            (state.elapsed as u32) / 60,
            state.elapsed as u32 % 60
        );
    }
}
