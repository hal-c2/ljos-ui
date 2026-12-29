use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Members",
    content: [
        233, 154, 81, 82, 103, 145, 203, 129, 162, 13, 168, 66, 42, 60, 6, 224, 234, 200, 161, 207,
        251, 36, 152, 118, 168, 141, 186, 35, 43, 23, 182, 214,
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
        None, // object literal: a key written twice
        Some(e4),
        Some(e5),
        Some(e6),
        Some(e7),
        Some(e8),
        Some(e9),
        Some(e10),
        Some(e11),
        Some(e12),
        Some(e13),
    ],
    scripts: &[],
};

// Members:7:30
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("x", rt::make::text("3")),
        ("y", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Gt, &l2, &l3)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:8:30
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("x", rt::Value::Null),
        ("y", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::make::text("px");
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:9:32
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        (
            "x",
            rt::make::list([{
                let l2 = {
                    let l1 = p0.clone();
                    f.get(&l1, "n")?
                };
                let l3 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Add, &l2, &l3)?
            }]),
        ),
        ("y", rt::make::record([])),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:11:35
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([(
        "width",
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Gt, &l2, &l3)?
        }) {
            rt::Value::Null
        } else {
            rt::Value::Real(1.0_f64)
        },
    )]));
    Ok(rt::Value::Undefined)
}

// Members:12:35
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([("other", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Members:13:35
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("scalar", rt::make::text("3")),
        ("w", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:14:29
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("hsvHue", rt::Value::Real(0.5_f64)),
        ("hsvSaturation", rt::Value::Real(1.0_f64)),
        ("hsvValue", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Sub, &l2, &l3)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:15:29
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("hslHue", rt::Value::Real(0.5_f64)),
        ("hslSaturation", rt::Value::Real(1.0_f64)),
        ("hslLightness", {
            let l4 = rt::Value::Real(0.5_f64);
            let l5 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.get(&l1, "n")?
                };
                let l3 = rt::Value::Real(2.0_f64);
                f.bin(rt::BinaryOp::Sub, &l2, &l3)?
            };
            f.bin(rt::BinaryOp::Mul, &l4, &l5)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:16:36
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("hsvHue", rt::Value::Real(0.5_f64)),
        ("hsvSaturation", rt::Value::Real(1.0_f64)),
        ("hsvValue", rt::Value::Real(1.0_f64)),
        ("r", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Sub, &l2, &l3)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:17:34
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([("other", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Members:18:35
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("weight", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        }),
        ("bold", rt::Value::Bool(true)),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:19:34
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("pixelSize", rt::make::text("10")),
        ("pointSize", {
            let l1 = p0.clone();
            f.get(&l1, "n")?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

// Members:20:9
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let mut l4 = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.index(&l2, &l3)?
    };
    let _ = {
        let l12 = p1.clone();
        let l13 = if rt::make::truthy(&{
            let l5 = l1.clone();
            let l6 = rt::make::text("weightWins");
            f.bin(rt::BinaryOp::Eq, &l5, &l6)?
        }) {
            {
                let l7 = l4.clone();
                f.get(&l7, "weight")?
            }
        } else {
            if rt::make::truthy(&{
                let l8 = l1.clone();
                let l9 = rt::make::text("pixelsWin");
                f.bin(rt::BinaryOp::Eq, &l8, &l9)?
            }) {
                {
                    let l10 = l4.clone();
                    f.get(&l10, "pixelSize")?
                }
            } else {
                {
                    let l11 = l4.clone();
                    f.builtin(rt::Builtin::String, &[l11])?
                }
            }
        };
        f.put(&l12, "seen", l13.clone())?;
        l13
    };
    Ok(rt::Value::Undefined)
}
