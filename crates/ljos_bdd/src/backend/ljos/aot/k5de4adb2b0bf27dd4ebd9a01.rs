use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Derived",
    content: [
        93, 228, 173, 178, 176, 191, 39, 221, 78, 189, 154, 1, 131, 99, 54, 61, 232, 115, 216, 187,
        95, 53, 174, 120, 101, 126, 128, 221, 176, 94, 226, 7,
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
