use std::path::{Path, PathBuf};

use super::*;

// The scenarios' models, made by features/quick3d/models/gen.py.
fn models() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../features/quick3d/models")
}

fn model(name: &str) -> Vec<u8> {
    std::fs::read(models().join(name)).unwrap()
}

fn beside(uri: &str) -> Result<Vec<u8>, String> {
    std::fs::read(models().join(uri)).map_err(|e| e.to_string())
}

fn load(name: &str) -> Asset {
    parse(&model(name)).unwrap().build(&mut beside).unwrap()
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

#[test]
fn a_square_with_its_buffer_inside_is_one_unlit_red_model() {
    let doc = parse(&model("square.gltf")).unwrap();
    assert!(doc.external_uris().is_empty(), "a data URI is no file");
    let asset = doc.build(&mut |_| panic!("nothing to fetch")).unwrap();
    assert_eq!(asset.roots, [0]);
    assert_eq!(asset.nodes[0].name.as_deref(), Some("square"));
    let m = &asset.materials[0].material;
    assert_eq!(m.base_color, Color::rgb(1.0, 0.0, 0.0));
    assert_eq!(m.lighting, Lighting::None);
    let (min, max) = asset.bounds.unwrap();
    assert!(near(min, Vec3::new(-50.0, -50.0, 0.0)) && near(max, Vec3::new(50.0, 50.0, 0.0)));
    let mesh = asset.meshes[0].primitives[0].geometry.to_mesh().unwrap();
    assert_eq!(mesh.positions.len(), 4);
    assert_eq!(mesh.indices, [0, 1, 2, 0, 2, 3]);
    assert_eq!(mesh.uvs[2], [1.0, 0.0]);
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
}

#[test]
fn a_matrix_and_a_scale_place_the_children_of_a_parent() {
    let doc = parse(&model("pair.gltf")).unwrap();
    assert_eq!(doc.external_uris(), ["pair.bin"]);
    let asset = doc.build(&mut beside).unwrap();
    assert_eq!(asset.roots, [0]);
    assert_eq!(asset.nodes[0].children, [1, 2]);
    assert!(near(
        asset.nodes[1].transform.position,
        Vec3::new(-50.0, 0.0, 0.0)
    ));
    assert!(near(asset.nodes[1].transform.scale, Vec3::ONE));
    assert!(near(
        asset.nodes[2].transform.scale,
        Vec3::new(0.5, 0.5, 0.5)
    ));
    // Left: -50 ± 20; right: 50 ± 10.
    let (min, max) = asset.bounds.unwrap();
    assert!(near(min, Vec3::new(-70.0, -20.0, 0.0)), "{min:?}");
    assert!(near(max, Vec3::new(60.0, 20.0, 0.0)), "{max:?}");
    let colour = |n: usize| {
        let mesh = asset.nodes[n].mesh.unwrap();
        asset.materials[asset.meshes[mesh].primitives[0].material]
            .material
            .base_color
    };
    assert_eq!(colour(1), Color::rgb(0.0, 1.0, 0.0));
    assert_eq!(colour(2), Color::rgb(0.0, 0.0, 1.0));
}

#[test]
fn a_binary_file_keeps_its_texture_beside_its_factors() {
    let asset = load("cube.glb");
    let m = &asset.materials[0];
    assert_eq!(m.material.metalness, 0.0);
    assert_eq!(m.material.roughness, 0.5);
    assert_eq!(m.material.lighting, Lighting::Fragment);
    assert_eq!(m.material.cull_mode, CullMode::Back);
    // 0.35 linear is about 0.626 in sRGB.
    assert!((m.material.base_color.g - 0.626).abs() < 1e-3);
    let base = m.textures.base_color.as_ref().unwrap();
    assert_eq!((base.image.width, base.image.height), (4, 4));
    assert_eq!(
        &base.image.rgba[..8],
        &[255, 255, 255, 255, 160, 160, 160, 255]
    );
    assert_eq!(base.uv_set, 0);
    assert_eq!(
        base.sampler,
        Sampler {
            mag: Filter::Nearest,
            min: Filter::Nearest,
            mipmap: None,
            wrap_s: Wrap::ClampToEdge,
            wrap_t: Wrap::ClampToEdge,
        }
    );
    assert!(m.textures.normal.is_none());
    let g = &asset.meshes[0].primitives[0].geometry;
    let semantics: Vec<_> = g.attributes().iter().map(|a| a.semantic).collect();
    assert_eq!(
        semantics,
        [
            Semantic::Position,
            Semantic::Normal,
            Semantic::TexCoord0,
            Semantic::Tangent,
            Semantic::Index
        ]
    );
    assert_eq!(g.stride(), (3 + 3 + 2 + 4) * 4);
    let (min, max) = asset.bounds.unwrap();
    assert!(near(min, Vec3::new(-50.0, -100.0, -50.0)), "{min:?}");
    assert!(near(max, Vec3::new(50.0, 100.0, 50.0)), "{max:?}");
}

#[test]
fn the_scene_gets_a_group_for_each_node_and_a_model_for_each_primitive() {
    let asset = load("pair.gltf");
    let mut scene = Scene::new();
    let root = scene.add(None, Node::new(NodeKind::Group));
    asset.add_to(&mut scene, root);
    let walked = scene.walk();
    // The root, the pair, left and right, and a model under each side.
    assert_eq!(walked.len(), 6);
    let models: Vec<_> = walked
        .iter()
        .filter(|(_, n, _)| matches!(n.kind, NodeKind::Model(_)))
        .map(|(_, _, world)| world.translation())
        .collect();
    assert_eq!(models.len(), 2);
    assert!(models.iter().any(|t| near(*t, Vec3::new(-50.0, 0.0, 0.0))));
    assert!(models.iter().any(|t| near(*t, Vec3::new(50.0, 0.0, 0.0))));
}

#[test]
fn a_primitive_without_a_material_gets_the_one_gltf_defines() {
    let text = std::str::from_utf8(&model("square.gltf"))
        .unwrap()
        .replace("\"material\": 0", "\"mode\": 4");
    let asset = parse(text.as_bytes()).unwrap().build(&mut beside).unwrap();
    let p = &asset.meshes[0].primitives[0];
    let m = &asset.materials[p.material].material;
    assert_eq!((m.metalness, m.roughness), (1.0, 1.0));
    assert_eq!(m.base_color, Color::WHITE);
}

#[test]
fn a_specular_glossiness_material_draws_as_a_specular_glossy_one() {
    let asset = load("specgloss.gltf");
    let m = &asset.materials[0];
    assert_eq!(m.material.metalness, 0.0);
    // Its colour is the diffuse factor's, black, not the metallic-roughness
    // one's that it does not give, which is white.
    assert_eq!(m.material.base_color, Color::rgb(0.0, 0.0, 0.0));
    // The glossiness stands where the roughness would.
    assert_eq!(m.material.roughness, 0.5);
    let sg = m.textures.specular_glossy.expect("specular-glossy");
    assert_eq!(sg.specular, [0.2158605; 3]);
    let Material::Principled(drawn) = scene_material(m) else {
        panic!("principled");
    };
    assert_eq!(drawn.maps.surface.specular_glossy, Some(sg));
    assert_eq!(drawn.maps.roughness_channel, Channel::A);
}

#[test]
fn a_metal_roughness_material_has_no_specular_glossiness() {
    let asset = load("square.gltf");
    assert_eq!(asset.materials[0].textures.specular_glossy, None);
}

#[test]
fn a_buffer_that_cannot_be_read_names_its_file() {
    let doc = parse(&model("pair.gltf")).unwrap();
    let err = doc
        .build(&mut |uri| Err(format!("{uri}: no such file")))
        .unwrap_err();
    assert!(
        matches!(&err, LoadError::Buffer { uri, .. } if uri == "pair.bin"),
        "{err}"
    );
    assert!(err.to_string().contains("pair.bin"));
}

#[test]
fn a_buffer_shorter_than_it_says_is_an_error() {
    let err = parse(&model("pair.gltf"))
        .unwrap()
        .build(&mut |_| Ok(vec![0; 10]))
        .unwrap_err();
    assert!(err.to_string().contains("10 bytes"), "{err}");
}

#[test]
fn json_that_does_not_parse_is_an_error_not_a_panic() {
    let err = parse(br#"{"asset": {"version": "2.0"}, "nodes": ["#).unwrap_err();
    assert!(matches!(err, LoadError::Parse(_)), "{err}");
}

#[test]
fn a_reference_to_what_the_file_lacks_is_an_error() {
    let err = parse(br#"{"asset":{"version":"2.0"},"nodes":[{"mesh":3}]}"#).unwrap_err();
    assert!(err.to_string().contains("nodes[0].mesh"), "{err}");
}

#[test]
fn a_file_without_nodes_is_an_error() {
    let err = parse(br#"{"asset":{"version":"2.0"}}"#)
        .unwrap()
        .build(&mut beside)
        .unwrap_err();
    assert_eq!(err, LoadError::Empty);
}

#[test]
fn nodes_that_loop_are_refused() {
    let err = parse(br#"{"asset":{"version":"2.0"},"nodes":[{"children":[1]},{"children":[0]}]}"#)
        .unwrap()
        .build(&mut beside)
        .unwrap_err();
    assert!(err.to_string().contains("ancestor"), "{err}");
}

/// A file of `nodes` written out as `{"children": …}` objects, no scene.
fn of_children(nodes: &[Vec<usize>]) -> Vec<u8> {
    let nodes: Vec<String> = nodes
        .iter()
        .map(|c| {
            let c: Vec<String> = c.iter().map(usize::to_string).collect();
            format!(r#"{{"children":[{}]}}"#, c.join(","))
        })
        .collect();
    format!(
        r#"{{"asset":{{"version":"2.0"}},"nodes":[{}]}}"#,
        nodes.join(",")
    )
    .into_bytes()
}

/// How a file builds, or a failure that names what took so long. Checking
/// for loops once cost each node a walk up to its root, so a chain of
/// these lengths took minutes to hours (#1493); one pass takes
/// milliseconds, so the minute allowed here is never a close call.
fn built_within_a_minute(bytes: Vec<u8>, what: &'static str) -> Result<Asset, LoadError> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(parse(&bytes).and_then(|d| d.build(&mut beside)));
    });
    rx.recv_timeout(std::time::Duration::from_secs(60))
        .unwrap_or_else(|_| panic!("{what} took over a minute to build: is a node walk quadratic?"))
}

// A long chain, each node holding the one before it.
const CHAIN: usize = 200_000;

#[test]
fn a_long_chain_of_nodes_builds_in_one_pass() {
    let nodes: Vec<Vec<usize>> = (0..CHAIN)
        .map(|i| if i == 0 { vec![] } else { vec![i - 1] })
        .collect();
    let asset = built_within_a_minute(of_children(&nodes), "a 200 000-node chain").unwrap();
    assert_eq!(asset.roots, [CHAIN - 1]);
}

#[test]
fn a_long_chain_hanging_from_a_loop_is_refused_in_one_pass() {
    // The top two hold each other, so every node below walks into the loop.
    let mut nodes: Vec<Vec<usize>> = (0..CHAIN)
        .map(|i| if i == 0 { vec![] } else { vec![i - 1] })
        .collect();
    nodes[CHAIN - 2].push(CHAIN - 1);
    nodes[CHAIN - 1] = vec![CHAIN - 2];
    let err =
        built_within_a_minute(of_children(&nodes), "a looping 200 000-node chain").unwrap_err();
    assert_eq!(
        err,
        LoadError::Parse(format!("node {} is its own ancestor", CHAIN - 2))
    );
}

#[test]
fn the_lowest_node_of_any_loop_is_named_whichever_is_found_first() {
    // Node 0 hangs from the loop of 5 and 6, which a walk from node 0
    // finds first; 2 and 3 are a loop of their own.
    let nodes = [
        vec![],
        vec![],
        vec![3],
        vec![2],
        vec![],
        vec![0, 6],
        vec![5],
    ];
    let err = parse(&of_children(&nodes))
        .unwrap()
        .build(&mut beside)
        .unwrap_err();
    assert_eq!(
        err,
        LoadError::Parse("node 2 is its own ancestor".to_owned())
    );
}

#[test]
fn a_node_held_twice_is_still_refused_as_such() {
    let err = parse(&of_children(&[vec![2], vec![2], vec![]]))
        .unwrap()
        .build(&mut beside)
        .unwrap_err();
    assert_eq!(
        err,
        LoadError::Parse("node 2 is the child of more than one node".to_owned())
    );
}

#[test]
fn a_file_without_a_scene_shows_the_nodes_nothing_holds() {
    let asset = parse(br#"{"asset":{"version":"2.0"},"nodes":[{"children":[2]},{},{}]}"#)
        .unwrap()
        .build(&mut beside)
        .unwrap();
    assert_eq!(asset.roots, [0, 1]);
    assert_eq!(asset.bounds, None);
}

#[test]
fn an_accessor_past_its_view_leaves_its_primitive_out_with_a_warning() {
    let text = std::str::from_utf8(&model("square.gltf"))
        .unwrap()
        .replacen("\"count\": 4", "\"count\": 400", 1);
    let asset = parse(text.as_bytes()).unwrap().build(&mut beside).unwrap();
    assert!(asset.meshes[0].primitives.is_empty());
    assert!(
        asset.warnings[0].contains("runs past"),
        "{:?}",
        asset.warnings
    );
}

#[test]
fn an_index_past_the_vertices_leaves_its_primitive_out() {
    // The square's six indices end its buffer; make the first one 9.
    let doc = parse(&model("square.gltf")).unwrap();
    let mut buffer = data_uri(
        doc.document
            .buffers()
            .next()
            .map(|b| match b.source() {
                ::gltf::buffer::Source::Uri(u) => u.to_owned(),
                ::gltf::buffer::Source::Bin => unreachable!(),
            })
            .unwrap()
            .as_str(),
    )
    .unwrap();
    let at = buffer.len() - 12;
    buffer[at..at + 2].copy_from_slice(&9u16.to_le_bytes());
    let text = std::str::from_utf8(&model("square.gltf"))
        .unwrap()
        .to_owned();
    let start = text.find("data:").unwrap();
    let end = start + text[start..].find('"').unwrap();
    let text = format!("{}{}{}", &text[..start], "pair-broken.bin", &text[end..]);
    let asset = parse(text.as_bytes())
        .unwrap()
        .build(&mut |_| Ok(buffer.clone()))
        .unwrap();
    assert!(asset.meshes[0].primitives.is_empty());
    assert!(
        asset.warnings[0].contains("index 9"),
        "{:?}",
        asset.warnings
    );
}

#[test]
fn an_image_that_does_not_decode_is_a_warning_and_the_factors_stay() {
    let mut glb = model("cube.glb");
    // The PNG's signature, wherever the chunk put it, made into nonsense.
    let at = glb.windows(4).position(|w| w == b"\x89PNG").unwrap();
    glb[at..at + 4].copy_from_slice(b"JUNK");
    let asset = parse(&glb).unwrap().build(&mut beside).unwrap();
    assert!(asset.materials[0].textures.base_color.is_none());
    assert_eq!(asset.materials[0].material.roughness, 0.5);
    assert!(
        asset.warnings[0].contains("image 0"),
        "{:?}",
        asset.warnings
    );
}

#[test]
fn base64_decodes_with_and_without_padding() {
    assert_eq!(base64("aGVsbG8=").unwrap(), b"hello");
    assert_eq!(base64("aGVsbG8").unwrap(), b"hello");
    assert_eq!(base64("aGVsbG8h").unwrap(), b"hello!");
    assert_eq!(base64("").unwrap(), b"");
    assert!(base64("a").is_none());
    assert!(base64("a*==").is_none());
    assert!(data_uri("data:text/plain,hello").is_err());
}

// What a reader of files from anywhere must survive: every prefix of a
// real file, and a real file with bytes changed. Neither may panic, and
// each is either an asset or an error.
fn survives(bytes: &[u8]) {
    if let Ok(doc) = parse(bytes) {
        let _ = doc.build(&mut |_| Ok(vec![0; 64]));
    }
}

#[test]
fn every_prefix_of_a_binary_file_is_survived() {
    let glb = model("cube.glb");
    for end in 0..glb.len() {
        survives(&glb[..end]);
    }
}

#[test]
fn every_prefix_of_a_json_file_is_survived() {
    let gltf = model("pair.gltf");
    for end in 0..gltf.len() {
        survives(&gltf[..end]);
    }
}

// A fixed sequence, so a failure is the same failure every run.
fn xorshift(mut state: u32) -> impl FnMut() -> u32 {
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    }
}

fn rounds() -> usize {
    std::env::var("LJOS_GLTF_FUZZ_ROUNDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(4000)
}

#[test]
fn changed_numbers_in_a_json_file_are_survived() {
    // Changing a digit keeps the JSON parsing, so the change reaches the
    // indices, offsets, lengths and counts behind it.
    // A GLB's chunks have lengths, so its JSON only has digits changed.
    for (name, may_grow) in [("pair.gltf", true), ("cube.glb", false)] {
        let file = model(name);
        let json_end = if may_grow {
            file.len()
        } else {
            20 + u32::from_le_bytes([file[12], file[13], file[14], file[15]]) as usize
        };
        let digits: Vec<usize> = (0..json_end)
            .filter(|i| file[*i].is_ascii_digit())
            .collect();
        let mut next = xorshift(0x9e37_79b9);
        for _ in 0..rounds() {
            let mut bytes = file.clone();
            for _ in 0..1 + next() % 3 {
                let at = digits[next() as usize % digits.len()];
                bytes[at] = b'0' + (next() % 10) as u8;
            }
            if may_grow && next().is_multiple_of(4) {
                let at = digits[next() as usize % digits.len()];
                bytes.splice(at..at, *b"99999999");
            }
            survives(&bytes);
        }
    }
}

#[test]
fn changed_bytes_in_a_binary_file_are_survived() {
    let glb = model("cube.glb");
    let mut next = xorshift(0x2545_f491);
    for _ in 0..rounds() {
        let mut bytes = glb.clone();
        for _ in 0..1 + next() % 4 {
            let at = next() as usize % bytes.len();
            bytes[at] = next() as u8;
        }
        survives(&bytes);
    }
}

#[test]
fn garbage_is_survived() {
    survives(b"");
    survives(b"glTF");
    survives(b"glTF\x02\0\0\0\xff\xff\xff\xff");
    survives(b"glTF\x02\0\0\0\x14\0\0\0\xff\xff\xff\x7fJSON");
    survives(&[0xff; 300]);
    survives(br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":18446744073709551615}]}"#);
    survives(
        br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":4,"uri":"data:;base64,AAAAAA=="}],
            "bufferViews":[{"buffer":0,"byteOffset":18446744073709551610,"byteLength":100,"byteStride":4}],
            "accessors":[{"bufferView":0,"byteOffset":18446744073709551610,"componentType":5126,"count":18446744073709551615,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":0}]}],
            "nodes":[{"mesh":0,"matrix":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}]}"#,
    );
}

#[test]
fn a_material_s_textures_become_its_maps_sharing_one_picture() {
    let asset = load("cube.glb");
    let Material::Principled(m) = scene_material(&asset.materials[0]) else {
        panic!("a glTF material is principled");
    };
    let base = m.maps.base_color.as_ref().expect("the base colour map");
    let decoded = asset.materials[0].textures.base_color.as_ref().unwrap();
    // The same picture, not a copy: one upload for every material using it.
    assert_eq!(base.image.id(), decoded.image.id());
    assert_eq!(base.image.size(), [4, 4]);
    assert_eq!(base.image.encoding(), PixelEncoding::Srgb8Straight);
    assert!(base.image.opaque());
    assert_eq!(
        base.sampling,
        Sampling {
            min: texture::Filter::Nearest,
            mag: texture::Filter::Nearest,
            mip: texture::Filter::None,
            tiling_u: Tiling::ClampToEdge,
            tiling_v: Tiling::ClampToEdge,
            generate_mipmaps: false,
        }
    );
    assert!(m.maps.metalness.is_none() && m.maps.normal.is_none());
    // Building the material again keeps the picture's identity.
    let Material::Principled(again) = scene_material(&asset.materials[0]) else {
        unreachable!()
    };
    assert_eq!(again.maps.base_color.unwrap().image.id(), base.image.id());
}

#[test]
fn metal_roughness_occlusion_and_normal_textures_read_their_channels() {
    let image = Arc::new(TextureImage::new(1, 1, vec![10, 20, 30, 255]));
    let at = |uv_set| {
        Some(TextureRef {
            image: image.clone(),
            uv_set,
            sampler: Sampler::default(),
        })
    };
    let material = AssetMaterial {
        name: None,
        material: gltf_default(),
        textures: MaterialTextures {
            metallic_roughness: at(0),
            normal: at(0),
            normal_scale: 0.5,
            occlusion: at(0),
            occlusion_strength: 0.25,
            emissive: at(1),
            ..MaterialTextures::default()
        },
    };
    let Material::Principled(m) = scene_material(&material) else {
        unreachable!()
    };
    let maps = &m.maps;
    assert_eq!(maps.metalness_channel, Channel::B);
    assert_eq!(maps.roughness_channel, Channel::G);
    assert!(maps.metalness.is_some() && maps.roughness.is_some());
    assert_eq!(maps.occlusion_channel, Channel::R);
    assert_eq!((maps.normal_strength, maps.occlusion_amount), (0.5, 0.25));
    // Trilinear, as glTF leaves unset filters to the viewer.
    let s = maps.normal.as_ref().unwrap().sampling;
    assert!(s.mipmapped() && s.mip == texture::Filter::Linear);
    // A texture on the second UV set is drawn with it.
    assert_eq!(maps.emissive.as_ref().unwrap().uv_set, 1);
    assert_eq!(maps.normal.as_ref().unwrap().uv_set, 0);
}

#[test]
fn a_texture_on_the_second_uv_set_is_drawn_with_it() {
    let asset = load("uv2.gltf");
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let mesh = asset.meshes[0].primitives[0].geometry.to_mesh().unwrap();
    assert_eq!(mesh.uvs[0], [0.25, 0.25]);
    assert_eq!(mesh.uv1.len(), mesh.positions.len());
    let Material::Principled(m) = scene_material(&asset.materials[0]) else {
        unreachable!()
    };
    assert_eq!(m.maps.base_color.unwrap().uv_set, 1);
}

#[test]
fn a_skin_s_joints_and_inverse_bind_matrices_are_read() {
    let asset = load("skin.gltf");
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let skin = &asset.skins[0];
    assert_eq!(skin.joints, [0, 1]);
    assert_eq!(
        skin.inverse_bind[1].translation(),
        Vec3::new(0.0, -50.0, 0.0)
    );
    assert_eq!(asset.nodes[2].skin, Some(0));
    let mesh = asset.meshes[0].primitives[0].geometry.to_mesh().unwrap();
    assert_eq!(mesh.joints[0], [0, 0, 0, 0]);
    assert_eq!(mesh.joints[5], [1, 0, 0, 0]);
    assert_eq!(mesh.weights[5], [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_placed_skin_names_the_scene_nodes_of_its_joints() {
    let asset = load("skin.gltf");
    let mut scene = Scene::new();
    let loader = scene.add(None, Node::new(NodeKind::Group));
    let placed = asset.add_to(&mut scene, loader);
    let [(node, model)] = placed.models[..] else {
        panic!("one model: {:?}", placed.models)
    };
    assert_eq!(node, 2);
    let skin = scene.node(model).unwrap().skin.as_ref().unwrap();
    assert_eq!(
        skin.joints,
        [placed.nodes[0].unwrap(), placed.nodes[1].unwrap()]
    );
    // The knee turned a quarter turn swings the strip's top to the left.
    let palette = skin.palette(&scene);
    let top = crate::instancing::skin_point(
        &palette,
        [1, 0, 0, 0],
        [1.0, 0.0, 0.0, 0.0],
        Vec3::new(10.0, 100.0, 0.0),
    );
    assert!(near(top, Vec3::new(-50.0, 60.0, 0.0)), "{top:?}");
}

#[test]
fn morph_targets_move_the_vertices_by_their_weights() {
    let asset = load("morph.gltf");
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let mesh = asset.meshes[0].primitives[0].geometry.to_mesh().unwrap();
    assert!(mesh.positions.iter().all(|p| p[0] == 0.0 || p[0] == 100.0));
    let (min, max) = asset.bounds.unwrap();
    assert!(near(min, Vec3::new(0.0, -50.0, 0.0)) && near(max, Vec3::new(100.0, 50.0, 0.0)));
}

// What the loads below hold in geometry: each geometry once, however many
// primitives share it.
fn held(asset: &Asset) -> usize {
    let mut seen = std::collections::HashSet::new();
    asset
        .meshes
        .iter()
        .flat_map(|m| &m.primitives)
        .filter(|p| seen.insert(Arc::as_ptr(&p.geometry)))
        .map(|p| p.geometry.vertex_data().len() + p.geometry.index_data().len())
        .sum()
}

// repeated.bin's square, four corners of three floats, and its 65472 byte
// indices, each held as four bytes.
const ONE_REPEAT: usize = 4 * 3 * 4 + 65472 * 4;

// A model file of the scenarios with its JSON changed.
fn edited(name: &str, edit: impl FnOnce(&mut ::gltf::json::Value)) -> Asset {
    let mut json: ::gltf::json::Value =
        ::gltf::json::deserialize::from_slice(&model(name)).unwrap();
    edit(&mut json);
    let bytes = ::gltf::json::serialize::to_vec(&json).unwrap();
    parse(&bytes).unwrap().build(&mut beside).unwrap()
}

fn json(text: &str) -> ::gltf::json::Value {
    ::gltf::json::deserialize::from_str(text).unwrap()
}

#[test]
fn primitives_that_name_the_same_accessors_share_one_geometry() {
    let asset = load("shared.gltf");
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let primitives = &asset.meshes[0].primitives;
    assert_eq!(primitives.len(), 300, "every primitive is drawn");
    assert!(
        primitives
            .iter()
            .all(|p| Arc::ptr_eq(&p.geometry, &primitives[0].geometry)),
        "read once and shared"
    );
    assert_eq!(held(&asset), ONE_REPEAT);
}

#[test]
fn a_file_that_would_grow_past_its_budget_keeps_what_fits_and_warns_once() {
    let asset = load("unshared.gltf");
    let floor = crate::budget::FLOOR;
    // Each square costs its geometry, the entry that finds it again and
    // its place in the mesh.
    let each = ONE_REPEAT
        + slot::<(PrimitiveKey, Result<Arc<CustomGeometry>, String>)>()
        + size_of::<AssetPrimitive>();
    let fit = floor / each;
    assert_eq!(fit, 255, "unshared.gltf is made for the floor");
    assert_eq!(asset.meshes[0].primitives.len(), fit, "as many as fit");
    assert!(held(&asset) <= floor, "{} > {floor}", held(&asset));
    assert_eq!(
        asset.warnings,
        [format!(
            "mesh 0 primitive 255, and 44 more parts after it, are left out: the file would \
             grow past its budget of {floor} bytes (16 times its own size, and never under 64 MiB)"
        )]
    );
}

#[test]
fn nodes_that_weigh_a_mesh_alike_share_its_morphed_mesh() {
    // morph.gltf's square, under 300 more nodes that all weigh its target
    // 0.25 instead of the mesh's 0.5.
    let asset = edited("morph.gltf", |j| {
        let nodes = vec![r#"{"mesh": 0, "weights": [0.25]}"#; 300].join(",");
        j["nodes"] = json(&format!(r#"[{{"mesh": 0, "children": [{}]}}, {nodes}]"#, {
            (1..=300)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        }));
    });
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    assert_eq!(
        asset.meshes.len(),
        2,
        "the file's mesh and one weighed 0.25"
    );
    assert!(asset.nodes[1..].iter().all(|n| n.mesh == Some(1)));
}

#[test]
fn nodes_that_weigh_a_mesh_each_their_own_way_are_held_to_the_budget() {
    // shared.gltf's one primitive, given a morph target, under 300 nodes
    // that each weigh it differently: each is a geometry of its own.
    let asset = edited("shared.gltf", |j| {
        j["meshes"][0]["primitives"] = json(
            r#"[{"attributes": {"POSITION": 0}, "indices": 1, "material": 0,
                 "targets": [{"POSITION": 0}]}]"#,
        );
        let nodes: Vec<String> = (1..=300)
            .map(|i| format!(r#"{{"mesh": 0, "weights": [{}]}}"#, f64::from(i) / 1000.0))
            .collect();
        j["nodes"] = json(&format!("[{}]", nodes.join(",")));
        j["scenes"][0]["nodes"] = json(&format!(
            "[{}]",
            (0..300)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ));
    });
    let floor = crate::budget::FLOOR;
    assert!(held(&asset) <= floor, "{} > {floor}", held(&asset));
    let drawn = asset
        .meshes
        .iter()
        .filter(|m| !m.primitives.is_empty())
        .count();
    assert!(drawn > 200 && drawn < 300, "{drawn} meshes drawn");
    assert_eq!(asset.warnings.len(), 1, "{:?}", asset.warnings);
    assert!(asset.warnings[0].contains("budget"), "{:?}", asset.warnings);
}

// shared.gltf with 1100 skins over 1023 matrices each, all read from
// repeated.bin's index bytes: 65472 bytes a skin, past the floor were each
// read on its own. `distinct` gives every skin an accessor of its own.
fn skinned(distinct: bool) -> Asset {
    edited("shared.gltf", |j| {
        let accessors = j["accessors"].as_array_mut().unwrap();
        let first = accessors.len();
        for _ in 0..if distinct { 1100 } else { 1 } {
            accessors.push(json(
                r#"{"bufferView": 1, "componentType": 5126, "count": 1023, "type": "MAT4"}"#,
            ));
        }
        let skins: Vec<String> = (0..1100)
            .map(|i| {
                let a = if distinct { first + i } else { first };
                format!(r#"{{"joints": [0], "inverseBindMatrices": {a}}}"#)
            })
            .collect();
        j["skins"] = json(&format!("[{}]", skins.join(",")));
    })
}

#[test]
fn skins_that_name_one_accessor_share_its_matrices() {
    let asset = skinned(false);
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let first = &asset.skins[0].inverse_bind;
    assert_eq!(first.len(), 1023);
    assert!(
        asset
            .skins
            .iter()
            .all(|s| Arc::ptr_eq(&s.inverse_bind, first)),
        "read once and shared"
    );
}

#[test]
fn skins_that_name_accessors_of_their_own_are_held_to_the_budget() {
    let asset = skinned(true);
    let matrices: usize = asset
        .skins
        .iter()
        .map(|s| s.inverse_bind.len() * size_of::<Mat4>())
        .sum();
    let floor = crate::budget::FLOOR;
    assert!(held(&asset) + matrices <= floor, "{matrices} > {floor}");
    assert!(asset.skins[0].inverse_bind.len() == 1023);
    assert!(asset.skins[1099].inverse_bind.is_empty());
    assert_eq!(asset.warnings.len(), 1, "{:?}", asset.warnings);
    assert!(
        asset.warnings[0].starts_with("skin ") && asset.warnings[0].contains("budget"),
        "{:?}",
        asset.warnings
    );
}

#[test]
fn targets_weighed_zero_leave_a_primitive_s_geometry_shared() {
    // shared.gltf's square in two meshes: one with two targets both
    // weighed zero, one without targets. Neither moves, so both are one
    // geometry.
    let asset = edited("shared.gltf", |j| {
        j["meshes"] = json(
            r#"[{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1, "material": 0,
                                 "targets": [{"POSITION": 0}, {"POSITION": 0}]}],
                 "weights": [0.0, 0.0]},
                {"primitives": [{"attributes": {"POSITION": 0}, "indices": 1, "material": 0}]}]"#,
        );
        j["nodes"] = json(r#"[{"mesh": 0}, {"mesh": 1}]"#);
        j["scenes"][0]["nodes"] = json("[0, 1]");
    });
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    assert!(Arc::ptr_eq(
        &asset.meshes[0].primitives[0].geometry,
        &asset.meshes[1].primitives[0].geometry
    ));
    assert_eq!(held(&asset), ONE_REPEAT);
}

#[test]
fn primitives_that_cannot_be_drawn_cost_the_budget_nothing() {
    // unshared.gltf with its first 256 primitives, their geometry alone
    // enough to fill the floor, made points: the 44 squares after them
    // still load.
    let asset = edited("unshared.gltf", |j| {
        for p in &mut j["meshes"][0]["primitives"].as_array_mut().unwrap()[..256] {
            p["mode"] = json("0");
        }
    });
    assert_eq!(asset.meshes[0].primitives.len(), 44);
    assert!(
        !asset.warnings.iter().any(|w| w.contains("budget")),
        "{:?}",
        asset.warnings
    );
    // One warning a primitive, held to the cap and the rest counted.
    assert_eq!(
        asset.warnings.len(),
        MAX_WARNINGS + 1,
        "{:?}",
        asset.warnings
    );
    assert_eq!(
        asset.warnings[0],
        "mesh 0 primitive 0 is left out: Points are not drawn"
    );
    assert_eq!(
        asset.warnings[MAX_WARNINGS],
        format!("{} more warnings are not told", 256 - MAX_WARNINGS)
    );
}

#[test]
fn a_primitive_s_key_is_counted_with_its_geometry() {
    // One vertex with 500 targets, under 3000 nodes that each weigh them
    // their own way. Each geometry is a few kilobytes, all of them well
    // under the floor; what finds each again, its 500 targets, is several
    // times that, and is held to the budget with it.
    const TARGETS: usize = 500;
    const NODES: usize = 3000;
    let asset = edited("shared.gltf", |j| {
        j["accessors"].as_array_mut().unwrap().push(json(
            r#"{"bufferView": 0, "componentType": 5126, "count": 1, "type": "VEC3",
                "min": [-50, -50, 0], "max": [-50, -50, 0]}"#,
        ));
        let targets = vec![r#"{"POSITION": 2}"#; TARGETS].join(",");
        j["meshes"][0]["primitives"] = json(&format!(
            r#"[{{"attributes": {{"POSITION": 2}}, "material": 0, "targets": [{targets}]}}]"#
        ));
        let ones = vec!["1"; TARGETS - 1].join(",");
        let nodes: Vec<String> = (2..NODES + 2)
            .map(|i| format!(r#"{{"mesh": 0, "weights": [{i},{ones}]}}"#))
            .collect();
        j["nodes"] = json(&format!("[{}]", nodes.join(",")));
        j["scenes"][0]["nodes"] = json(&format!(
            "[{}]",
            (0..NODES)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ));
    });
    let drawn = asset.meshes[1..]
        .iter()
        .filter(|m| !m.primitives.is_empty())
        .count();
    let keys = drawn * TARGETS * size_of::<TargetKey>();
    let floor = crate::budget::FLOOR;
    assert!(
        keys <= floor,
        "{drawn} keys hold {keys} bytes, past {floor}"
    );
    assert!(drawn > NODES / 3 && drawn < NODES, "{drawn} meshes drawn");
    assert_eq!(asset.warnings.len(), 1, "{:?}", asset.warnings);
    assert!(asset.warnings[0].contains("budget"), "{:?}", asset.warnings);
}

#[test]
fn the_models_a_skin_bends_share_its_matrices_however_often_it_is_placed() {
    // skin.gltf's strip as three primitives, placed twice.
    let asset = edited("skin.gltf", |j| {
        let p = j["meshes"][0]["primitives"][0].clone();
        j["meshes"][0]["primitives"] = ::gltf::json::Value::Array(vec![p; 3]);
    });
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let mut scene = Scene::new();
    let mut models = Vec::new();
    for _ in 0..2 {
        let loader = scene.add(None, Node::new(NodeKind::Group));
        models.extend(asset.add_to(&mut scene, loader).models);
    }
    assert_eq!(models.len(), 6);
    for (_, model) in models {
        let skin = scene.node(model).unwrap().skin.as_ref().unwrap();
        assert!(Arc::ptr_eq(
            &skin.inverse_bind,
            &asset.skins[0].inverse_bind
        ));
    }
}

// The base colour picture of each of the file's twenty materials (the
// asset's last is the one a primitive with none takes).
fn pictures(asset: &Asset) -> Vec<Option<Arc<TextureImage>>> {
    asset.materials[..20]
        .iter()
        .map(|m| m.textures.base_color.as_ref().map(|t| t.image.clone()))
        .collect()
}

#[test]
fn images_that_name_one_view_are_decoded_once() {
    let asset = load("one-picture.gltf");
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let pictures = pictures(&asset);
    let first = pictures[0].as_ref().unwrap();
    assert_eq!((first.width, first.height), (2048, 2048));
    assert_eq!(&first.rgba[..4], &[128, 128, 128, 255]);
    assert!(
        pictures
            .iter()
            .all(|p| p.as_ref().is_some_and(|p| Arc::ptr_eq(p, first))),
        "decoded once and shared"
    );
}

#[test]
fn images_that_name_one_file_are_fetched_and_decoded_once() {
    let mut doc: ::gltf::json::Value =
        ::gltf::json::deserialize::from_slice(&model("one-picture.gltf")).unwrap();
    doc["images"] = ::gltf::json::Value::Array(vec![json(r#"{"uri": "quadrants.png"}"#); 20]);
    // A second texture in the first material, over another of those images.
    doc["materials"][0]["emissiveTexture"] = json(r#"{"index": 1}"#);
    let bytes = ::gltf::json::serialize::to_vec(&doc).unwrap();
    let mut fetched = Vec::new();
    let asset = parse(&bytes)
        .unwrap()
        .build(&mut |uri| {
            fetched.push(uri.to_owned());
            beside(uri)
        })
        .unwrap();
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    assert_eq!(fetched, ["picture.bin", "quadrants.png"]);
    let pictures = pictures(&asset);
    let first = pictures[0].as_ref().unwrap();
    assert!(
        pictures
            .iter()
            .all(|p| p.as_ref().is_some_and(|p| Arc::ptr_eq(p, first))),
        "decoded once and shared"
    );
    let emissive = &asset.materials[0].textures.emissive.as_ref().unwrap().image;
    assert!(
        Arc::ptr_eq(emissive, first),
        "a second texture shares it too"
    );
}

#[test]
fn images_that_hold_the_same_data_uri_are_one_picture() {
    // one-picture.gltf's twenty images, each holding quadrants.png in a
    // data URI of its own: twenty copies of the same bytes.
    let uri = format!(
        "data:image/png;base64,{}",
        to_base64(&model("quadrants.png"))
    );
    let asset = edited("one-picture.gltf", |j| {
        j["images"] = ::gltf::json::Value::Array(vec![json(&format!(r#"{{"uri": "{uri}"}}"#)); 20]);
    });
    assert!(asset.warnings.is_empty(), "{:?}", asset.warnings);
    let pictures = pictures(&asset);
    let first = pictures[0].as_ref().unwrap();
    assert_eq!((first.width, first.height), (8, 8));
    assert!(
        pictures
            .iter()
            .all(|p| p.as_ref().is_some_and(|p| Arc::ptr_eq(p, first))),
        "decoded once and shared"
    );
}

fn to_base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(ABC[(n >> (18 - 6 * i)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

#[test]
fn pictures_that_would_decode_past_their_budget_are_left_out_and_said_once() {
    // Twenty views over one 2048 by 2048 PNG, each a byte longer than the
    // last: 16 MiB apiece once decoded, so 16 fit the floor.
    let asset = load("many-pictures.gltf");
    let pictures = pictures(&asset);
    assert!(pictures[..16].iter().all(Option::is_some));
    assert!(pictures[16..].iter().all(Option::is_none));
    assert!(!Arc::ptr_eq(
        pictures[0].as_ref().unwrap(),
        pictures[1].as_ref().unwrap()
    ));
    let floor = crate::budget::PIXEL_FLOOR;
    assert_eq!(
        asset.warnings,
        [format!(
            "image 16, and 3 more parts after it, are left out: its pictures would decode past \
             their budget of {floor} bytes (256 times the file's size, and never under 256 MiB)"
        )]
    );
}

#[test]
fn a_mesh_placed_by_many_nodes_is_held_to_the_budget() {
    // 1000 nodes in a chain, each placing a mesh of 300 primitives over the
    // same accessors: one geometry, three hundred thousand models.
    let asset = load("placed.gltf");
    let mut scene = Scene::new();
    let loader = scene.add(None, Node::new(NodeKind::Group));
    let placed = asset.add_to(&mut scene, loader);
    let floor = crate::budget::FLOOR;
    let models = placed.models.len();
    assert!(models * PLACED_MODEL <= floor, "{models} models");
    assert!(models >= 300, "the first node's models are placed");
    assert!(models < 300 * 1000);
    assert_eq!(asset.warnings.len(), 1, "{:?}", asset.warnings);
    let w = &asset.warnings[0];
    assert!(
        w.starts_with("node ") && w.contains("'s 300 models, and ") && w.contains("budget"),
        "{w}"
    );
}

// Empty nodes, each with the children given, held to a placing budget of
// `fits` nodes as `build` holds a file's, with what it left out.
fn held_to_placing(children: &[&[usize]], roots: &[usize], fits: usize) -> (Asset, String) {
    let mut asset = Asset {
        nodes: children
            .iter()
            .map(|c| AssetNode {
                name: None,
                transform: Transform::default(),
                mesh: None,
                skin: None,
                children: c.to_vec(),
            })
            .collect(),
        roots: roots.to_vec(),
        ..Asset::default()
    };
    let doc = parse(br#"{"asset":{"version":"2.0"}}"#).unwrap();
    let mut fetch = |_: &str| -> Result<Vec<u8>, String> { panic!("nothing to fetch") };
    let mut builder = Builder {
        doc: &doc.document,
        buffers: &[],
        fetch: &mut fetch,
        images: HashMap::new(),
        geometries: HashMap::new(),
        morphed: HashMap::new(),
        inverse_binds: HashMap::new(),
        budget: Budget::of(usize::MAX),
        placing: Budget::of(fits * PLACED_NODE),
        over: LeftOut::default(),
        pixels: Budget::of(usize::MAX),
        pixels_over: LeftOut::default(),
        warnings: Vec::new(),
        untold: 0,
    };
    builder.hold_placing(&mut asset);
    let over = builder.over.warning("past it").unwrap_or_default();
    (asset, over)
}

#[test]
fn nodes_past_the_placing_budget_are_cut_from_the_tree_with_all_they_hold() {
    // Roots 0 and 3; 0 holds 1 and 2, 1 holds 4, 3 holds 5. Placed depth
    // first that is 0, 1, 4, 2, 3, 5, and three fit: 2 (a child) and 3 (a
    // root) are past the budget, and 5 goes with 3.
    let (asset, over) = held_to_placing(&[&[1, 2], &[4], &[], &[5], &[], &[]], &[0, 3], 3);
    assert_eq!(
        over,
        "node 2, and 1 more part after it, are left out: past it"
    );
    assert_eq!(asset.roots, [0], "the root past the budget is cut");
    assert_eq!(asset.nodes[0].children, [1], "the child past it is cut");
    assert_eq!(asset.nodes[1].children, [4], "a kept node keeps its own");
    let mut scene = Scene::new();
    let loader = scene.add(None, Node::new(NodeKind::Group));
    let placed = asset.add_to(&mut scene, loader);
    let kept: Vec<usize> = (0..placed.nodes.len())
        .filter(|&i| placed.nodes[i].is_some())
        .collect();
    assert_eq!(kept, [0, 1, 4], "exactly what fit is placed");
    assert_eq!(
        scene.added().count(),
        1 + 3,
        "the loader's node and the kept"
    );
}

#[test]
fn the_repository_s_models_stay_inside_their_budget() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut read = 0;
    let mut missing = Vec::new();
    for dir in [
        "features/quick3d/models",
        "bench/quick3d",
        "examples/car-cockpit/assets/car",
        "examples/smartwatch/assets/watch",
    ] {
        let dir = root.join(dir);
        // A sparse or renamed checkout may lack one of these; the floor
        // below still fails when too few models are left to guard.
        let Ok(entries) = std::fs::read_dir(&dir) else {
            missing.push(dir);
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let model = name.ends_with(".glb") || name.ends_with(".gltf");
            // Made to pass it.
            let past = ["unshared.gltf", "many-pictures.gltf", "placed.gltf"];
            if !model || past.contains(&name.as_str()) {
                continue;
            }
            let asset = parse(&std::fs::read(&path).unwrap())
                .unwrap()
                .build(&mut |uri| std::fs::read(dir.join(uri)).map_err(|e| e.to_string()))
                .unwrap();
            assert!(
                !asset.warnings.iter().any(|w| w.contains("budget")),
                "{name}: {:?}",
                asset.warnings
            );
            read += 1;
        }
    }
    assert!(read >= 20, "{read} models read; missing: {missing:?}");
}

mod fetched {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::fetch::InMemory;

    fn loaded(fetch: &InMemory, url: &str) -> Result<Asset, LoadError> {
        let got = Rc::new(RefCell::new(None));
        let g = got.clone();
        crate::gltf::load(fetch, &(), url, move |_, asset| {
            *g.borrow_mut() = Some(asset)
        });
        got.borrow_mut()
            .take()
            .expect("an in-memory fetch answers at once")
    }

    #[test]
    fn a_gltf_with_its_buffer_beside_it_loads_through_the_hosts_fetch() {
        let fetch = InMemory::default()
            .with("https://h/m/pair.gltf", model("pair.gltf"))
            .with("https://h/m/pair.bin", model("pair.bin"));
        let fetched = loaded(&fetch, "https://h/m/pair.gltf").unwrap();
        assert_eq!(
            fetch.asked(),
            ["https://h/m/pair.gltf", "https://h/m/pair.bin"]
        );
        let read = super::load("pair.gltf");
        assert_eq!(fetched.nodes.len(), read.nodes.len());
        assert_eq!(fetched.bounds, read.bounds);
    }

    #[test]
    fn a_file_or_buffer_the_host_cannot_fetch_is_the_loads_error() {
        let none = InMemory::default();
        assert_eq!(
            loaded(&none, "https://h/m/pair.gltf").unwrap_err(),
            LoadError::File("no such file".to_owned())
        );
        let no_bin = InMemory::default().with("https://h/m/pair.gltf", model("pair.gltf"));
        let err = loaded(&no_bin, "https://h/m/pair.gltf").unwrap_err();
        assert!(
            matches!(&err, LoadError::Buffer { uri, reason, .. } if uri == "pair.bin" && reason == "no such file"),
            "{err}"
        );
    }
}
