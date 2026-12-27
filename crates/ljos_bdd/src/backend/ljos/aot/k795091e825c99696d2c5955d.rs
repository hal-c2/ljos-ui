use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        121, 80, 145, 232, 37, 201, 150, 150, 210, 197, 149, 93, 1, 8, 187, 170, 195, 183, 36, 252,
        136, 206, 28, 5, 7, 109, 204, 36, 45, 194, 122, 126,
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
