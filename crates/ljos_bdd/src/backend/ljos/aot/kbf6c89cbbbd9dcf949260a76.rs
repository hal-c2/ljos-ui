use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Combo",
    content: [
        191, 108, 137, 203, 187, 217, 220, 249, 73, 38, 10, 118, 208, 45, 160, 158, 178, 160, 202,
        207, 138, 3, 28, 243, 102, 52, 160, 45, 230, 60, 251, 40,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "width",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Combo:6:54
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(rt::js::max(f.num(o0, p0)?, 160.0_f64)));
}
