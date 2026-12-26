use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Derived",
    content: [
        47, 177, 50, 169, 117, 19, 216, 224, 114, 84, 77, 223, 71, 56, 66, 199, 177, 11, 23, 21,
        145, 101, 99, 23, 12, 241, 76, 159, 178, 215, 162, 51,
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
