//! `QtQuick3D.Helpers`: shape geometries, grids and the controllers that
//! make a scene explorable.
//!
//! One file per type or small group, each exporting its types; `register`
//! lists them, so a type added later touches its own file and one line here.

mod extended_environment;
mod extruded_text;
mod geometry;
mod height_field;
mod infinite_grid;
mod instance_model;
mod library;
mod lod_manager;
mod look_at;
mod mesh;
mod procedural_mesh;
mod procedural_texture;
mod render_statistics;
mod shapes;

use extruded_text::ExtrudedTextGeometry;
use geometry::{
    CapsuleGeometry, ConeGeometry, CuboidGeometry, CylinderGeometry, GridGeometry, PlaneGeometry,
    SphereGeometry, TorusGeometry,
};
use height_field::HeightFieldGeometry;
pub(crate) use infinite_grid::InfiniteGrid;
pub(crate) use infinite_grid::read as infinite_grid;
use instance_model::{InstanceModel, InstanceRepeater};
use ljos::prelude::*;
use lod_manager::LodManager;
use look_at::LookAtNode;
use procedural_mesh::{ProceduralMesh, ProceduralMeshSubset};
use procedural_texture::{ProceduralSkyTextureData, ProceduralTextureData};
use render_statistics::RenderStatistics;
pub(crate) use render_statistics::RenderStats;
pub(crate) use render_statistics::bind_render_stats;

use crate::random_instancing::{InstanceRange, RandomInstancing};
pub use extended_environment::ExtendedSceneEnvironment;

pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos::module!("QtQuick3D.Helpers" 6.0 => [
        CuboidGeometry,
        SphereGeometry,
        CylinderGeometry,
        ConeGeometry,
        PlaneGeometry,
        TorusGeometry,
        CapsuleGeometry,
        GridGeometry,
        ExtendedSceneEnvironment,
        InstanceRange,
        RandomInstancing,
        HeightFieldGeometry,
        InfiniteGrid,
        ProceduralMesh,
        ProceduralMeshSubset,
        RenderStatistics,
        LookAtNode,
        LodManager,
        InstanceModel,
        InstanceRepeater,
        ProceduralTextureData,
        ProceduralSkyTextureData,
        ExtrudedTextGeometry,
    ]));
    engine.register_module(ljos::module!("Ljos.Scene3D.Helpers" 1.0 => [
        CuboidGeometry,
        SphereGeometry,
        CylinderGeometry,
        ConeGeometry,
        PlaneGeometry,
        TorusGeometry,
        CapsuleGeometry,
        GridGeometry,
        ExtendedSceneEnvironment,
        InstanceRange,
        RandomInstancing,
        HeightFieldGeometry,
        InfiniteGrid,
        ProceduralMesh,
        ProceduralMeshSubset,
        RenderStatistics,
        LookAtNode,
        LodManager,
        InstanceModel,
        InstanceRepeater,
        ProceduralTextureData,
        ProceduralSkyTextureData,
        ExtrudedTextGeometry,
    ]));
    library::register(engine);
    crate::effects::register(engine);
}
