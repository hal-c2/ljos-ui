use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        166, 84, 219, 82, 53, 1, 28, 103, 233, 214, 50, 182, 169, 100, 5, 66, 123, 63, 97, 173,
        173, 175, 159, 238, 211, 33, 213, 238, 73, 250, 108, 92,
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
