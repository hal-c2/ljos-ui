use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        186, 190, 78, 27, 237, 236, 206, 90, 209, 189, 3, 43, 165, 55, 217, 84, 46, 104, 183, 119,
        92, 125, 35, 37, 200, 193, 90, 105, 120, 32, 169, 114,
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
