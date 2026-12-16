//! `Texture`: an image a material samples, loaded when a view first draws
//! with it.

use std::cell::RefCell;

use ljos::item::ljos_3d::{self, CubePixels, PixelEncoding, TextureImage, TexturePixels, Tiling};
use ljos::item::{self, ImageEncoding, ImageHandle, kurbo};
use ljos::prelude::*;

use crate::Object3D;
use crate::source::EngineSource;

use ljos::item::ljos_3d::qml::defaults as d;
pub(crate) use ljos::item::ljos_3d::qml::enums::{filter, tiling};

fn texture_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "MappingMode",
            vec![("UV", 0), ("Environment", 1), ("LightProbe", 2)],
        ),
        (
            "TilingMode",
            vec![
                ("ClampToEdge", i64::from(tiling::CLAMP_TO_EDGE)),
                ("MirroredRepeat", i64::from(tiling::MIRRORED_REPEAT)),
                ("Repeat", i64::from(tiling::REPEAT)),
            ],
        ),
        (
            "Filter",
            vec![
                ("None", i64::from(filter::NONE)),
                ("Nearest", i64::from(filter::NEAREST)),
                ("Linear", i64::from(filter::LINEAR)),
            ],
        ),
    ]
}

/// `Texture`: the picture at `source`, laid over a mesh's UV coordinates.
///
/// The picture is read when a view first draws a material that has it,
/// through the image cache, so a picture an `Image` shows is not decoded
/// twice. Until it is ready the material draws as if it had no map; the
/// views that drew it are painted again when it arrives.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick3D",
    name = "Texture",
    extends = Object3D,
    enums = texture_enums
)]
pub struct Texture {
    #[ljos(base)]
    pub object3d: Object3D,
    #[ljos(notify)]
    pub source: Url,
    /// An item drawn into the texture, live, instead of `source`.
    #[ljos(notify, object = "Item")]
    pub source_item: Option<ObjectId>,
    /// Pixels given as data instead of `source`.
    #[ljos(notify, object = "TextureData")]
    pub texture_data: Option<ObjectId>,
    #[ljos(notify)]
    pub scale_u: f64,
    #[ljos(notify)]
    pub scale_v: f64,
    #[ljos(notify)]
    pub position_u: f64,
    #[ljos(notify)]
    pub position_v: f64,
    /// Degrees, about the pivot.
    #[ljos(notify, rename = "rotationUV")]
    pub rotation_uv: f64,
    #[ljos(notify)]
    pub pivot_u: f64,
    #[ljos(notify)]
    pub pivot_v: f64,
    #[ljos(notify)]
    pub flip_u: bool,
    #[ljos(notify)]
    pub flip_v: bool,
    /// Which of a mesh's two UV sets the texture is laid out by.
    #[ljos(notify, rename = "indexUV")]
    pub index_uv: i32,
    /// Kept: a material reads its maps by UV and a light probe as one.
    #[ljos(notify, enumeration = "MappingMode")]
    pub mapping_mode: i32,
    #[ljos(notify, enumeration = "TilingMode")]
    pub tiling_mode_horizontal: i32,
    #[ljos(notify, enumeration = "TilingMode")]
    pub tiling_mode_vertical: i32,
    /// Kept: no texture here has depth.
    #[ljos(notify, enumeration = "TilingMode")]
    pub tiling_mode_depth: i32,
    #[ljos(notify, enumeration = "Filter")]
    pub min_filter: i32,
    #[ljos(notify, enumeration = "Filter")]
    pub mag_filter: i32,
    #[ljos(notify, enumeration = "Filter")]
    pub mip_filter: i32,
    #[ljos(notify)]
    pub generate_mipmaps: bool,
    /// Kept: pictures here are read top row first, as Qt orients them.
    #[ljos(notify)]
    pub auto_orientation: bool,
    #[ljos(skip)]
    loaded: RefCell<Loaded>,
}

impl Default for Texture {
    fn default() -> Self {
        Texture {
            object3d: Object3D::default(),
            source: Url::default(),
            source_item: None,
            texture_data: None,
            scale_u: d::texture::SCALE_U,
            scale_v: d::texture::SCALE_V,
            position_u: d::texture::POSITION_U,
            position_v: d::texture::POSITION_V,
            rotation_uv: d::texture::ROTATION_UV,
            pivot_u: d::texture::PIVOT_U,
            pivot_v: d::texture::PIVOT_V,
            flip_u: d::texture::FLIP_U,
            flip_v: d::texture::FLIP_V,
            index_uv: d::texture::INDEX_UV,
            mapping_mode: 0,
            tiling_mode_horizontal: d::texture::TILING_MODE,
            tiling_mode_vertical: d::texture::TILING_MODE,
            tiling_mode_depth: d::texture::TILING_MODE,
            min_filter: d::texture::MIN_FILTER,
            mag_filter: d::texture::MAG_FILTER,
            mip_filter: d::texture::MIP_FILTER,
            generate_mipmaps: d::texture::GENERATE_MIPMAPS,
            auto_orientation: d::texture::AUTO_ORIENTATION,
            loaded: RefCell::new(Loaded::default()),
        }
    }
}

/// `CubeMapTexture`: six square pictures round the scene, in the order X+,
/// X-, Y+, Y-, Z+ and Z-. Its `source` is a KTX file of a cube, six files
/// parted by `;`, or one name with `%p` in it for `posx`, `negx`, `posy`,
/// `negy`, `posz` and `negz` in turn. It is the sky box of a
/// `SceneEnvironment.SkyBoxCubeMap` and a snippet's `samplerCube`.
///
/// `sourceItem` and `textureData`, which the documentation says a cube map
/// does not take, are warned of and the `source` shown.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "CubeMapTexture", extends = Texture)]
pub struct CubeMapTexture {
    #[ljos(base)]
    pub texture: Texture,
    #[ljos(skip)]
    cube: RefCell<CubeLoad>,
}

/// What has come of reading a cube's faces.
#[derive(Debug, Default)]
struct CubeLoad {
    urls: Vec<String>,
    state: CubeState,
    /// The warnings given for these faces, so a paint does not repeat them.
    said: Vec<String>,
}

#[derive(Debug, Default)]
enum CubeState {
    #[default]
    Idle,
    /// Being read: the faces that have come, and the views to paint again.
    Reading(Vec<Option<ImageHandle>>, Vec<ObjectId>),
    Ready(TextureImage),
    Failed,
}

/// The files of a cube map's `source`: one (a cube file), six, or as many
/// as a `;` list names, which is no cube unless six.
fn faces(source: &str) -> Vec<String> {
    const SIDES: [&str; 6] = ["posx", "negx", "posy", "negy", "posz", "negz"];
    if source.is_empty() {
        Vec::new()
    } else if source.contains(';') {
        source.split(';').map(|f| f.trim().to_owned()).collect()
    } else if let Some(mark) = ["%p", "%25p"].into_iter().find(|m| source.contains(m)) {
        // A url property holds `%p` escaped, as `%25p`.
        SIDES.iter().map(|p| source.replace(mark, p)).collect()
    } else {
        vec![source.to_owned()]
    }
}

/// Warns once for the faces now read.
fn say(e: &Engine, obj: ObjectId, what: String) {
    let new = e
        .with(obj, |c: &CubeMapTexture| {
            let mut load = c.cube.borrow_mut();
            let new = !load.said.contains(&what);
            if new {
                load.said.push(what.clone());
            }
            new
        })
        .unwrap_or(false);
    if new {
        e.warn(format!("QtQuick3D CubeMapTexture: {what}"));
    }
}

/// The cube the faces `faces` make, or why they make none.
fn cube_of_faces(faces: &[ImageHandle]) -> Result<CubePixels, String> {
    if let [strip] = faces {
        // A cube file decodes to its six faces one under another.
        let (w, h) = (strip.width(), strip.height());
        if strip.encoding() != ImageEncoding::Rgbe || h != w * 6 {
            return Err("a single file is no cube map unless a KTX file of six faces".to_owned());
        }
        return CubePixels::from_rgbe(w, &strip.data_to_upload())
            .ok_or_else(|| "the cube file could not be read".to_owned());
    }
    let across = faces[0].width();
    if faces
        .iter()
        .any(|f| f.width() != across || f.height() != across)
    {
        return Err("the six faces of a cube map are square and all the same size".to_owned());
    }
    let rgbe = faces
        .iter()
        .filter(|f| f.encoding() == ImageEncoding::Rgbe)
        .count();
    let data: Vec<_> = faces.iter().map(ImageHandle::data_to_upload).collect();
    let made = match rgbe {
        0 => CubePixels::from_srgb(across, std::array::from_fn(|i| &*data[i])),
        6 => CubePixels::from_rgbe(
            across,
            &data
                .iter()
                .flat_map(|d| d.iter().copied())
                .collect::<Vec<u8>>(),
        ),
        _ => return Err("the faces mix high dynamic range pictures and others".to_owned()),
    };
    made.ok_or_else(|| "the faces could not be read".to_owned())
}

/// The cube `obj` shows, read the first time a view asks for it.
fn cube(e: &Engine, view: ObjectId, obj: ObjectId) -> Option<TextureImage> {
    let source = item::prop(e, obj, Texture::SOURCE);
    let urls: Vec<String> = faces(source.0.as_str())
        .iter()
        .map(|f| e.resolve_url(obj, f))
        .collect();
    e.with(obj, |c: &CubeMapTexture| {
        let mut load = c.cube.borrow_mut();
        if load.urls != urls {
            *load = CubeLoad {
                urls: urls.clone(),
                ..CubeLoad::default()
            };
        }
    })
    .ok()?;
    if item::prop(e, obj, Texture::SOURCE_ITEM).is_some()
        || item::prop(e, obj, Texture::TEXTURE_DATA).is_some()
    {
        say(
            e,
            obj,
            "a cube map takes no sourceItem or textureData; its source is shown".to_owned(),
        );
    }
    if urls.is_empty() {
        return None;
    }
    if urls.len() != 1 && urls.len() != 6 {
        say(
            e,
            obj,
            format!(
                "{}: a cube map has six faces, not {}",
                source.0.as_str(),
                urls.len()
            ),
        );
        return None;
    }
    crate::arrival::wait(e, view, obj);
    let start = e
        .with(obj, |c: &CubeMapTexture| {
            let mut load = c.cube.borrow_mut();
            match &mut load.state {
                CubeState::Ready(image) => Err(Some(image.clone())),
                CubeState::Failed => Err(None),
                CubeState::Reading(_, views) => {
                    if !views.contains(&view) {
                        views.push(view);
                    }
                    Err(None)
                }
                CubeState::Idle => {
                    load.state = CubeState::Reading(vec![None; urls.len()], vec![view]);
                    Ok(())
                }
            }
        })
        .ok()?;
    if let Err(ready) = start {
        return ready;
    }
    // Small local faces are read at once, as a Texture's picture is, so the
    // first frame shows them.
    let now: Vec<_> = urls.iter().map(|u| item::cube_now(e, u)).collect();
    if now.iter().all(Option::is_some) {
        let mut faces = Vec::with_capacity(urls.len());
        let mut why = None;
        for (url, result) in urls.iter().zip(now.into_iter().flatten()) {
            match result {
                Ok(face) => faces.push(face),
                Err(err) => {
                    why = Some(format!("{url}: {err}"));
                    break;
                }
            }
        }
        let made = match why {
            Some(why) => Err(why),
            None => cube_of_faces(&faces)
                .map(TextureImage::new)
                .map_err(|why| format!("{}: {why}", urls.join(";"))),
        };
        let state = match &made {
            Ok(image) => CubeState::Ready(image.clone()),
            Err(_) => CubeState::Failed,
        };
        e.with(obj, |c: &CubeMapTexture| c.cube.borrow_mut().state = state)
            .ok()?;
        return made.map_err(|why| say(e, obj, why)).ok();
    }
    for (i, url) in urls.iter().enumerate() {
        let wanted = urls.clone();
        item::load_cube(
            e,
            url,
            counted(e, move |e, result| face_came(e, obj, &wanted, i, result)),
        );
    }
    None
}

/// The face `i` of the cube `obj` reads from `wanted` has come.
fn face_came(
    e: &Engine,
    obj: ObjectId,
    wanted: &[String],
    i: usize,
    result: Result<ImageHandle, item::ImageLoadError>,
) {
    let failed = result
        .as_ref()
        .err()
        .map(|err| format!("{}: {err}", wanted[i]));
    let done = e
        .with(obj, |c: &CubeMapTexture| {
            let mut load = c.cube.borrow_mut();
            // A reply for faces since replaced is not these.
            if load.urls != wanted {
                return None;
            }
            let CubeState::Reading(faces, _) = &mut load.state else {
                return None;
            };
            match result {
                Ok(face) => faces[i] = Some(face),
                Err(_) => {
                    let CubeState::Reading(_, views) =
                        std::mem::replace(&mut load.state, CubeState::Failed)
                    else {
                        return None;
                    };
                    return Some((Err(String::new()), views));
                }
            }
            if faces.iter().any(Option::is_none) {
                return None;
            }
            let faces: Vec<ImageHandle> = faces.iter().flatten().cloned().collect();
            let made = cube_of_faces(&faces);
            let state = match &made {
                Ok(_) => CubeState::Idle,
                Err(_) => CubeState::Failed,
            };
            let CubeState::Reading(_, views) = std::mem::replace(&mut load.state, state) else {
                return None;
            };
            let made = made.map(|cube| {
                let image = TextureImage::new(cube);
                load.state = CubeState::Ready(image.clone());
                image
            });
            Some((made.map(|_| ()), views))
        })
        .ok()
        .flatten();
    let Some((made, views)) = done else {
        return;
    };
    match (failed, made) {
        (Some(err), _) => say(e, obj, err),
        (None, Err(why)) => say(e, obj, format!("{}: {why}", wanted.join(";"))),
        (None, Ok(())) => {}
    }
    crate::arrival::tell(e, obj);
    for view in views {
        item::repaint(e, view);
    }
}

/// What has come of reading `url`.
#[derive(Debug, Default)]
struct Loaded {
    url: String,
    state: State,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    /// Being read; the views to paint again when it is ready.
    Reading(Vec<ObjectId>),
    /// One image for every scene, so the renderer's upload of it is shared
    /// and kept while any scene has it.
    Ready(TextureImage),
    /// Could not be read: drawn without, and not read again until the
    /// source changes.
    Failed,
}

/// A decoded picture as the 3D renderer reads it.
#[derive(Debug)]
pub(crate) struct ImagePixels(pub(crate) ImageHandle);

impl ImagePixels {
    fn encoding_of(image: &ImageHandle) -> PixelEncoding {
        match image.encoding() {
            ImageEncoding::Premultiplied => PixelEncoding::Srgb8Premultiplied,
            ImageEncoding::Straight => PixelEncoding::Srgb8Straight,
            ImageEncoding::Rgbe => PixelEncoding::Rgbe,
        }
    }
}

impl TexturePixels for ImagePixels {
    fn id(&self) -> u64 {
        self.0.id()
    }

    fn size(&self) -> [u32; 2] {
        [self.0.width(), self.0.height()]
    }

    fn encoding(&self) -> PixelEncoding {
        Self::encoding_of(&self.0)
    }

    fn opaque(&self) -> bool {
        self.0.is_opaque()
    }

    fn with_pixels(&self, f: &mut dyn FnMut(&[u8])) {
        f(&self.0.data_to_upload());
    }

    fn uploaded(&self) {
        // Made again from the file if a renderer ever needs them again.
        self.0.let_go();
    }
}

/// A picture of an item as the 3D renderer reads it. Kept after the upload,
/// unlike a file's: nothing could make it again but the next picture.
#[derive(Debug)]
pub(crate) struct ItemPixels(pub(crate) ImageHandle);

impl TexturePixels for ItemPixels {
    fn id(&self) -> u64 {
        self.0.id()
    }

    fn size(&self) -> [u32; 2] {
        [self.0.width(), self.0.height()]
    }

    fn encoding(&self) -> PixelEncoding {
        ImagePixels::encoding_of(&self.0)
    }

    fn opaque(&self) -> bool {
        self.0.is_opaque()
    }

    fn with_pixels(&self, f: &mut dyn FnMut(&[u8])) {
        f(&self.0.data_to_upload());
    }
}

/// The texture `obj` as the view `view` draws it now: `None` while its
/// picture is not ready (the view is painted again when it is), or when it
/// has none. Tracked.
pub(crate) fn read(e: &Engine, view: ObjectId, obj: ObjectId) -> Option<ljos_3d::Texture> {
    ljos_3d::qml::texture(&EngineSource::new(e), view, obj)
}

/// The pixels the texture `obj` shows in `view`: its `sourceItem`'s
/// picture, its `textureData` or its loaded `source`. Tracked.
pub(crate) fn image_of(e: &Engine, view: ObjectId, obj: ObjectId) -> Option<TextureImage> {
    if !e.is::<Texture>(obj) {
        return None;
    }
    if e.is::<CubeMapTexture>(obj) {
        return cube(e, view, obj);
    }
    match item::prop(e, obj, Texture::SOURCE_ITEM) {
        // "If this property is set, the source property is ignored."
        Some(src) => {
            let picture = item::item_picture(e, view, src, item::PictureArea::Bounds)?;
            Some(TextureImage::new(ItemPixels(picture.image)))
        }
        None => {
            // "If this property is set, the source property is ignored."
            if let Some(data) = item::prop(e, obj, Texture::TEXTURE_DATA) {
                return crate::texture_data::image(e, data);
            }
            let source = item::prop(e, obj, Texture::SOURCE);
            // A source a file wrote is relative to that file, as an Image's.
            let url = e.resolve_url(obj, source.0.as_str());
            image(e, view, obj, &url)
        }
    }
}

/// The `sourceItem` of the texture `obj` and the point of it the texture
/// shows at `uv` of a mesh, where a press there lands. Untracked.
pub(crate) fn item_at(e: &Engine, obj: ObjectId, uv: [f32; 2]) -> Option<(ObjectId, kurbo::Point)> {
    e.untrack(|| {
        let src = item::prop(e, obj, Texture::SOURCE_ITEM)?;
        let [r0, r1] = ljos_3d::qml::uv_transform(&EngineSource::new(e), obj).rows();
        let at = |r: [f32; 3], tiling| {
            let t = f64::from(r[0] * uv[0] + r[1] * uv[1] + r[2]);
            // As the sampler reads it: the image the point shows.
            match ljos_3d::qml::tiling_mode(item::prop(e, obj, tiling)) {
                Tiling::ClampToEdge => t.clamp(0.0, 1.0),
                Tiling::Repeat => t.rem_euclid(1.0),
                Tiling::MirroredRepeat => 1.0 - (t.rem_euclid(2.0) - 1.0).abs(),
            }
        };
        let w: f64 = item::prop(e, src, item::Item::WIDTH);
        let h: f64 = item::prop(e, src, item::Item::HEIGHT);
        Some((
            src,
            kurbo::Point::new(
                at(r0, Texture::TILING_MODE_HORIZONTAL) * w,
                at(r1, Texture::TILING_MODE_VERTICAL) * h,
            ),
        ))
    })
}

/// A file's picture, let go if no view draws it: a scene holds what the
/// states it is not in show, and what its emitters show before they emit.
/// A view that draws it later reads the file again.
fn unless_drawn(image: ImageHandle) -> TextureImage {
    let image = TextureImage::new(ImagePixels(image));
    image.let_go_unless_drawn();
    image
}

/// The picture at `url`, read the first time a view asks for it.
fn image(e: &Engine, view: ObjectId, obj: ObjectId, url: &str) -> Option<TextureImage> {
    if url.is_empty() {
        return None;
    }
    // The picture may come later than this read.
    crate::arrival::wait(e, view, obj);
    let start = e
        .with(obj, |t: &Texture| {
            let mut loaded = t.loaded.borrow_mut();
            if loaded.url != url {
                *loaded = Loaded {
                    url: url.to_owned(),
                    state: State::Idle,
                };
            }
            match &mut loaded.state {
                State::Ready(image) => return Err(Some(image.clone())),
                State::Failed => return Err(None),
                State::Reading(views) => {
                    if !views.contains(&view) {
                        views.push(view);
                    }
                    return Err(None);
                }
                State::Idle => {}
            }
            Ok(())
        })
        .ok()?;
    if let Err(ready) = start {
        return ready;
    }
    // A small local picture is there for the first frame, as an Image's.
    let now = item::texture_now(e, url);
    let state = match now {
        Some(Ok(image)) => State::Ready(unless_drawn(image)),
        Some(Err(ref err)) => {
            e.warn(format!("QtQuick3D Texture: {url}: {err}"));
            State::Failed
        }
        None => State::Reading(vec![view]),
    };
    let ready = match &state {
        State::Ready(image) => Some(image.clone()),
        _ => None,
    };
    let reading = matches!(state, State::Reading(_));
    let _ = e.with(obj, |t: &Texture| t.loaded.borrow_mut().state = state);
    if !reading {
        return ready;
    }
    let wanted = url.to_owned();
    item::load_texture(
        e,
        url,
        counted(e, move |e: &Engine, result: Result<_, _>| {
            let failed = result.as_ref().err().map(ToString::to_string);
            let state = match result {
                Ok(image) => State::Ready(unless_drawn(image)),
                Err(_) => State::Failed,
            };
            let views = e
                .with(obj, |t: &Texture| {
                    let mut loaded = t.loaded.borrow_mut();
                    // A reply for a source since replaced is not this one's.
                    if loaded.url != wanted {
                        return None;
                    }
                    match std::mem::replace(&mut loaded.state, state) {
                        State::Reading(views) => Some(views),
                        _ => Some(Vec::new()),
                    }
                })
                .ok()
                .flatten();
            let Some(views) = views else {
                return;
            };
            if let Some(err) = failed {
                e.warn(format!("QtQuick3D Texture: {wanted}: {err}"));
            }
            crate::arrival::tell(e, obj);
            for view in views {
                item::repaint(e, view);
            }
        }),
    );
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(w: u32, h: u32) -> ImageHandle {
        ImageHandle::from_straight(w, h, vec![255; (w * h * 4) as usize]).unwrap()
    }

    fn hdr(w: u32, h: u32) -> ImageHandle {
        ImageHandle::from_rgbe(w, h, vec![128; (w * h * 4) as usize]).unwrap()
    }

    fn why(faces: &[ImageHandle]) -> String {
        cube_of_faces(faces).map(|_| ()).unwrap_err()
    }

    #[test]
    fn a_source_names_six_faces_or_one_file() {
        let sides = faces("sky_%p.png");
        assert_eq!(sides.len(), 6);
        assert_eq!(sides[0], "sky_posx.png");
        assert_eq!(sides[5], "sky_negz.png");
        assert_eq!(faces("file:///a/sky_%25p.png")[3], "file:///a/sky_negy.png");
        assert_eq!(faces("a.png; b.png"), ["a.png", "b.png"]);
        assert_eq!(faces("sky.ktx"), ["sky.ktx"]);
        assert!(faces("").is_empty());
    }

    #[test]
    fn six_square_faces_of_a_kind_make_a_cube() {
        assert!(cube_of_faces(&[(); 6].map(|_| face(4, 4))).is_ok());
        assert!(cube_of_faces(&[(); 6].map(|_| hdr(4, 4))).is_ok());
    }

    #[test]
    fn faces_that_are_not_square_make_no_cube() {
        let mut faces = [(); 6].map(|_| face(4, 4));
        faces[2] = face(4, 2);
        assert!(why(&faces).contains("square"), "{}", why(&faces));
        // Not one of them square, all the same size.
        let wide = [(); 6].map(|_| face(4, 2));
        assert!(why(&wide).contains("square"), "{}", why(&wide));
    }

    #[test]
    fn faces_of_different_sizes_make_no_cube() {
        let mut faces = [(); 6].map(|_| face(4, 4));
        faces[5] = face(8, 8);
        assert!(why(&faces).contains("same size"), "{}", why(&faces));
    }

    #[test]
    fn faces_mixing_high_dynamic_range_and_not_make_no_cube() {
        let mut faces = [(); 6].map(|_| face(4, 4));
        faces[0] = hdr(4, 4);
        assert!(why(&faces).contains("mix"), "{}", why(&faces));
    }

    #[test]
    fn one_file_is_a_cube_only_as_six_stacked_faces() {
        assert!(cube_of_faces(&[hdr(4, 24)]).is_ok());
        assert!(why(&[hdr(4, 4)]).contains("KTX"));
        assert!(why(&[face(4, 24)]).contains("KTX"));
    }
}

/// How many pictures the engine's textures are still waiting for.
#[derive(Default)]
struct Waiting(std::cell::Cell<usize>);

/// `reply`, counted among the pictures still to come until it is called.
fn counted<R: 'static>(
    e: &Engine,
    reply: impl FnOnce(&Engine, R) + 'static,
) -> impl FnOnce(&Engine, R) + 'static {
    let waiting = e.extension::<Waiting>();
    waiting.0.set(waiting.0.get() + 1);
    move |e: &Engine, got: R| {
        let waiting = e.extension::<Waiting>();
        waiting.0.set(waiting.0.get().saturating_sub(1));
        reply(e, got);
        // Whatever path the reply took, the last one in lets a bake look
        // again.
        if waiting.0.get() == 0 {
            crate::lightmap::came(e);
        }
    }
}

/// Whether a texture's picture is still on its way: a bake waits for it.
pub(crate) fn reading(e: &Engine) -> bool {
    e.extension::<Waiting>().0.get() > 0
}
