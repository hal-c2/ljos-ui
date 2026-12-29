use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        170, 103, 177, 146, 25, 49, 125, 153, 70, 67, 65, 27, 3, 7, 77, 203, 147, 231, 76, 79, 215,
        248, 100, 180, 203, 145, 79, 189, 183, 206, 113, 73,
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
