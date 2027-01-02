//! Стартова 3D-сцена: простий храм із примітивів, камера кружляє навколо нього.
//! Це заготовка, яку згодом замінить справжній ігровий світ.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};

use crate::{
    GameState,
    saves::{self, Session},
    settings::{Level, Settings},
};

/// Де відбувається гра: цей напис видно у списку збережень.
pub const PLACE: &str = "Храм Зевса";

const SKY: Color = Color::srgb(0.53, 0.71, 0.87);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::InGame), spawn_scene)
        .add_systems(
            Update,
            (orbit_camera, return_to_menu).run_if(in_state(GameState::InGame)),
        );
}

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    settings: Res<Settings>,
) {
    let on_exit = DespawnOnExit(GameState::InGame);

    commands.spawn((
        on_exit.clone(),
        Camera3d::default(),
        settings.msaa(),
        Camera {
            clear_color: SKY.into(),
            ..default()
        },
        AmbientLight {
            brightness: 400.0,
            ..default()
        },
        // Туман ховає край землі.
        DistanceFog {
            color: SKY,
            falloff: FogFalloff::Linear {
                start: 40.0,
                end: 110.0,
            },
            ..default()
        },
        Transform::default(),
    ));
    commands.spawn((
        on_exit.clone(),
        DirectionalLight {
            color: Color::srgb(1.0, 0.93, 0.8),
            shadow_maps_enabled: settings.shadows != Level::Low,
            ..default()
        },
        Transform::from_xyz(12.0, 16.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let grass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.36, 0.48, 0.22),
        perceptual_roughness: 1.0,
        ..default()
    });
    let marble = materials.add(StandardMaterial {
        base_color: Color::srgb(0.9, 0.86, 0.77),
        perceptual_roughness: 0.8,
        ..default()
    });
    let tiles = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.36, 0.22),
        perceptual_roughness: 0.9,
        ..default()
    });

    commands.spawn((
        on_exit.clone(),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(300.0, 300.0))),
        MeshMaterial3d(grass),
    ));

    let mut part = |mesh: Handle<Mesh>, material: &Handle<StandardMaterial>, at: Vec3| {
        commands.spawn((
            on_exit.clone(),
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at),
        ));
    };

    // Три сходинки основи: верх на висоті 1.2.
    for step in 0..3 {
        let inset = step as f32 * 0.8;
        let size = Vec3::new(10.0 - inset, 0.4, 14.0 - inset);
        let mesh = meshes.add(Cuboid::from_size(size));
        part(mesh, &marble, Vec3::Y * (0.2 + step as f32 * 0.4));
    }
    let hall = meshes.add(Cuboid::new(4.2, 4.0, 7.5));
    part(hall, &marble, Vec3::Y * 3.2);

    // Колони по периметру: 5 на фасаді, 7 збоку.
    let column = meshes.add(Cylinder::new(0.35, 4.0));
    for x in 0..5 {
        for z in 0..7 {
            if x == 0 || x == 4 || z == 0 || z == 6 {
                let at = Vec3::new((x as f32 - 2.0) * 1.8, 3.2, (z as f32 - 3.0) * 1.8);
                part(column.clone(), &marble, at);
            }
        }
    }

    let beam = meshes.add(Cuboid::new(8.4, 0.6, 12.0));
    part(beam, &marble, Vec3::Y * 5.5);
    let roof = meshes.add(Extrusion::new(
        Triangle2d::new(
            Vec2::new(-4.6, 0.0),
            Vec2::new(4.6, 0.0),
            Vec2::new(0.0, 2.0),
        ),
        12.4,
    ));
    part(roof, &tiles, Vec3::Y * 5.8);
}

fn orbit_camera(
    time: Res<Time>,
    settings: Res<Settings>,
    mut session: ResMut<Session>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
) {
    session.save.played_secs += time.delta_secs_f64();
    session.save.camera_angle += time.delta_secs() * 0.15 * settings.camera_speed as f32 / 100.0;
    let (sin, cos) = (0.6 + session.save.camera_angle).sin_cos();
    **camera = Transform::from_xyz(sin * 20.0, 7.0, cos * 20.0).looking_at(Vec3::Y * 3.5, Vec3::Y);
}

/// Знімок екрана для збереження вже робиться.
#[derive(Component)]
pub struct Leaving;

/// Esc зберігає гру й повертає в меню.
fn return_to_menu(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    leaving: Query<(), With<Leaving>>,
    mut commands: Commands,
) {
    if !keys.just_pressed(KeyCode::Escape) || !leaving.is_empty() {
        return;
    }
    if !settings.save_on_exit {
        commands.set_state(GameState::MainMenu);
    } else {
        commands
            .spawn((
                Leaving,
                DespawnOnExit(GameState::InGame),
                Screenshot::primary_window(),
            ))
            .observe(save_and_leave);
    }
}

fn save_and_leave(
    captured: On<ScreenshotCaptured>,
    session: Res<Session>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if let Err(error) = saves::write(&session, captured.image.clone()) {
        error!("не вдалося зберегти гру: {error}");
    }
    next_state.set(GameState::MainMenu);
}
