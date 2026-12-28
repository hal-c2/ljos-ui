use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        79, 103, 67, 91, 179, 204, 206, 90, 66, 19, 170, 237, 45, 233, 251, 94, 245, 122, 227, 183,
        6, 143, 229, 198, 183, 170, 13, 164, 197, 245, 86, 65,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "on",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "on",
            kind: rt::Kind::Bool,
            write: true,
        },
    ],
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
        Some(e8),
        Some(e9),
        Some(e10),
        None, // spread
    ],
    scripts: &[],
};

// Main:7:32
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("family", rt::make::text("x")),
        ("pixelSize", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(4.0_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        }),
        ("bold", rt::Value::Bool(true)),
    ]));
    Ok(rt::Value::Undefined)
}

// Main:12:39
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::list([rt::make::record([
        ("family", rt::make::text("x")),
        ("pixelSize", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(4.0_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        }),
        ("bold", rt::Value::Bool(true)),
    ])]));
    Ok(rt::Value::Undefined)
}

// Main:15:19
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "sent", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

// Main:16:29
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:16:60
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("family", rt::make::text("x")),
        ("pixelSize", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(4.0_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        }),
        ("bold", rt::Value::Bool(true)),
    ]));
    Ok(rt::Value::Undefined)
}

// Main:17:33
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// Main:17:74
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        ("family", rt::make::text("x")),
        ("pixelSize", {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(4.0_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        }),
        ("bold", rt::Value::Bool(true)),
    ]));
    Ok(rt::Value::Undefined)
}

// Main:18:11
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = l1.clone();
                f.get(&l2, "family")?
            };
            let l4 = rt::Value::Undefined;
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l5 = l1.clone();
                f.builtin(rt::Builtin::String, &[l5])?
            }
        } else {
            {
                let l9 = rt::make::list([
                    {
                        let l6 = l1.clone();
                        f.get(&l6, "family")?
                    },
                    {
                        let l7 = l1.clone();
                        f.get(&l7, "pixelSize")?
                    },
                    {
                        let l8 = l1.clone();
                        f.get(&l8, "weight")?
                    },
                ]);
                f.call(&l9, "join", &[], true)?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Main:19:11
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    let _ = {
        let l1 = true;
        f.set(o0, p0, rt::Value::Bool(l1))?;
        l1
    };
    Ok(rt::Value::Undefined)
}

// Main:20:11
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = p0.clone();
        let l5 = rt::make::record([
            ("family", rt::make::text("x")),
            ("pixelSize", {
                let l2 = {
                    let l1 = p0.clone();
                    f.get(&l1, "n")?
                };
                let l3 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Mul, &l2, &l3)?
            }),
            ("bold", rt::Value::Bool(true)),
        ]);
        f.put(&l4, "written", l5.clone())?;
        l5
    };
    Ok(rt::Value::Undefined)
}

// Main:21:11
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l5 = rt::make::record([
            ("family", rt::make::text("x")),
            ("pixelSize", {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "n")?
                };
                let l4 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Mul, &l3, &l4)?
            }),
            ("bold", rt::Value::Bool(true)),
        ]);
        f.call(&l1, "send", &[l5], false)?
    };
    Ok(rt::Value::Undefined)
}
