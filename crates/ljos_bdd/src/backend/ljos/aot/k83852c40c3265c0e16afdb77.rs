use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        131, 133, 44, 64, 195, 38, 92, 14, 22, 175, 219, 119, 97, 12, 243, 218, 208, 118, 5, 38,
        79, 140, 13, 233, 88, 146, 121, 178, 231, 173, 113, 41,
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
