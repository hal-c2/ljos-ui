use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        66, 170, 44, 71, 138, 104, 130, 162, 127, 62, 239, 30, 226, 233, 120, 148, 27, 211, 142,
        98, 34, 127, 215, 37, 81, 10, 54, 177, 142, 217, 235, 230,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "count",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Scenario:5:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let () = ();
    return Ok(rt::Value::Real((f.num(o0, p0)? / 2.0_f64)));
}
