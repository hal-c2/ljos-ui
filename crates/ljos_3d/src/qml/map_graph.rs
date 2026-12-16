//! A graph of objects whose members are kept by their QML names: the
//! shape of the web's object graph, and what the mapping is tested with.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use super::{GridLines, Prop3d, SceneSource, Type3d};
use crate::geometry::CustomGeometry;
use crate::lightmap::Loaded;
use crate::math::{Quat, Vec3};

/// A member's value in a [`MapGraph`].
#[derive(Clone, Debug, PartialEq)]
pub enum MapValue {
    /// A real, an integer or an enumeration's number.
    Number(f64),
    Bool(bool),
    /// sRGB `[r, g, b, a]`, each 0 to 1.
    Color([f32; 4]),
    Vector3d(Vec3),
    Quaternion(Quat),
    Url(String),
    /// A string that is not a URL: a `BakedLightmap`'s `key`.
    Text(String),
    Object(usize),
    Objects(Vec<usize>),
}

/// Objects, each a type and the members it was given, by name. A member
/// it was not given reads as `None`: the mapping takes Qt's default.
#[derive(Clone, Debug, Default)]
pub struct MapGraph {
    objects: Vec<(Type3d, HashMap<String, MapValue>)>,
    /// The lightmap file every view reads, read already.
    lightmaps: Option<Arc<Loaded>>,
}

impl MapGraph {
    pub fn new() -> Self {
        MapGraph::default()
    }

    /// Adds an object of type `ty` with no members given.
    pub fn add(&mut self, ty: Type3d) -> usize {
        self.objects.push((ty, HashMap::new()));
        self.objects.len() - 1
    }

    /// Gives `o`'s member `name`, as QML names it.
    pub fn set(&mut self, o: usize, name: &str, value: MapValue) -> &mut Self {
        if let Some((_, members)) = self.objects.get_mut(o) {
            members.insert(name.to_owned(), value);
        }
        self
    }

    /// Appends `child` to `parent`'s `data`.
    pub fn append(&mut self, parent: usize, child: usize) -> &mut Self {
        if let Some((_, members)) = self.objects.get_mut(parent) {
            match members
                .entry(Prop3d::Data.qml_name().to_owned())
                .or_insert_with(|| MapValue::Objects(Vec::new()))
            {
                MapValue::Objects(list) => list.push(child),
                other => *other = MapValue::Objects(vec![child]),
            }
        }
        self
    }

    /// Gives every view the lightmap file `lightmaps`, as a host gives
    /// the one its `Lightmapper` names once it is read.
    pub fn set_lightmaps(&mut self, lightmaps: Arc<Loaded>) -> &mut Self {
        self.lightmaps = Some(lightmaps);
        self
    }

    fn get(&self, o: usize, p: Prop3d) -> Option<&MapValue> {
        self.objects.get(o)?.1.get(p.qml_name())
    }
}

impl SceneSource for MapGraph {
    type Object = usize;

    fn is(&self, o: usize, ty: Type3d) -> bool {
        self.objects.get(o).is_some_and(|(t, _)| t.is_a(ty))
    }

    fn number(&self, o: usize, p: Prop3d) -> Option<f64> {
        match self.get(o, p)? {
            MapValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    fn int(&self, o: usize, p: Prop3d) -> Option<i32> {
        self.number(o, p).map(|n| n as i32)
    }

    fn boolean(&self, o: usize, p: Prop3d) -> Option<bool> {
        match self.get(o, p)? {
            MapValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    fn color(&self, o: usize, p: Prop3d) -> Option<[f32; 4]> {
        match self.get(o, p)? {
            MapValue::Color(c) => Some(*c),
            _ => None,
        }
    }

    fn vector3d(&self, o: usize, p: Prop3d) -> Option<Vec3> {
        match self.get(o, p)? {
            MapValue::Vector3d(v) => Some(*v),
            _ => None,
        }
    }

    fn quaternion(&self, o: usize, p: Prop3d) -> Option<Quat> {
        match self.get(o, p)? {
            MapValue::Quaternion(q) => Some(*q),
            _ => None,
        }
    }

    fn url(&self, o: usize, p: Prop3d) -> Option<String> {
        match self.get(o, p)? {
            MapValue::Url(u) => Some(u.clone()),
            _ => None,
        }
    }

    fn text(&self, o: usize, p: Prop3d) -> Option<String> {
        match self.get(o, p)? {
            MapValue::Text(t) => Some(t.clone()),
            _ => None,
        }
    }

    fn lightmaps(&self, _view: usize, _model: usize) -> Option<Arc<Loaded>> {
        self.lightmaps.clone()
    }

    fn object(&self, o: usize, p: Prop3d) -> Option<usize> {
        match self.get(o, p)? {
            MapValue::Object(x) if *x < self.objects.len() => Some(*x),
            _ => None,
        }
    }

    fn objects(&self, o: usize, p: Prop3d) -> Vec<usize> {
        match self.get(o, p) {
            Some(MapValue::Objects(list)) => list
                .iter()
                .copied()
                .filter(|x| *x < self.objects.len())
                .collect(),
            // A list member given one object, as QML lets a binding do.
            Some(MapValue::Object(x)) if *x < self.objects.len() => vec![*x],
            _ => Vec::new(),
        }
    }

    fn authored(&self, o: usize, p: Prop3d) -> bool {
        self.get(o, p).is_some()
    }

    /// Every grid's lines are one empty mesh: what matters to a graph of
    /// members is how many grids there are, not what they draw.
    fn infinite_grid(&self, grid: usize) -> Option<GridLines> {
        static LINES: OnceLock<Arc<CustomGeometry>> = OnceLock::new();
        let lines = LINES.get_or_init(|| Arc::new(CustomGeometry::new()));
        self.is(grid, Type3d::InfiniteGrid).then(|| GridLines {
            grid: lines.clone(),
            x_axis: lines.clone(),
            z_axis: lines.clone(),
            axes: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml::{build, defaults, enums};
    use crate::scene::{Camera, CullMode, Lighting, Material, NodeKind, Tonemap};

    /// A View3D with a camera at z 300, a light and a cube with one
    /// DefaultMaterial; the material is returned for the test to dress.
    fn cube() -> (MapGraph, usize, usize, usize) {
        let mut g = MapGraph::new();
        let view = g.add(Type3d::View3D);
        let camera = g.add(Type3d::PerspectiveCamera);
        g.set(camera, "z", MapValue::Number(300.0));
        let light = g.add(Type3d::DirectionalLight);
        let model = g.add(Type3d::Model);
        g.set(model, "source", MapValue::Url("#Cube".into()));
        let material = g.add(Type3d::DefaultMaterial);
        g.set(model, "materials", MapValue::Objects(vec![material]));
        g.append(view, camera)
            .append(view, light)
            .append(view, model);
        (g, view, model, material)
    }

    #[test]
    fn a_member_left_out_takes_qts_default() {
        let (g, view, model, material) = cube();
        let built = build(&g, view);
        let id = built.ids[&model];
        let node = built.scene.node(id).unwrap();
        assert!(node.visible);
        assert_eq!(node.casts_shadows, defaults::model::CASTS_SHADOWS);
        assert_eq!(node.transform.scale, Vec3::ONE);
        let NodeKind::Model(m) = &node.kind else {
            panic!("the cube is a model")
        };
        let Material::Default(dm) = &m.material else {
            panic!("its material is a DefaultMaterial")
        };
        assert_eq!(dm.lighting, Lighting::Fragment);
        assert_eq!(dm.cull_mode, CullMode::Back);
        assert_eq!(dm.diffuse_color, crate::scene::Color::WHITE);
        let _ = material;
        let (camera, _) = built.scene.active_camera().unwrap();
        assert_eq!(
            camera,
            Camera::Perspective {
                fov_degrees: 60.0,
                fov_horizontal: false,
                clip_near: 10.0,
                clip_far: 10000.0,
                frustum_culling: false,
            }
        );
        assert_eq!(built.scene.environment().tonemap, Tonemap::Linear);
    }

    #[test]
    fn an_enumeration_maps_by_its_number() {
        let (mut g, view, model, material) = cube();
        g.set(
            material,
            "lighting",
            MapValue::Number(f64::from(enums::lighting::NO_LIGHTING)),
        );
        g.set(
            material,
            "cullMode",
            MapValue::Number(f64::from(enums::cull::NONE)),
        );
        let built = build(&g, view);
        let node = built.scene.node(built.ids[&model]).unwrap();
        let NodeKind::Model(m) = &node.kind else {
            panic!("the cube is a model")
        };
        assert_eq!(m.material.cull_mode(), CullMode::None);
        let Material::Default(dm) = &m.material else {
            panic!("its material is a DefaultMaterial")
        };
        assert_eq!(dm.lighting, Lighting::None);
    }

    #[test]
    fn a_node_placed_by_x_is_where_position_puts_it() {
        let (mut by_x, view, model, _) = cube();
        by_x.set(model, "x", MapValue::Number(60.0));
        let (mut by_position, ..) = cube();
        by_position.set(
            model,
            "position",
            MapValue::Vector3d(Vec3::new(60.0, 0.0, 0.0)),
        );
        let a = build(&by_x, view);
        let b = build(&by_position, view);
        assert!(a.scene.same_as(&b.scene));
        let at = a.scene.node(a.ids[&model]).unwrap().transform.position;
        assert_eq!(at, Vec3::new(60.0, 0.0, 0.0));
    }

    #[test]
    fn defaults_written_out_build_the_scene_left_out_builds() {
        let (left_out, view, model, material) = cube();
        let (mut written, ..) = cube();
        written
            .set(model, "visible", MapValue::Bool(defaults::node::VISIBLE))
            .set(model, "scale", MapValue::Vector3d(Vec3::ONE))
            .set(
                material,
                "lighting",
                MapValue::Number(f64::from(defaults::default_material::LIGHTING)),
            );
        assert!(
            build(&left_out, view)
                .scene
                .same_as(&build(&written, view).scene)
        );
    }

    #[test]
    fn a_type_is_what_it_derives_from() {
        assert!(Type3d::PerspectiveCamera.is_a(Type3d::Node));
        assert!(Type3d::ExtendedSceneEnvironment.is_a(Type3d::SceneEnvironment));
        assert!(!Type3d::Texture.is_a(Type3d::Node));
        assert!(!Type3d::View3D.is_a(Type3d::Object3D));
    }

    #[test]
    fn every_member_is_found_by_its_qml_name() {
        for &p in Prop3d::ALL {
            assert_eq!(Prop3d::from_qml_name(p.qml_name()), Some(p));
        }
    }

    #[test]
    fn baked_lighting_is_read_off_the_model_the_light_and_the_environment() {
        use crate::scene::{BakeMode, Lightmapper};
        let (mut g, view, model, _) = cube();
        let light = 2;
        g.set(
            light,
            "bakeMode",
            MapValue::Number(enums::bake_mode::ALL as f64),
        );
        let lightmap = g.add(Type3d::BakedLightmap);
        g.set(lightmap, "key", MapValue::Text("box".into()));
        g.set(model, "usedInBakedLighting", MapValue::Bool(true))
            .set(model, "bakedLightmap", MapValue::Object(lightmap))
            .set(model, "texelsPerUnit", MapValue::Number(4.0));
        let mapper = g.add(Type3d::Lightmapper);
        g.set(mapper, "samples", MapValue::Number(16.0)).set(
            mapper,
            "source",
            MapValue::Url("file:baked.bin".into()),
        );
        let env = g.add(Type3d::SceneEnvironment);
        g.set(env, "lightmapper", MapValue::Object(mapper));
        g.set(view, "environment", MapValue::Object(env));

        let built = build(&g, view);
        let node = built.scene.node(built.ids[&model]).unwrap();
        let baked = node.baked.as_ref().expect("used in baked lighting");
        assert_eq!(baked.key.as_deref(), Some("box"));
        assert_eq!(baked.texels_per_unit, 4.0);
        // No file was read: the model is drawn as it is.
        assert!(baked.lightmap.is_none());
        assert_eq!(
            built.scene.node(built.ids[&light]).unwrap().bake_mode,
            BakeMode::All
        );
        let lm = built.scene.environment().lightmapper.as_ref().unwrap();
        assert_eq!(
            *lm,
            Lightmapper {
                samples: 16,
                source: "file:baked.bin".into(),
                ..Lightmapper::default()
            }
        );

        // A disabled lightmap is baked into nothing, though the model still
        // takes part.
        g.set(lightmap, "enabled", MapValue::Bool(false));
        let built = build(&g, view);
        let node = built.scene.node(built.ids[&model]).unwrap();
        assert_eq!(node.baked.as_ref().unwrap().key, None);
    }

    #[test]
    fn a_model_out_of_baked_lighting_has_no_part_in_it() {
        let (g, view, model, _) = cube();
        let built = build(&g, view);
        let node = built.scene.node(built.ids[&model]).unwrap();
        assert!(node.baked.is_none());
        assert!(built.scene.environment().lightmapper.is_none());
    }

    #[test]
    fn a_keyed_model_draws_the_files_mesh_with_its_map() {
        use crate::lightmap::{Entry, Lightmaps};
        use crate::mesh::Mesh;
        use crate::scene::{MeshSource, Primitive};
        let (mut g, view, model, _) = cube();
        let lightmap = g.add(Type3d::BakedLightmap);
        g.set(lightmap, "key", MapValue::Text("box".into()));
        g.set(model, "usedInBakedLighting", MapValue::Bool(true))
            .set(model, "bakedLightmap", MapValue::Object(lightmap));
        let mut mesh = Mesh::primitive(Primitive::Rectangle);
        mesh.lightmap_uvs = vec![[0.0, 0.0]; mesh.positions.len()];
        g.set_lightmaps(Arc::new(Loaded::new(&Lightmaps {
            entries: vec![Entry {
                key: "box".into(),
                mesh,
                width: 1,
                height: 1,
                texels: vec![[0.5, 0.5, 0.5, 1.0]],
                parts: Vec::new(),
            }],
        })));
        let built = build(&g, view);
        let node = built.scene.node(built.ids[&model]).unwrap();
        assert!(node.baked.as_ref().unwrap().lightmap.is_some());
        let NodeKind::Model(m) = &node.kind else {
            panic!("a model");
        };
        assert!(matches!(m.mesh, MeshSource::Custom(_)), "the file's mesh");

        // A key the file does not have draws the model's own mesh, unlit
        // by any map.
        g.set(lightmap, "key", MapValue::Text("other".into()));
        let built = build(&g, view);
        let node = built.scene.node(built.ids[&model]).unwrap();
        assert!(node.baked.as_ref().unwrap().lightmap.is_none());
        let NodeKind::Model(m) = &node.kind else {
            panic!("a model");
        };
        assert!(matches!(m.mesh, MeshSource::Primitive(Primitive::Cube)));
    }
}
