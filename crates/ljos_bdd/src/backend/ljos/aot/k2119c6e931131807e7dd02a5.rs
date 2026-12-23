use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        33, 25, 198, 233, 49, 19, 24, 7, 231, 221, 2, 165, 71, 139, 139, 152, 35, 182, 152, 96, 12,
        146, 234, 84, 84, 176, 144, 48, 68, 228, 236, 64,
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
