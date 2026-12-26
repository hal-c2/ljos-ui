use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        174, 243, 207, 108, 154, 133, 13, 64, 96, 226, 125, 64, 146, 114, 237, 93, 3, 212, 239,
        230, 145, 218, 178, 149, 18, 238, 129, 6, 201, 47, 146, 115,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:14:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(0.0_f64);
        f.call(&l1, "takeItem", &[l2], false)?
    };
    let _ = {
        let l11 = p1.clone();
        let l12 = {
            let l9 = {
                let l6 = {
                    let l4 = rt::make::text("left ");
                    let l5 = {
                        let l3 = p0.clone();
                        f.get(&l3, "count")?
                    };
                    f.bin(rt::BinaryOp::Add, &l4, &l5)?
                };
                let l7 = rt::make::text(" ");
                f.bin(rt::BinaryOp::Add, &l6, &l7)?
            };
            let l10 = {
                let l8 = p1.clone();
                f.get(&l8, "ink")?
            };
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        f.put(&l11, "text", l12.clone())?;
        l12
    };
    Ok(rt::Value::Undefined)
}
