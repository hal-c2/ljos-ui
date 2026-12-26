use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        14, 132, 51, 54, 241, 235, 195, 100, 107, 64, 228, 86, 201, 13, 194, 214, 200, 213, 26,
        101, 188, 83, 235, 12, 168, 61, 161, 40, 207, 122, 139, 182,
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
