use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        154, 31, 0, 173, 143, 162, 142, 1, 193, 80, 103, 118, 239, 234, 132, 153, 108, 116, 158,
        39, 59, 255, 17, 24, 175, 173, 55, 187, 119, 12, 177, 246,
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
