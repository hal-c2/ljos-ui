use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        158, 106, 174, 211, 218, 57, 210, 59, 219, 48, 151, 119, 187, 47, 59, 224, 223, 137, 156,
        231, 180, 136, 10, 49, 154, 132, 216, 252, 57, 235, 61, 240,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:17:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = f.get(&l1, "count")?;
        let l2 = rt::Value::Real(1.0_f64);
        let l2 = f.bin(rt::BinaryOp::Add, &l3, &l2)?;
        f.put(&l1, "count", l2.clone())?;
        l2
    };
    let _ = {
        let l12 = p0.clone();
        let l13 = {
            let l10 = rt::make::text("took ");
            let l11 = {
                let l9 = rt::make::list([
                    {
                        let l6 = {
                            let l4 = p1.clone();
                            let l5 = rt::Value::Real(0.0_f64);
                            f.call(&l4, "takeItem", &[l5], true)?
                        };
                        let l7 = rt::Value::Null;
                        f.bin(rt::BinaryOp::StrictNe, &l6, &l7)?
                    },
                    {
                        let l8 = p1.clone();
                        f.get(&l8, "count")?
                    },
                ]);
                f.builtin(rt::Builtin::String, &[l9])?
            };
            f.bin(rt::BinaryOp::Add, &l10, &l11)?
        };
        f.put(&l12, "text", l13.clone())?;
        l13
    };
    Ok(rt::Value::Undefined)
}
