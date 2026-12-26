use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Base",
    content: [
        177, 21, 163, 157, 232, 123, 137, 133, 181, 105, 184, 16, 192, 8, 44, 103, 245, 255, 162,
        25, 17, 172, 126, 210, 117, 73, 110, 43, 208, 206, 123, 213,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // new
        Some(e2),
        Some(e3),
    ],
    scripts: &[],
};

// Base:7:34
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l14 = {
            let l11 = {
                let l9 = {
                    let l6 = {
                        let l4 = rt::make::text("is ");
                        let l5 = {
                            let l1 = p0.clone();
                            let l3 = {
                                let l2 = p1.clone();
                                f.get(&l2, "p")?
                            };
                            f.call(&l1, "tint", &[l3], true)?
                        };
                        f.bin(rt::BinaryOp::Add, &l4, &l5)?
                    };
                    let l7 = rt::make::text(" ");
                    f.bin(rt::BinaryOp::Add, &l6, &l7)?
                };
                let l10 = {
                    let l8 = p1.clone();
                    f.get(&l8, "p")?
                };
                f.bin(rt::BinaryOp::Add, &l9, &l10)?
            };
            let l12 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l11, &l12)?
        };
        let l15 = {
            let l13 = p0.clone();
            f.get(&l13, "p")?
        };
        f.bin(rt::BinaryOp::Add, &l14, &l15)?
    });
    Ok(rt::Value::Undefined)
}

// Base:13:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l3 = {
            let l2 = l1.clone();
            f.builtin(rt::Builtin::Number, &[l2])?
        };
        l1 = l3.clone();
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l7 = f.get(&l5, "p")?;
        let l6 = rt::Value::Real(1.0_f64);
        let l6 = f.bin(rt::BinaryOp::Sub, &l7, &l6)?;
        f.put(&l5, "p", l6.clone())?;
        l6
    };
    let _ = {
        let l10 = p1.clone();
        let l8 = f.number(&f.get(&l10, "calls")?)?;
        let l9 = l8 + 1.0;
        f.put(&l10, "calls", rt::Value::Real(l9))?;
        rt::Value::Real(l8)
    };
    return Ok({
        let l11 = p1.clone();
        let l12 = l1.clone();
        f.call(&l11, "tint", &[l12], true)?
    });
    Ok(rt::Value::Undefined)
}

// Base:18:11
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l16 = p0.clone();
        let l17 = {
            let l14 = {
                let l11 = {
                    let l9 = {
                        let l6 = {
                            let l4 = rt::make::text("is ");
                            let l5 = {
                                let l1 = p1.clone();
                                let l3 = {
                                    let l2 = p0.clone();
                                    f.get(&l2, "p")?
                                };
                                f.call(&l1, "counted", &[l3], true)?
                            };
                            f.bin(rt::BinaryOp::Add, &l4, &l5)?
                        };
                        let l7 = rt::make::text(" ");
                        f.bin(rt::BinaryOp::Add, &l6, &l7)?
                    };
                    let l10 = {
                        let l8 = p0.clone();
                        f.get(&l8, "p")?
                    };
                    f.bin(rt::BinaryOp::Add, &l9, &l10)?
                };
                let l12 = rt::make::text(" ");
                f.bin(rt::BinaryOp::Add, &l11, &l12)?
            };
            let l15 = {
                let l13 = p1.clone();
                f.get(&l13, "p")?
            };
            f.bin(rt::BinaryOp::Add, &l14, &l15)?
        };
        f.put(&l16, "said", l17.clone())?;
        l17
    };
    Ok(rt::Value::Undefined)
}
