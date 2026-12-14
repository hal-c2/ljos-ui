use super::*;

/// The built-in artifacts are what their sources compile to.
/// `LJOS_SHADERS=write` makes them again.
#[test]
fn defaults() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("defaults");
    for (name, stage) in [
        ("default.vert", Stage::Vertex),
        ("default.frag", Stage::Fragment),
    ] {
        let source = std::fs::read_to_string(dir.join(name)).unwrap();
        let made = compile(&source, stage).unwrap().to_artifact();
        let path = dir.join(format!("{name}.ljsh"));
        if std::env::var("LJOS_SHADERS").as_deref() == Ok("write") {
            std::fs::write(&path, &made).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            made,
            "{name}.ljsh is stale: run LJOS_SHADERS=write cargo test -p ljos_shader"
        );
    }
    let program = Program::new(default_vertex(), default_fragment()).unwrap();
    assert_eq!(program.member("qt_Matrix").map(|m| m.offset), Some(0));
    assert_eq!(program.member("qt_Opacity").map(|m| m.offset), Some(64));
    assert_eq!(program.texture_names(), ["source"]);
}

#[test]
fn a_block_is_laid_out_as_std140() {
    let c = compile(
        "#version 440
        layout(location = 0) in vec2 qt_TexCoord0;
        layout(location = 0) out vec4 fragColor;
        layout(std140, binding = 0) uniform buf {
            mat4 qt_Matrix;
            float qt_Opacity;
            vec3 iResolution;
            vec2 rectSize;
            float radius;
            vec4 shadowColor;
            int count;
        };
        layout(binding = 1) uniform sampler2D iSource;
        void main() {
            fragColor = texture(iSource, qt_TexCoord0) * shadowColor * qt_Opacity
                * radius * float(count) + vec4(iResolution, rectSize.x);
        }",
        Stage::Fragment,
    )
    .unwrap();
    let [block] = &c.blocks[..] else {
        panic!("{:?}", c.blocks);
    };
    assert_eq!((block.group, block.offset), (0, 0));
    let at: Vec<(&str, u32, Type)> = block
        .members
        .iter()
        .map(|m| (m.name.as_str(), m.offset, m.ty))
        .collect();
    assert_eq!(
        at,
        [
            (
                "qt_Matrix",
                0,
                Type::Mat {
                    columns: 4,
                    rows: 4
                }
            ),
            ("qt_Opacity", 64, Type::Float),
            ("iResolution", 80, Type::Vec(3)),
            ("rectSize", 96, Type::Vec(2)),
            ("radius", 104, Type::Float),
            ("shadowColor", 112, Type::Vec(4)),
            ("count", 128, Type::Int),
        ]
    );
    assert_eq!(c.samplers.len(), 1);
    assert_eq!(c.samplers[0].name, "iSource");
    assert!(c.es300.starts_with("#version 300 es"));
    assert!(c.es300.contains(&c.samplers[0].gl_name));
    assert!(c.es300.contains(&block.gl_name));
    assert!(c.gl330.starts_with("#version 330"));
    // wgpu's: the sampler bound past the texture, both in group 0.
    assert_eq!(c.samplers[0].texture, (0, 1));
    assert_eq!(c.samplers[0].sampler, (0, 2));
    assert_eq!(c.entry, "main");
    assert!(c.wgsl.contains("@group(0) @binding(2)"), "{}", c.wgsl);
}

const RIPPLE: &str = "struct Params {
    time: f32,
    tintColor: vec4f,
}
@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var source_sampler: sampler;

@fragment fn fragment(@location(0) uv: vec2f) -> @location(0) vec4f {
    let c = textureSample(source, source_sampler, uv);
    return c * params.tintColor * params.time * ljos.opacity + vec4f(ljos.size, 0.0, 0.0);
}
";

#[test]
fn a_wgsl_file_s_blocks_are_the_item_s_and_its_own() {
    let c = compile_wgsl(RIPPLE, Stage::Fragment).unwrap();
    let at: Vec<(u32, &str, u32)> = c
        .blocks
        .iter()
        .flat_map(|b| {
            b.members
                .iter()
                .map(move |m| (b.group, m.name.as_str(), m.offset))
        })
        .collect();
    assert_eq!(
        at,
        [
            (0, MATRIX_MEMBER, 0),
            (0, OPACITY_MEMBER, 64),
            (0, SIZE_MEMBER, 72),
            (1, "time", OWN_BLOCK_OFFSET),
            (1, "tintColor", OWN_BLOCK_OFFSET + 16),
        ]
    );
    assert_eq!(c.samplers.len(), 1);
    assert_eq!(c.samplers[0].name, "source");
    assert_eq!(
        (c.samplers[0].texture, c.samplers[0].sampler),
        ((1, 1), (1, 2))
    );
    assert_eq!(c.entry, "fragment");
    assert!(c.wgsl.starts_with(RIPPLE));
    assert!(c.es300.contains(&c.samplers[0].gl_name));
    // With Qt's default vertex stage: one buffer, by group.
    let p = Program::new(default_vertex(), Arc::new(c)).unwrap();
    assert_eq!(
        p.member("tintColor").map(|m| m.offset),
        Some(OWN_BLOCK_OFFSET + 16)
    );
    let ranges: Vec<(u32, u32)> = p.ranges().iter().map(|r| (r.group, r.offset)).collect();
    assert_eq!(ranges, [(0, 0), (1, OWN_BLOCK_OFFSET)]);
    assert!(p.size >= OWN_BLOCK_OFFSET + 32);
}

/// A Qt vertex stage that moves each corner by a texture.
const HEIGHT_VERTEX: &str = "#version 440
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
};
layout(binding = 1) uniform sampler2D heightMap;
void main() {
    qt_TexCoord0 = qt_MultiTexCoord0;
    float h = textureLod(heightMap, qt_MultiTexCoord0, 0.0).r;
    gl_Position = qt_Matrix * (qt_Vertex + vec4(0.0, h, 0.0, 0.0));
}
";

/// A Qt fragment stage that samples `source`.
const SOURCE_FRAGMENT: &str = "#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
};
layout(binding = 1) uniform sampler2D source;
void main() {
    fragColor = texture(source, qt_TexCoord0) * qt_Opacity;
}
";

/// Qt numbers each stage's textures from the same binding; in WGSL the
/// two stages' different textures are bound apart.
#[test]
fn two_stages_textures_are_bound_apart_in_wgsl() {
    let vertex = compile(HEIGHT_VERTEX, Stage::Vertex).unwrap();
    let fragment = compile(SOURCE_FRAGMENT, Stage::Fragment).unwrap();
    let at = |c: &Compiled| {
        c.samplers
            .iter()
            .map(|s| (s.name.clone(), s.texture, s.sampler))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        at(&vertex),
        [("heightMap".to_owned(), (0, 500), (0, 501))],
        "{}",
        vertex.wgsl
    );
    assert_eq!(at(&fragment), [("source".to_owned(), (0, 1), (0, 2))]);
    assert!(
        vertex.wgsl.contains("@group(0) @binding(500)"),
        "{}",
        vertex.wgsl
    );
    let p = Program::new(Arc::new(vertex), Arc::new(fragment)).unwrap();
    assert_eq!(p.texture_names().len(), 2);
}

#[test]
fn a_wgsl_file_without_a_vertex_stage_says_so() {
    assert_eq!(compile_wgsl(RIPPLE, Stage::Vertex), Err(Error::NoVertex));
    let with = format!(
        "{RIPPLE}
@vertex fn vertex(@location(0) p: vec4f, @location(1) t: vec2f) -> VertexOut {{
    return VertexOut(ljos.matrix * p, t);
}}
struct VertexOut {{
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}}
"
    );
    let v = compile_wgsl(&with, Stage::Vertex).unwrap();
    assert_eq!(v.entry, "vertex");
    assert!(v.gl330.contains("_p2vs_location1"), "{}", v.gl330);
}

/// A WGSL file's `.ljsh` holds its stages; one without a vertex stage
/// gives its item the default one.
#[test]
fn a_wgsl_artifact_holds_its_stages() {
    let fragment = compile_wgsl(RIPPLE, Stage::Fragment).unwrap();
    let text = write_artifact(std::slice::from_ref(&fragment));
    assert_eq!(read_artifact(&text), Ok(vec![fragment.clone()]));
    assert_eq!(
        program(&text, "fx/ripple.wgsl.ljsh", true, Stage::Fragment),
        Ok(fragment)
    );
    assert_eq!(
        program(&text, "fx/ripple.wgsl.ljsh", true, Stage::Vertex),
        Err(Error::NoVertex)
    );
    let old = "{\"format\": 1, \"stage\": \"Fragment\"}";
    assert!(read_artifact(old).unwrap_err().contains("format 1, not 2"));
}

#[test]
fn a_wgsl_mistake_names_its_line() {
    let Err(Error::Compile(log)) = compile_wgsl(
        "\n@fragment fn fragment() -> @location(0) vec4f { return nothing; }\n",
        Stage::Fragment,
    ) else {
        panic!("compiled");
    };
    assert!(log.contains("nothing"), "{log}");
    assert!(log.contains(":2:"), "{log}");
}

#[test]
fn which_files_are_wgsl() {
    assert!(is_wgsl("a/ripple.wgsl"));
    assert!(is_wgsl("a/ripple.wgsl.ljsh"));
    assert!(!is_wgsl("a/tint.frag.ljsh"));
    assert!(!is_wgsl("a/tint.frag.qsb"));
}

#[test]
fn a_mistake_is_a_log_that_names_the_line() {
    let Err(Error::Compile(log)) = compile(
        "#version 440\nlayout(location = 0) out vec4 fragColor;\nvoid main() { fragColor = nothing; }\n",
        Stage::Fragment,
    ) else {
        panic!("compiled");
    };
    assert!(log.contains("nothing"), "{log}");
    assert!(log.contains(":3:"), "{log}");
}

#[test]
fn a_qsb_names_its_source_and_artifact() {
    let dir = std::env::temp_dir().join(format!("ljos_shader_locate_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let qsb = dir.join("x.frag.qsb");
    assert!(matches!(locate(&qsb), Err(Error::Missing(_))));
    std::fs::write(&qsb, "qsb").unwrap();
    assert!(matches!(locate(&qsb), Err(Error::Qsb { .. })));
    std::fs::write(dir.join("x.frag.ljsh"), "{}").unwrap();
    assert_eq!(locate(&qsb), Ok(Located::Artifact(dir.join("x.frag.ljsh"))));
    std::fs::write(dir.join("x.frag"), "void main() {}").unwrap();
    assert_eq!(locate(&qsb), Ok(Located::Source(dir.join("x.frag"))));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn write_member_pads_matrix_columns() {
    let m = Member {
        name: "m".into(),
        offset: 0,
        ty: Type::Mat {
            columns: 2,
            rows: 2,
        },
    };
    let mut buf = [0u8; 32];
    write_member(&mut buf, &m, &[1.0, 2.0, 3.0, 4.0]);
    let f = |i: usize| f32::from_ne_bytes(buf[4 * i..4 * i + 4].try_into().unwrap());
    assert_eq!([f(0), f(1), f(4), f(5)], [1.0, 2.0, 3.0, 4.0]);
}

/// The qtdoc demos' shaders, when the corpus is checked out.
#[test]
fn the_corpus_shaders_compile() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/qtdoc/examples/demos");
    for (file, stage) in [
        (
            "photosurface/resources/shaders/gneiss.frag",
            Stage::Fragment,
        ),
        (
            "toycustomizer/qml/shaders/coloroverlay.frag",
            Stage::Fragment,
        ),
        (
            "toycustomizer/qml/shaders/buttonpressedshadow.vert",
            Stage::Vertex,
        ),
        (
            "toycustomizer/qml/shaders/buttonpressedshadow.frag",
            Stage::Fragment,
        ),
    ] {
        let Ok(source) = std::fs::read_to_string(root.join(file)) else {
            continue;
        };
        let c = compile(&source, stage).unwrap_or_else(|e| panic!("{file}: {e}"));
        let block = &c.blocks[0];
        assert_eq!(block.members[0].name, "qt_Matrix", "{file}");
        assert_eq!(block.members[1].offset, 64, "{file}");
    }
}

/// A carried shader is loaded once per address and stage, until other
/// bytes are registered at that address.
#[test]
fn a_carried_artifact_is_kept_by_its_address_and_bytes() {
    let artifact = include_bytes!("../defaults/default.frag.ljsh").as_slice();
    let url = "qrc:/kept-test/fx.frag.ljsh";
    let found = |bytes: &'static [u8]| {
        Kept::find(url, move |at: &str| (at == url).then_some(bytes))
            .unwrap()
            .unwrap()
    };
    let first = found(artifact);
    assert!(first.cached(Stage::Fragment).is_none());
    let loaded = first.load(Stage::Fragment).unwrap();
    let again = found(artifact);
    assert!(Arc::ptr_eq(
        &again.cached(Stage::Fragment).unwrap(),
        &loaded
    ));
    assert!(Arc::ptr_eq(&again.load(Stage::Fragment).unwrap(), &loaded));
    // Another stage is another program.
    assert!(again.cached(Stage::Vertex).is_none());
    // Other bytes at the same address are not what was kept.
    let vertex = include_bytes!("../defaults/default.vert.ljsh").as_slice();
    assert!(found(vertex).cached(Stage::Fragment).is_none());
}

/// GL binds a block's whole std140 size, a whole number of `vec4`s, so
/// a block of one float still takes 16 bytes of the buffer.
#[test]
fn a_block_takes_whole_vec4s_of_the_buffer() {
    let c = compile_wgsl(
        "struct Params { a: f32 }
@group(1) @binding(0) var<uniform> params: Params;
@fragment fn fragment() -> @location(0) vec4f { return vec4f(params.a, 0.0, 0.0, 1.0); }",
        Stage::Fragment,
    )
    .unwrap();
    let own = c.blocks.iter().find(|b| b.group == 1).unwrap();
    assert_eq!(own.size, 16);
    let p = Program::new(default_vertex(), Arc::new(c)).unwrap();
    let ranges: Vec<(u32, u32, u32)> = p
        .ranges()
        .iter()
        .map(|r| (r.group, r.offset, r.size))
        .collect();
    assert_eq!(ranges, [(0, 0, 80), (1, OWN_BLOCK_OFFSET, 16)]);
    assert!(p.size >= OWN_BLOCK_OFFSET + 16);
}

/// The GL text declares a WGSL block's members plainly, laid out as
/// std140; WGSL padding it cannot keep would have GL read other bytes,
/// so the file is refused, naming the member.
#[test]
fn wgsl_padding_gl_cannot_keep_is_a_mistake() {
    let padded = compile_wgsl(
        "struct Params { @size(16) a: f32, b: f32 }
@group(1) @binding(0) var<uniform> params: Params;
@fragment fn fragment() -> @location(0) vec4f { return vec4f(params.a, params.b, 0.0, 1.0); }",
        Stage::Fragment,
    );
    let Err(Error::Compile(log)) = padded else {
        panic!("{padded:?}");
    };
    assert!(log.contains("`Params.b`"), "{log}");
    let narrow = compile_wgsl(
        "struct Params { m: mat2x2f }
@group(1) @binding(0) var<uniform> params: Params;
@fragment fn fragment() -> @location(0) vec4f { return vec4f(params.m[0], 0.0, 1.0); }",
        Stage::Fragment,
    );
    let Err(Error::Compile(log)) = narrow else {
        panic!("{narrow:?}");
    };
    assert!(log.contains("`Params.m`"), "{log}");
}

/// WGSL has no point size and wgpu draws points one pixel wide, so a
/// vertex stage that sets `gl_PointSize` keeps it in its GL text only.
#[test]
fn a_vertex_stage_that_sets_point_size_compiles() {
    let c = compile(
        "#version 440
        layout(location = 0) in vec4 qt_Vertex;
        layout(std140, binding = 0) uniform buf { mat4 qt_Matrix; float qt_Opacity; };
        void main() {
            gl_PointSize = 2.0;
            gl_Position = qt_Matrix * qt_Vertex;
        }",
        Stage::Vertex,
    )
    .unwrap();
    assert!(c.es300.contains("gl_PointSize"), "{}", c.es300);
    assert!(c.gl330.contains("gl_PointSize"), "{}", c.gl330);
    assert!(c.wgsl.contains("@builtin(position)"), "{}", c.wgsl);
    assert!(!c.wgsl.contains("point_size"), "{}", c.wgsl);
}

/// A WGSL file's own blocks are each a range of the buffer: the second
/// starts after the first's std140 size, at the next multiple of the
/// alignment either API binds a range at, and stays there whichever
/// stage reads it. GL gives each its own binding point.
#[test]
fn two_own_blocks_have_ranges_of_their_own() {
    let source = "struct Wave { speed: f32, tint: vec4f, scale: mat4x4f, more: array<vec4f, 12> }
struct Light { glow: vec4f }
@group(1) @binding(0) var<uniform> wave: Wave;
@group(1) @binding(3) var<uniform> light: Light;
struct VertexOut {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vertex(@location(0) p: vec4f, @location(1) t: vec2f) -> VertexOut {
    return VertexOut(ljos.matrix * light.glow * p, t);
}
@fragment fn fragment(@location(0) uv: vec2f) -> @location(0) vec4f {
    return wave.tint * wave.speed * wave.scale[0] * wave.more[11] + light.glow;
}";
    let v = compile_wgsl(source, Stage::Vertex).unwrap();
    let f = compile_wgsl(source, Stage::Fragment).unwrap();
    let wave = f.blocks.iter().find(|b| b.binding == 0 && b.group == 1);
    // speed, tint at 16, scale at 32, more at 96: 288 bytes.
    assert_eq!(
        wave.map(|b| (b.offset, b.size)),
        Some((OWN_BLOCK_OFFSET, 288))
    );
    let light_at = (OWN_BLOCK_OFFSET + 288).next_multiple_of(BLOCK_ALIGNMENT);
    // The vertex stage reads only `light`, and puts it where the fragment
    // stage does.
    for c in [&v, &f] {
        let light = c.blocks.iter().find(|b| b.binding == 3).unwrap();
        assert_eq!((light.offset, light.size), (light_at, 16), "{:?}", c.stage);
        assert_eq!(light.members[0].offset, light_at);
    }
    let p = Program::new(Arc::new(v), Arc::new(f)).unwrap();
    let ranges: Vec<(u32, u32, u32, u32, u32)> = p
        .ranges()
        .iter()
        .map(|r| (r.group, r.binding, r.point, r.offset, r.size))
        .collect();
    assert_eq!(
        ranges,
        [
            (0, 0, 0, 0, 80),
            (1, 0, 1, OWN_BLOCK_OFFSET, 288),
            (1, 3, 2, light_at, 16),
        ]
    );
    assert_eq!(p.size, light_at + 16);
    for b in p.blocks() {
        let r = p
            .ranges()
            .into_iter()
            .find(|r| r.point == p.point(b))
            .unwrap();
        assert_eq!((r.group, r.binding), (b.group, b.binding));
    }

    // Distinct values stay distinct: each block reads back its own.
    let mut buf = vec![0u8; p.size as usize];
    write_member(&mut buf, p.member("speed").unwrap(), &[2.0]);
    write_member(&mut buf, p.member("tint").unwrap(), &[0.25, 0.5, 0.75, 1.0]);
    write_member(&mut buf, p.member("glow").unwrap(), &[5.0, 6.0, 7.0, 8.0]);
    let floats = |at: u32, n: usize| -> Vec<f32> {
        (0..n)
            .map(|i| {
                let o = at as usize + 4 * i;
                f32::from_ne_bytes(buf[o..o + 4].try_into().unwrap())
            })
            .collect()
    };
    assert_eq!(floats(OWN_BLOCK_OFFSET, 1), [2.0]);
    assert_eq!(floats(OWN_BLOCK_OFFSET + 16, 4), [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(floats(light_at, 4), [5.0, 6.0, 7.0, 8.0]);
}

/// The two stages can come from two files: a block both read is at one
/// place in the program, whatever else each file declares before it.
#[test]
fn stages_from_two_files_share_a_block() {
    let vertex = "struct Big { more: array<vec4f, 18> }
struct Params { tint: vec4f }
@group(1) @binding(0) var<uniform> big: Big;
@group(1) @binding(3) var<uniform> params: Params;
@vertex fn vertex(@location(0) p: vec4f) -> @builtin(position) vec4f {
    return ljos.matrix * p * params.tint;
}
@fragment fn fragment() -> @location(0) vec4f {
    return big.more[17];
}";
    let fragment = "struct Params { tint: vec4f }
@group(1) @binding(3) var<uniform> params: Params;
@vertex fn vertex(@location(0) p: vec4f) -> @builtin(position) vec4f {
    return ljos.matrix * p;
}
@fragment fn fragment() -> @location(0) vec4f {
    return params.tint;
}";
    let v = compile_wgsl(vertex, Stage::Vertex).unwrap();
    let f = compile_wgsl(fragment, Stage::Fragment).unwrap();
    let at = |c: &Compiled| c.blocks.iter().find(|b| b.binding == 3).unwrap().offset;
    // Each file alone puts `params` after what it declares.
    assert_ne!(at(&v), at(&f));
    let p = Program::new(Arc::new(v), Arc::new(f)).unwrap();
    assert_eq!(at(&p.vertex), OWN_BLOCK_OFFSET);
    assert_eq!(at(&p.fragment), OWN_BLOCK_OFFSET);
    let tints: Vec<u32> = p
        .members
        .iter()
        .filter(|m| m.name == "tint")
        .map(|m| m.offset)
        .collect();
    assert_eq!(tints, [OWN_BLOCK_OFFSET]);
    assert_eq!(p.size, OWN_BLOCK_OFFSET + 16);
    let ranges: Vec<(u32, u32, u32)> = p
        .ranges()
        .iter()
        .map(|r| (r.binding, r.offset, r.size))
        .filter(|r| r.0 == 3)
        .collect();
    assert_eq!(ranges, [(3, OWN_BLOCK_OFFSET, 16)]);
}

/// Two blocks of one struct share its members' names, and each keeps its
/// own place: the property writes both.
#[test]
fn two_blocks_of_one_struct_keep_both_members() {
    let source = "struct Params { tint: vec4f }
@group(1) @binding(0) var<uniform> a: Params;
@group(1) @binding(3) var<uniform> b: Params;
@vertex fn vertex(@location(0) p: vec4f) -> @builtin(position) vec4f {
    return ljos.matrix * p;
}
@fragment fn fragment() -> @location(0) vec4f {
    return a.tint + b.tint;
}";
    let v = compile_wgsl(source, Stage::Vertex).unwrap();
    let f = compile_wgsl(source, Stage::Fragment).unwrap();
    let p = Program::new(Arc::new(v), Arc::new(f)).unwrap();
    let tints: Vec<u32> = p
        .members
        .iter()
        .filter(|m| m.name == "tint")
        .map(|m| m.offset)
        .collect();
    let second = (OWN_BLOCK_OFFSET + 16).next_multiple_of(BLOCK_ALIGNMENT);
    assert_eq!(tints, [OWN_BLOCK_OFFSET, second]);
}
