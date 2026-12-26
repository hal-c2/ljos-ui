use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Asks",
    content: [
        12, 106, 161, 88, 236, 150, 164, 69, 22, 133, 128, 225, 14, 167, 212, 199, 248, 13, 3, 110,
        166, 105, 151, 40, 35, 110, 202, 184, 200, 190, 33, 217,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &["names.ts"],
};

// Asks:6:35
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    return Ok({
        let l17 = {
            let l14 = {
                let l12 = {
                    let l8 = {
                        let l6 = {
                            let l2 = {
                                let l1 = p1.clone();
                                s0_f0(f, &[l1])?
                            };
                            let l3 = rt::make::text(" ");
                            f.bin(rt::BinaryOp::Add, &l2, &l3)?
                        };
                        let l7 = {
                            let l4 = p1.clone();
                            let l5 = rt::make::text("p");
                            s0_f1(f, &[l4, l5])?
                        };
                        f.bin(rt::BinaryOp::Add, &l6, &l7)?
                    };
                    let l9 = rt::make::text(" ");
                    f.bin(rt::BinaryOp::Add, &l8, &l9)?
                };
                let l13 = {
                    let l10 = p1.clone();
                    let l11 = rt::make::text("p");
                    f.index(&l10, &l11)?
                };
                f.bin(rt::BinaryOp::Add, &l12, &l13)?
            };
            let l15 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l14, &l15)?
        };
        let l18 = {
            let l16 = p2.clone();
            f.get(&l16, "p")?
        };
        f.bin(rt::BinaryOp::Add, &l17, &l18)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l2 = l1.clone();
        f.script().get(&l2, "p")?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l3 = l1.clone();
        let l4 = l2.clone();
        f.script().index(&l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}
