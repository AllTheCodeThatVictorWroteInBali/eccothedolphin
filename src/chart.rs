use crate::{
    RunState, WorldSolid,
    level::AirVent,
    maze::{Dive, Enemy, Relic, pearl_count},
    player::{Breath, Player},
    sonar::{Ping, SonarTarget},
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub struct ChartPlugin;
impl Plugin for ChartPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, build_chart)
            .add_systems(PostUpdate, (draw_chart, readouts, kraken_meter));
    }
}

const W: usize = 200;
const H: usize = 176;
#[derive(Resource)]
pub(crate) struct Chart {
    image: Handle<Image>,
    terrain: Vec<bool>,
    mapped: Vec<bool>,
    run: u32,
    next: f32,
}
#[derive(Component)]
pub(crate) struct Panel;
#[derive(Component)]
pub(crate) struct DisplayMap;
#[derive(Component)]
struct Caption(bool);
#[derive(Component)]
struct KrakenMeter;

fn point(v: Vec2) -> IVec2 {
    Vec2::new(v.x + 104., 22. - v.y).round().as_ivec2()
}
fn index(p: IVec2) -> Option<usize> {
    if p.x < 0 || p.x >= W as i32 || p.y < 0 || p.y >= H as i32 {
        return None;
    }
    Some(p.y as usize * W + p.x as usize)
}
fn disk(at: IVec2, r: i32, mut pixel: impl FnMut(usize, i32)) {
    for y in -r..=r {
        for x in -r..=r {
            let d = x * x + y * y;
            if d <= r * r
                && let Some(i) = index(at + IVec2::new(x, y))
            {
                pixel(i, d);
            }
        }
    }
}
fn build_chart(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    walls: Query<(&Transform, &WorldSolid)>,
) {
    commands.spawn((
        KrakenMeter,
        Node {
            position_type: PositionType::Absolute,
            top: px(28),
            left: percent(39.),
            padding: UiRect::axes(px(18), px(9)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(0.09, 0.01, 0.13, 0.78)),
        Visibility::Hidden,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(17.),
            ..default()
        },
        TextColor(Color::srgb(1., 0.61, 0.79)),
    ));
    let mut image = Image::new_fill(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let handle = images.add(image);
    let mut terrain = vec![false; W * H];
    for y in 0..34 {
        for x in 0..W {
            terrain[y * W + x] = !(70..=138).contains(&x);
        }
    }
    for (t, h) in &walls {
        let p = point(t.translation.truncate());
        let s = h.0.round().as_ivec2();
        for y in -s.y..s.y {
            for x in -s.x..s.x {
                if let Some(i) = index(p + IVec2::new(x, y)) {
                    terrain[i] = true;
                }
            }
        }
    }
    commands.insert_resource(Chart {
        image: handle.clone(),
        terrain,
        mapped: vec![false; W * H],
        run: 0,
        next: 0.,
    });
    commands.spawn((
        Panel,
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(94),
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(14)),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        },
        BorderColor::all(Color::srgba(0.36, 0.88, 1., 0.43)),
        BackgroundColor(Color::srgba(0.005, 0.05, 0.105, 0.74)),
        children![
            (
                DisplayMap,
                Node {
                    width: px(W as f32),
                    height: px(H as f32),
                    ..default()
                },
                ImageNode::new(handle)
            ),
            (
                Caption(false),
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(13.),
                    ..default()
                },
                TextColor(Color::srgb(1., 0.87, 0.54))
            )
        ],
    ));
    commands.spawn((
        Caption(true),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(24),
            left: px(30),
            padding: UiRect::axes(px(16), px(9)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.07, 0.14, 0.62)),
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.),
            ..default()
        },
        TextColor(Color::srgb(0.69, 0.96, 1.)),
    ));
}

pub(crate) fn draw_chart(
    dive: Res<Dive>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<RunState>,
    mut chart: ResMut<Chart>,
    mut images: ResMut<Assets<Image>>,
    player: Query<&Transform, With<Player>>,
    pings: Query<&Ping>,
    icons: Query<
        (
            &Transform,
            Option<&Enemy>,
            Option<&Relic>,
            Option<&SonarTarget>,
            Has<AirVent>,
        ),
        Or<(With<Enemy>, With<Relic>, With<SonarTarget>, With<AirVent>)>,
    >,
    mut panel: Query<&mut Node, (With<Panel>, Without<DisplayMap>)>,
    mut map: Query<&mut Node, With<DisplayMap>>,
    mut expanded: Local<bool>,
) {
    if (keys.just_pressed(KeyCode::KeyM) && !state.cleared) || (state.cleared && *expanded) {
        *expanded = !*expanded;
        let scale = if *expanded { 3. } else { 1. };
        for mut n in &mut map {
            n.width = px(W as f32 * scale);
            n.height = px(H as f32 * scale);
        }
        for mut n in &mut panel {
            n.right = if *expanded { percent(25.) } else { px(16) };
        }
    }
    if chart.run != state.run {
        chart.mapped.fill(false);
        chart.run = state.run;
        chart.next = 0.;
    }
    let now = time.elapsed_secs();
    if now < chart.next {
        return;
    }
    chart.next = now + 0.066;
    let Ok(p) = player.single() else {
        return;
    };
    let player_pos = point(p.translation.truncate());
    for (n, origin) in crate::abyss::VAULTS.iter().enumerate() {
        let center = point(*origin);
        for dy in -5..5 {
            for dx in -5..15 {
                if let Some(i) = index(center + IVec2::new(dx, dy)) {
                    chart.terrain[i] = dive.secrets & (1 << n) == 0;
                }
            }
        }
    }
    disk(
        player_pos,
        if player_pos.y > 105 { 4 } else { 9 },
        |i, _| chart.mapped[i] = true,
    );
    for ping in &pings {
        disk(point(ping.center), (ping.age * 47.) as i32, |i, _| {
            chart.mapped[i] = true
        });
    }
    let mut image = images.get_mut(&chart.image).unwrap();
    let data = image.data.as_mut().unwrap();
    for (i, pixel) in data.chunks_exact_mut(4).enumerate() {
        let x = i % W;
        let y = i / W;
        let c = if !chart.mapped[i] {
            if x % 10 == 0 || y % 10 == 4 {
                [57, 148, 176, 37]
            } else {
                [0; 4]
            }
        } else if y < 10 && !chart.terrain[i] {
            [81, 198, 222, 88]
        } else if chart.terrain[i] {
            if i >= W && !chart.terrain[i - W] {
                [82, 180, 190, 243]
            } else {
                [10, 31, 52, 242]
            }
        } else {
            [25, 121, 150, 214]
        };
        pixel.copy_from_slice(&c);
    }
    let mut put = |i: usize, color: [u8; 4]| data[4 * i..4 * i + 4].copy_from_slice(&color);
    for ping in &pings {
        let r = (ping.age * 47.) as i32;
        disk(point(ping.center), r, |i, d| {
            if d > (r - 1) * (r - 1) {
                put(i, [102, 240, 255, 142])
            }
        });
    }
    for (t, foe, item, glyph, air) in &icons {
        let at = point(t.translation.truncate());
        let known = index(at).is_some_and(|i| chart.mapped[i]);
        if let Some(g) = glyph {
            disk(at, 4, |i, d| {
                if d >= 9 || g.activated {
                    put(
                        i,
                        if g.activated {
                            [102, 255, 195, 255]
                        } else {
                            [78, 218, 255, 221]
                        },
                    )
                }
            });
        } else if known {
            if let Some(e) = foe
                && e.hp > 0
            {
                disk(at, 2, |i, _| put(i, [255, 78, 108, 255]));
            }
            if air {
                disk(at, 2, |i, _| put(i, [82, 255, 166, 255]));
            } else if let Some(r) = item
                && !r.taken
                && r.kind != b'G'
            {
                let pearl = r.kind == b'*';
                disk(at, if pearl { 1 } else { 2 }, |i, _| {
                    put(
                        i,
                        if pearl {
                            [255, 207, 67, 255]
                        } else {
                            [217, 131, 255, 255]
                        },
                    )
                });
            }
        }
    }
    disk(point(Vec2::new(27., -0.8)), 3, |i, d| {
        if state.glyphs == 3 || d > 3 {
            put(i, [255, 203, 109, 255])
        }
    });
    for (n, origin) in crate::abyss::VAULTS.iter().enumerate() {
        if dive.secrets & !dive.treasures & (1 << n) != 0 {
            disk(point(*origin + Vec2::X * 5.), 3, |i, _| {
                put(i, [243, 85, 255, 255])
            });
        }
    }
    disk(player_pos, 4, |i, d| {
        put(i, if d <= 6 { [255; 4] } else { [0, 43, 75, 210] })
    });
    let dir = p.rotation * Vec3::X;
    disk(
        player_pos + (Vec2::new(dir.x, -dir.y) * 5.).round().as_ivec2(),
        1,
        |i, _| put(i, [255; 4]),
    );
}
fn readouts(
    state: Res<RunState>,
    dive: Res<Dive>,
    breath: Query<&Breath, With<Player>>,
    swimmer: Query<&Transform, With<Player>>,
    mut texts: Query<(&Caption, &mut Text)>,
) {
    for (c, mut text) in &mut texts {
        let message = if !c.0 {
            format!(
                "PEARLS {:02}/{}   MAP [M]\nRELICS  {} / 3",
                dive.pearls,
                pearl_count(),
                dive.treasures.count_ones()
            )
        } else if breath.single().is_ok_and(|b| b.0 < 0.23) {
            "Low air   /   Find a green vent or surface".into()
        } else if dive.notice_time > 0. {
            dive.notice.into()
        } else if dive.venom > 0. {
            format!(
                "Prism venom  {:.0}s    /    Toggle visuals  [T]",
                dive.venom.ceil()
            )
        } else if dive.shield > 0. && dive.rush <= 0. {
            format!("Reef shield  {:.0}s", dive.shield.ceil())
        } else if dive.rush > 0. && dive.shield <= 0. {
            format!("Jet current  {:.0}s", dive.rush.ceil())
        } else if dive.shield > 0. && dive.rush > 0. {
            format!(
                "Shield  {:.0}s    /    Jet current  {:.0}s",
                dive.shield.ceil(),
                dive.rush.ceil()
            )
        } else if state.glyphs == 3 {
            "Gate open   /   Swim to the gold marker".into()
        } else {
            if swimmer.single().is_ok_and(|t| t.translation.y < -72.) {
                "Abyss   /   Hold E to light your way".into()
            } else {
                "Ping the three blue shrines   /   Dash  [Space]".into()
            }
        };
        if text.0 != message {
            text.0 = message;
        }
    }
}

fn kraken_meter(
    player: Query<&Transform, With<Player>>,
    enemies: Query<(&Enemy, &Transform)>,
    mut meters: Query<(&mut Text, &mut Visibility), With<KrakenMeter>>,
) {
    let Ok(pos) = player.single() else {
        return;
    };
    let Some((kraken, t)) = enemies.iter().find(|(foe, _)| foe.species == b'O') else {
        return;
    };
    for (mut label, mut vis) in &mut meters {
        *vis = if kraken.hp > 0 && pos.translation.distance(t.translation) < 19. {
            label.0 = format!(
                "KRAKEN    {}{}",
                "|".repeat(kraken.hp as usize),
                "-".repeat(8 - kraken.hp as usize)
            );
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}
