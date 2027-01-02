//! Смуга поступу.

use bevy::prelude::*;

use super::theme::TEXTURE_SCALE;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, animate);
}

/// Золоте заповнення смуги поступу; плавно наздоганяє `target` (від 0 до 1).
#[derive(Component, Default)]
pub struct BarFill {
    pub target: f32,
    pub shown: f32,
}

/// Смуга поступу завширшки `width`.
pub fn spawn_bar(parent: &mut ChildSpawnerCommands, assets: &AssetServer, width: f32) {
    parent
        .spawn((
            ImageNode::new(assets.load("images/ui/bar.webp")).with_mode(NodeImageMode::Sliced(
                TextureSlicer {
                    border: BorderRect::axes(44.0 * TEXTURE_SCALE, 0.0),
                    ..default()
                },
            )),
            Node {
                width: px(width),
                height: px(36),
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(24),
                right: px(24),
                top: px(11),
                bottom: px(11),
                ..default()
            })
            .with_children(|slot| {
                slot.spawn((
                    BarFill::default(),
                    ImageNode::new(assets.load("images/ui/bar_fill.webp")).with_mode(
                        NodeImageMode::Sliced(TextureSlicer {
                            border: BorderRect::axes(7.0 * TEXTURE_SCALE, 0.0),
                            ..default()
                        }),
                    ),
                    Node {
                        width: percent(0),
                        height: percent(100),
                        ..default()
                    },
                    children![(
                        ImageNode::new(assets.load("images/ui/spark.webp")),
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(-24),
                            top: px(-25),
                            width: px(48),
                            height: px(64),
                            ..default()
                        },
                    )],
                ));
            });
        });
}

fn animate(time: Res<Time>, mut bars: Query<(&mut BarFill, &mut Node)>) {
    for (mut bar, mut node) in &mut bars {
        if bar.shown == bar.target {
            continue;
        }
        let rest = bar.target - bar.shown;
        bar.shown = if rest.abs() < 0.002 {
            bar.target
        } else {
            bar.shown + rest * (1.0 - (-12.0 * time.delta_secs()).exp())
        };
        node.width = percent(bar.shown * 100.0);
    }
}
