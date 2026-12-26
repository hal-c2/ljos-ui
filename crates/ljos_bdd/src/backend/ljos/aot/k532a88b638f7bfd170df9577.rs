use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        83, 42, 136, 182, 56, 247, 191, 209, 112, 223, 149, 119, 57, 152, 238, 171, 37, 131, 2,
        236, 199, 234, 3, 42, 111, 35, 191, 19, 207, 190, 155, 84,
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
