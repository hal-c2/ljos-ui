use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Handlers",
    content: [
        15, 13, 206, 235, 15, 29, 78, 207, 128, 177, 137, 71, 103, 250, 25, 122, 141, 52, 185, 173,
        137, 63, 156, 157, 173, 52, 0, 80, 64, 104, 235, 177,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3), Some(e4), Some(e5)],
    scripts: &["helpers.mjs"],
};

// Handlers:11:9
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

// Handlers:12:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.call(&l2, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Handlers:13:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    return Ok(l1.clone());
    Ok(rt::Value::Undefined)
}

// Handlers:14:17
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.call(&l2, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Handlers:15:17
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let mut l1 = f.argv(0);
    if rt::make::truthy(&{
        let l2 = l1.clone();
        let l3 = rt::make::text("ints");
        f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
    }) {
        let _ = {
            let l4 = p0.clone();
            let l6 = {
                let l5 = p1.clone();
                f.get(&l5, "ints")?
            };
            f.call(&l4, "sendMessage", &[l6], false)?
        };
    } else {
        if rt::make::truthy(&{
            let l7 = l1.clone();
            let l8 = rt::make::text("reals");
            f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
        }) {
            let _ = {
                let l9 = p0.clone();
                let l11 = {
                    let l10 = p1.clone();
                    f.get(&l10, "reals")?
                };
                f.call(&l9, "sendMessage", &[l11], false)?
            };
        } else {
            if rt::make::truthy(&{
                let l12 = l1.clone();
                let l13 = rt::make::text("passed");
                f.bin(rt::BinaryOp::StrictEq, &l12, &l13)?
            }) {
                let _ = {
                    let l14 = p2.clone();
                    let l16 = {
                        let l15 = p1.clone();
                        f.get(&l15, "ints")?
                    };
                    f.call(&l14, "pass", &[l16], false)?
                };
            } else {
                if rt::make::truthy(&{
                    let l17 = l1.clone();
                    let l18 = rt::make::text("returned");
                    f.bin(rt::BinaryOp::StrictEq, &l17, &l18)?
                }) {
                    let _ = {
                        let l19 = p0.clone();
                        let l23 = {
                            let l20 = p2.clone();
                            let l22 = {
                                let l21 = p1.clone();
                                f.get(&l21, "ints")?
                            };
                            f.call(&l20, "same", &[l22], true)?
                        };
                        f.call(&l19, "sendMessage", &[l23], false)?
                    };
                } else {
                    if rt::make::truthy(&{
                        let l24 = l1.clone();
                        let l25 = rt::make::text("told");
                        f.bin(rt::BinaryOp::StrictEq, &l24, &l25)?
                    }) {
                        let _ = {
                            let l26 = p1.clone();
                            let l28 = {
                                let l27 = p1.clone();
                                f.get(&l27, "ints")?
                            };
                            f.call(&l26, "told", &[l28], false)?
                        };
                    } else {
                        if rt::make::truthy(&{
                            let l29 = l1.clone();
                            let l30 = rt::make::text("helped");
                            f.bin(rt::BinaryOp::StrictEq, &l29, &l30)?
                        }) {
                            let _ = {
                                let l31 = p0.clone();
                                let l36 = {
                                    let l32 = f.mark();
                                    let l34 = {
                                        let l33 = p1.clone();
                                        f.hand(&l33, "ints")?
                                    };
                                    let l35 = s0_f0(f, &[l34])?;
                                    f.handed_back(l32, l35)?
                                };
                                f.call(&l31, "sendMessage", &[l36], false)?
                            };
                        } else {
                            if rt::make::truthy(&{
                                let l37 = l1.clone();
                                let l38 = rt::make::text("made");
                                f.bin(rt::BinaryOp::StrictEq, &l37, &l38)?
                            }) {
                                let _ = {
                                    let l39 = p2.clone();
                                    let l41 = rt::make::list([
                                        {
                                            let l40 = p1.clone();
                                            f.get(&l40, "n")?
                                        },
                                        rt::Value::Real(2.0_f64),
                                    ]);
                                    f.call(&l39, "pass", &[l41], false)?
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

// Handlers:24:70
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "seen", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(l1.clone());
    Ok(rt::Value::Undefined)
}
