use glam::{Mat4, Vec3};
use rapier3d::prelude::*;

use crate::physics_layers::PhysicsWorld;
use crate::static_model_asset::StaticModelAsset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum NatureKind {
    CommonTree1 = 0,
    CommonTree2 = 1,
    CommonTree3 = 2,
    Pine1 = 3,
    Pine2 = 4,
    TwistedTree1 = 5,
    DeadTree1 = 6,
    RockMedium1 = 7,
    RockMedium2 = 8,
    RockMedium3 = 9,
    RockPath1 = 10,
    BushCommon = 11,
    BushFlowers = 12,
    Fern1 = 13,
    FlowerGroup = 14,
    MushroomCommon = 15,
    Flower4Group = 16,
    GrassShort = 17,
    Clover1 = 18,
    Plant1 = 19,
    PebbleRound1 = 20,
}

impl NatureKind {
    pub const COUNT: usize = 21;

    pub const ALL: [NatureKind; Self::COUNT] = [
        Self::CommonTree1,
        Self::CommonTree2,
        Self::CommonTree3,
        Self::Pine1,
        Self::Pine2,
        Self::TwistedTree1,
        Self::DeadTree1,
        Self::RockMedium1,
        Self::RockMedium2,
        Self::RockMedium3,
        Self::RockPath1,
        Self::BushCommon,
        Self::BushFlowers,
        Self::Fern1,
        Self::FlowerGroup,
        Self::MushroomCommon,
        Self::Flower4Group,
        Self::GrassShort,
        Self::Clover1,
        Self::Plant1,
        Self::PebbleRound1,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::CommonTree1 => "Árvore Comum 1",
            Self::CommonTree2 => "Árvore Comum 2",
            Self::CommonTree3 => "Árvore Comum 3",
            Self::Pine1 => "Pinheiro 1",
            Self::Pine2 => "Pinheiro 2",
            Self::TwistedTree1 => "Árvore Outonal",
            Self::DeadTree1 => "Árvore Seca",
            Self::RockMedium1 => "Rocha Média 1",
            Self::RockMedium2 => "Rocha Média 2",
            Self::RockMedium3 => "Rocha Média 3",
            Self::RockPath1 => "Pedra de Caminho",
            Self::BushCommon => "Arbusto Comum",
            Self::BushFlowers => "Arbusto Florido",
            Self::Fern1 => "Samambaia",
            Self::FlowerGroup => "Flores (Tipo 1)",
            Self::MushroomCommon => "Cogumelos",
            Self::Flower4Group => "Flores (Tipo 2)",
            Self::GrassShort => "Tufo de Grama",
            Self::Clover1 => "Trevos",
            Self::Plant1 => "Planta Baixa",
            Self::PebbleRound1 => "Pedrinha Redonda",
        }
    }

    pub fn asset_rel_path(self) -> &'static str {
        match self {
            Self::CommonTree1 => "nature/common_tree_1.evstmdl1",
            Self::CommonTree2 => "nature/common_tree_2.evstmdl1",
            Self::CommonTree3 => "nature/common_tree_3.evstmdl1",
            Self::Pine1 => "nature/pine_1.evstmdl1",
            Self::Pine2 => "nature/pine_2.evstmdl1",
            Self::TwistedTree1 => "nature/twisted_tree_1.evstmdl1",
            Self::DeadTree1 => "nature/dead_tree_1.evstmdl1",
            Self::RockMedium1 => "nature/rock_medium_1.evstmdl1",
            Self::RockMedium2 => "nature/rock_medium_2.evstmdl1",
            Self::RockMedium3 => "nature/rock_medium_3.evstmdl1",
            Self::RockPath1 => "nature/rock_path_1.evstmdl1",
            Self::BushCommon => "nature/bush_common.evstmdl1",
            Self::BushFlowers => "nature/bush_flowers.evstmdl1",
            Self::Fern1 => "nature/fern_1.evstmdl1",
            Self::FlowerGroup => "nature/flower_group.evstmdl1",
            Self::MushroomCommon => "nature/mushroom_common.evstmdl1",
            Self::Flower4Group => "nature/flower_4_group.evstmdl1",
            Self::GrassShort => "nature/grass_short.evstmdl1",
            Self::Clover1 => "nature/clover_1.evstmdl1",
            Self::Plant1 => "nature/plant_1.evstmdl1",
            Self::PebbleRound1 => "nature/pebble_round_1.evstmdl1",
        }
    }

    /// Retorna `(raio_base, meia_altura)` para objetos sólidos que bloqueiam passagem.
    pub fn collider_shape(self) -> Option<(f32, f32)> {
        match self {
            Self::CommonTree1 | Self::CommonTree2 | Self::CommonTree3 => Some((0.42, 2.2)),
            Self::Pine1 | Self::Pine2 => Some((0.38, 2.4)),
            Self::TwistedTree1 | Self::DeadTree1 => Some((0.40, 2.0)),
            Self::RockMedium1 | Self::RockMedium2 | Self::RockMedium3 => Some((0.95, 0.75)),
            Self::RockPath1
            | Self::BushCommon
            | Self::BushFlowers
            | Self::Fern1
            | Self::FlowerGroup
            | Self::MushroomCommon
            | Self::Flower4Group
            | Self::GrassShort
            | Self::Clover1
            | Self::Plant1
            | Self::PebbleRound1 => None,
        }
    }

    pub fn is_rock(self) -> bool {
        matches!(self, Self::RockMedium1 | Self::RockMedium2 | Self::RockMedium3)
    }

    pub fn is_tree(self) -> bool {
        matches!(
            self,
            Self::CommonTree1
                | Self::CommonTree2
                | Self::CommonTree3
                | Self::Pine1
                | Self::Pine2
                | Self::TwistedTree1
                | Self::DeadTree1
        )
    }

    pub fn preview_color(self) -> [u8; 3] {
        match self {
            Self::CommonTree1 | Self::CommonTree2 | Self::CommonTree3 => [76, 158, 52],
            Self::Pine1 | Self::Pine2 => [42, 118, 48],
            Self::TwistedTree1 => [210, 62, 42],
            Self::DeadTree1 => [118, 108, 102],
            Self::RockMedium1 | Self::RockMedium2 | Self::RockMedium3 => [138, 142, 146],
            Self::RockPath1 | Self::PebbleRound1 => [168, 168, 164],
            Self::BushCommon | Self::Fern1 | Self::GrassShort | Self::Clover1 | Self::Plant1 => {
                [92, 178, 64]
            }
            Self::BushFlowers | Self::FlowerGroup | Self::Flower4Group => [230, 128, 165],
            Self::MushroomCommon => [224, 142, 68],
        }
    }
}

pub struct NatureObject {
    pub kind: NatureKind,
    pub position: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub model_matrix: Mat4,
    pub collider_handle: Option<ColliderHandle>,
}

impl NatureObject {
    pub fn spawn(
        kind: NatureKind,
        position: Vec3,
        yaw: f32,
        scale: f32,
        physics: &mut PhysicsWorld,
    ) -> Self {
        Self::spawn_with_mesh(kind, position, yaw, scale, None, physics)
    }

    pub fn spawn_with_mesh(
        kind: NatureKind,
        position: Vec3,
        yaw: f32,
        scale: f32,
        mesh: Option<&StaticModelAsset>,
        physics: &mut PhysicsWorld,
    ) -> Self {
        let model_matrix = Mat4::from_translation(position)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_scale(Vec3::splat(scale));

        let collider_handle = if kind.is_rock() {
            let hull_builder = mesh.and_then(|m| {
                let pts: Vec<Point<Real>> = m
                    .vertices
                    .iter()
                    .map(|v| {
                        let p = model_matrix.transform_point3(Vec3::from(v.position));
                        point![p.x, p.y, p.z]
                    })
                    .collect();
                ColliderBuilder::convex_hull(&pts)
            });
            let builder = hull_builder.unwrap_or_else(|| {
                let (radius, half_h) = kind.collider_shape().unwrap_or((1.3, 0.8));
                ColliderBuilder::ball((radius * scale).max(0.3))
                    .translation(vector![position.x, position.y + half_h * scale * 0.5, position.z])
            });
            Some(physics.collider_set.insert(builder.friction(0.5).build()))
        } else {
            kind.collider_shape().map(|(radius, half_h)| {
                let scaled_r = (radius * scale).max(0.2);
                let scaled_h = (half_h * scale).max(0.3);
                let builder = ColliderBuilder::cylinder(scaled_h, scaled_r)
                    .translation(vector![position.x, position.y + scaled_h, position.z]);
                physics.collider_set.insert(builder.friction(0.5).build())
            })
        };

        Self {
            kind,
            position,
            yaw,
            scale,
            model_matrix,
            collider_handle,
        }
    }
}
