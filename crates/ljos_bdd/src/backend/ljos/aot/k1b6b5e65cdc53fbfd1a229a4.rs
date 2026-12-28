use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        27, 107, 94, 101, 205, 197, 63, 191, 209, 162, 41, 164, 227, 246, 26, 197, 18, 99, 121,
        255, 195, 200, 197, 61, 117, 255, 161, 161, 145, 172, 56, 102,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:5:42
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l6 = rt::make::text("took ");
        let l7 = {
            let l5 = rt::make::list([{
                let l3 = {
                    let l1 = p0.clone();
                    let l2 = rt::Value::Real(0.0_f64);
                    f.call(&l1, "takeItem", &[l2], true)?
                };
                let l4 = rt::Value::Null;
                f.bin(rt::BinaryOp::StrictNe, &l3, &l4)?
            }]);
            f.builtin(rt::Builtin::String, &[l5])?
        };
        f.bin(rt::BinaryOp::Add, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}
