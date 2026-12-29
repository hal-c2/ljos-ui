use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Kept",
    content: [
        166, 15, 177, 101, 61, 183, 176, 170, 14, 206, 237, 217, 147, 65, 254, 252, 226, 129, 171,
        73, 89, 102, 231, 16, 146, 161, 201, 128, 193, 221, 134, 200,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        Some(e1),
        Some(e2),
        Some(e3),
        Some(e4),
        Some(e5),
        Some(e6),
        Some(e7),
    ],
    scripts: &[],
};

// Kept:6:91
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "any")?
    });
    Ok(rt::Value::Undefined)
}

// Kept:9:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.call(&l2, "ping", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Kept:10:17
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.call(&l2, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Kept:11:17
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "held", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p1.clone();
        let l7 = {
            let l6 = p0.clone();
            f.get(&l6, "held")?
        };
        f.call(&l5, "sendMessage", &[l7], false)?
    };
    Ok(rt::Value::Undefined)
}

// Kept:12:17
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = rt::make::list([rt::Value::Real(9.0_f64)]);
        f.put(&l2, "ints", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = l1.clone();
        f.put(&l5, "old", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}

// Kept:13:23
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = {
            let l2 = p1.clone();
            f.get(&l2, "old")?
        };
        f.call(&l1, "sendMessage", &[l3], false)?
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Kept:14:17
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    if rt::make::truthy(&{
        let l2 = l1.clone();
        let l3 = rt::make::text("held");
        f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
    }) {
        let _ = {
            let l5 = p0.clone();
            let l6 = {
                let l4 = p0.clone();
                f.get(&l4, "ints")?
            };
            f.put(&l5, "held", l6.clone())?;
            l6
        };
        let _ = {
            let l8 = p1.clone();
            let l10 = {
                let l9 = p0.clone();
                f.get(&l9, "held")?
            };
            f.call(&l8, "sendMessage", &[l10], false)?
        };
    } else {
        if rt::make::truthy(&{
            let l11 = l1.clone();
            let l12 = rt::make::text("kept");
            f.bin(rt::BinaryOp::StrictEq, &l11, &l12)?
        }) {
            let _ = {
                let l13 = p0.clone();
                let l15 = {
                    let l14 = p0.clone();
                    f.get(&l14, "ints")?
                };
                f.call(&l13, "kept", &[l15], false)?
            };
        } else {
            if rt::make::truthy(&{
                let l16 = l1.clone();
                let l17 = rt::make::text("late");
                f.bin(rt::BinaryOp::StrictEq, &l16, &l17)?
            }) {
                let _ = {
                    let l18 = p0.clone();
                    let l20 = {
                        let l19 = p0.clone();
                        f.get(&l19, "ints")?
                    };
                    f.call(&l18, "late", &[l20], false)?
                };
            } else {
                if rt::make::truthy(&{
                    let l21 = l1.clone();
                    let l22 = rt::make::text("any");
                    f.bin(rt::BinaryOp::StrictEq, &l21, &l22)?
                }) {
                    let _ = {
                        let l23 = p1.clone();
                        let l25 = {
                            let l24 = p0.clone();
                            f.get(&l24, "any")?
                        };
                        f.call(&l23, "sendMessage", &[l25], false)?
                    };
                } else {
                    if rt::make::truthy(&{
                        let l26 = l1.clone();
                        let l27 = rt::make::text("heldAny");
                        f.bin(rt::BinaryOp::StrictEq, &l26, &l27)?
                    }) {
                        let _ = {
                            let l28 = p1.clone();
                            let l30 = {
                                let l29 = p0.clone();
                                f.get(&l29, "heldAny")?
                            };
                            f.call(&l28, "sendMessage", &[l30], false)?
                        };
                    } else {
                        if rt::make::truthy(&{
                            let l31 = l1.clone();
                            let l32 = rt::make::text("toldAny");
                            f.bin(rt::BinaryOp::StrictEq, &l31, &l32)?
                        }) {
                            let _ = {
                                let l33 = p0.clone();
                                let l35 = {
                                    let l34 = p0.clone();
                                    f.get(&l34, "any")?
                                };
                                f.call(&l33, "told", &[l35], false)?
                            };
                        } else {
                        }
                    }
                }
            }
        }
    }
    Ok(rt::Value::Undefined)
}

// Kept:22:70
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
