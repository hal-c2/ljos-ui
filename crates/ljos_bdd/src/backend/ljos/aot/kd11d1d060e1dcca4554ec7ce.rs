use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        209, 29, 29, 6, 14, 29, 204, 164, 85, 78, 199, 206, 7, 21, 154, 186, 220, 156, 25, 112, 36,
        187, 135, 180, 215, 19, 21, 87, 166, 199, 129, 142,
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
