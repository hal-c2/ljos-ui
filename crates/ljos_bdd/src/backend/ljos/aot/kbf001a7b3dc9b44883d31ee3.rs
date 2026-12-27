use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Derived",
    content: [
        191, 0, 26, 123, 61, 201, 180, 72, 131, 211, 30, 227, 4, 55, 33, 218, 127, 183, 11, 51,
        193, 220, 173, 134, 253, 80, 17, 182, 45, 150, 197, 81,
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
