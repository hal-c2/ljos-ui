use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Derived",
    content: [
        188, 3, 249, 223, 120, 114, 7, 194, 0, 136, 28, 82, 32, 174, 64, 171, 145, 252, 178, 212,
        71, 180, 42, 142, 13, 89, 196, 108, 33, 1, 21, 234,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "p",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Derived:5:30
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 3.0_f64)));
}
