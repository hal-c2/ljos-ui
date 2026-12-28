use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        229, 62, 220, 176, 38, 104, 164, 7, 120, 31, 102, 38, 18, 57, 93, 183, 51, 255, 129, 169,
        175, 67, 108, 188, 179, 155, 73, 32, 128, 121, 5, 238,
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
