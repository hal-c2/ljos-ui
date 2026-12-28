use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Derived",
    content: [
        71, 37, 221, 81, 101, 3, 253, 241, 35, 170, 131, 22, 1, 163, 112, 164, 154, 179, 130, 205,
        24, 113, 98, 124, 29, 186, 159, 107, 120, 109, 148, 225,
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
