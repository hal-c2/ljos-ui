use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        58, 87, 92, 96, 31, 251, 136, 238, 143, 211, 184, 51, 197, 154, 212, 236, 155, 141, 88, 48,
        250, 170, 228, 106, 117, 211, 90, 56, 91, 91, 36, 164,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:6:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok(rt::Value::Real((4.0_f64 + 2.0_f64)));
}
