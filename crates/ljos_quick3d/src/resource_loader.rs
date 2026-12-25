//! `ResourceLoader`: textures, geometries and mesh files put on the GPU
//! before anything draws them, and kept there while they are listed.
//!
//! What a model draws is uploaded the first frame it is drawn, and let go
//! the first frame nothing draws it. A model that is shown now and then
//! pays for the upload each time it comes back; one that appears late
//! makes that frame long. The loader is in the scene as a node that draws
//! nothing and holds what it lists (`ljos_3d::Resident`), so the renderer
//! uploads it at once and keeps it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use ljos::item;
use ljos::item::ljos_3d::mesh_file::MeshFile;
use ljos::prelude::*;

use crate::Object3D;

/// `ResourceLoader` (QtQuick3D).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "ResourceLoader", extends = Object3D)]
pub struct ResourceLoader {
    #[ljos(base)]
    pub object3d: Object3D,
    /// `Texture`s.
    #[ljos(notify, list, holds = "Texture")]
    pub textures: LjosList,
    /// `Geometry` objects.
    #[ljos(notify, list, holds = "Geometry")]
    pub geometries: LjosList,
    /// Mesh files by URL, as a `Model`'s `source` names one.
    #[ljos(notify)]
    pub mesh_sources: Value,
    #[ljos(skip)]
    files: Files,
}

/// The files `meshSources` names, by resolved URL: `None` while one is
/// read, or when it could not be.
#[derive(Default)]
struct Files(RefCell<HashMap<String, Option<Arc<MeshFile>>>>);

impl fmt::Debug for Files {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.borrow().keys()).finish()
    }
}

/// The mesh files the loader `obj` lists that are read, in its order. One
/// not read yet is asked for, and `view` is drawn again when it is there.
/// Tracked.
pub(crate) fn mesh_files(e: &Engine, view: ObjectId, obj: ObjectId) -> Vec<Arc<MeshFile>> {
    if !e.is::<ResourceLoader>(obj) {
        return Vec::new();
    }
    let Value::List(list) = e.read(obj, ResourceLoader::MESH_SOURCES.index) else {
        return Vec::new();
    };
    let urls: Vec<String> = list
        .iter()
        .filter(|v| matches!(v, Value::String(_) | Value::Url(_)))
        .map(|v| v.to_js_string().to_string())
        // `#Cube` and the other built-in meshes are made, not read, and
        // stay with the renderer anyway.
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        // Relative to the file that wrote it, as a Model's source.
        .map(|s| e.resolve_url(obj, &s))
        .collect();
    crate::arrival::wait(e, view, obj);
    let wanted = e
        .with(obj, |r: &ResourceLoader| {
            let mut files = r.files.0.borrow_mut();
            files.retain(|url, _| urls.contains(url));
            let mut wanted = Vec::new();
            for url in &urls {
                if !files.contains_key(url) {
                    files.insert(url.clone(), None);
                    wanted.push(url.clone());
                }
            }
            wanted
        })
        .unwrap_or_default();
    for url in wanted {
        // A file already read answers at once, inside this read: it is
        // taken below, and telling the read would only run it again.
        let now = Rc::new(Cell::new(true));
        let answered_now = now.clone();
        let key = url.clone();
        crate::mesh_source::load(e, &url, move |e, got| {
            let Ok(file) = got else {
                // Said by the read; not asked for again until it is listed
                // again.
                return;
            };
            let kept = e.with(obj, |r: &ResourceLoader| {
                let mut files = r.files.0.borrow_mut();
                files.get_mut(&key).map(|slot| *slot = Some(file)).is_some()
            });
            if kept.unwrap_or(false) && !answered_now.get() {
                crate::arrival::tell(e, obj);
                item::repaint(e, view);
            }
        });
        now.set(false);
    }
    e.with(obj, |r: &ResourceLoader| {
        let files = r.files.0.borrow();
        urls.iter()
            .filter_map(|url| files.get(url).cloned().flatten())
            .collect()
    })
    .unwrap_or_default()
}
