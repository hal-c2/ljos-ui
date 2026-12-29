use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Assigned",
    content: [
        109, 47, 131, 80, 198, 53, 219, 243, 246, 102, 251, 59, 28, 228, 241, 16, 181, 249, 192,
        30, 9, 132, 75, 211, 157, 1, 134, 218, 220, 252, 128, 78,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3), Some(e4), Some(e5)],
    scripts: &[],
};

// Assigned:7:9
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.call(&l2, "ping", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Assigned:8:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "rows")?
    });
    Ok(rt::Value::Undefined)
}

// Assigned:9:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "assigned", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

// Assigned:10:9
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    return Ok(l1.clone());
    Ok(rt::Value::Undefined)
}

// Assigned:11:17
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "assigned", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

// Assigned:12:17
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    if rt::make::truthy(&{
        let l2 = l1.clone();
        let l3 = rt::make::text("list");
        f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
    }) {
        let _ = {
            let l5 = p0.clone();
            let l6 = {
                let l4 = p0.clone();
                f.get(&l4, "rows")?
            };
            f.put(&l5, "assigned", l6.clone())?;
            l6
        };
    } else {
        if rt::make::truthy(&{
            let l8 = l1.clone();
            let l9 = rt::make::text("returned");
            f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
        }) {
            let _ = {
                let l11 = p0.clone();
                let l12 = {
                    let l10 = p0.clone();
                    f.call(&l10, "give", &[], true)?
                };
                f.put(&l11, "assigned", l12.clone())?;
                l12
            };
        } else {
            if rt::make::truthy(&{
                let l14 = l1.clone();
                let l15 = rt::make::text("argument");
                f.bin(rt::BinaryOp::StrictEq, &l14, &l15)?
            }) {
                let _ = {
                    let l16 = p0.clone();
                    let l18 = {
                        let l17 = p0.clone();
                        f.get(&l17, "rows")?
                    };
                    f.call(&l16, "keep", &[l18], false)?
                };
            } else {
                if rt::make::truthy(&{
                    let l19 = l1.clone();
                    let l20 = rt::make::text("argument returned");
                    f.bin(rt::BinaryOp::StrictEq, &l19, &l20)?
                }) {
                    let _ = {
                        let l24 = p0.clone();
                        let l25 = {
                            let l21 = p0.clone();
                            let l23 = {
                                let l22 = p0.clone();
                                f.get(&l22, "rows")?
                            };
                            f.call(&l21, "same", &[l23], true)?
                        };
                        f.put(&l24, "assigned", l25.clone())?;
                        l25
                    };
                } else {
                    if rt::make::truthy(&{
                        let l27 = l1.clone();
                        let l28 = rt::make::text("signal");
                        f.bin(rt::BinaryOp::StrictEq, &l27, &l28)?
                    }) {
                        let _ = {
                            let l29 = p0.clone();
                            let l31 = {
                                let l30 = p0.clone();
                                f.get(&l30, "rows")?
                            };
                            f.call(&l29, "sent", &[l31], false)?
                        };
                    } else {
                        if rt::make::truthy(&{
                            let l32 = l1.clone();
                            let l33 = rt::make::text("var");
                            f.bin(rt::BinaryOp::StrictEq, &l32, &l33)?
                        }) {
                            let _ = {
                                let l35 = p0.clone();
                                let l36 = {
                                    let l34 = p0.clone();
                                    f.get(&l34, "bound")?
                                };
                                f.put(&l35, "assigned", l36.clone())?;
                                l36
                            };
                        } else {
                            if rt::make::truthy(&{
                                let l38 = l1.clone();
                                let l39 = rt::make::text("fill");
                                f.bin(rt::BinaryOp::StrictEq, &l38, &l39)?
                            }) {
                                let _ = {
                                    let l40 = p0.clone();
                                    let l41 = rt::make::list([
                                        rt::make::record([("n", rt::Value::Real(1.0_f64))]),
                                        rt::make::list([
                                            rt::Value::Real(1.0_f64),
                                            rt::Value::Real(2.0_f64),
                                        ]),
                                    ]);
                                    f.put(&l40, "rows", l41.clone())?;
                                    l41
                                };
                            } else {
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(rt::Value::Undefined)
}
