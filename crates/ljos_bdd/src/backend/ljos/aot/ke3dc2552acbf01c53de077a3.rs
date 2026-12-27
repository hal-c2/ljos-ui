use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Showcase",
    content: [
        227, 220, 37, 82, 172, 191, 1, 197, 61, 224, 119, 163, 253, 116, 146, 190, 211, 218, 50,
        243, 155, 226, 181, 226, 190, 180, 173, 230, 135, 10, 190, 43,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "turnSeconds",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "spin",
            kind: rt::Kind::Number,
            write: false,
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
    ],
    scripts: &[],
};

// Showcase:18:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "sunken")?
    });
    Ok(rt::Value::Undefined)
}

// Showcase:26:41
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "reduced")?
        }) {
            rt::Value::Real(120.0_f64)
        } else {
            rt::Value::Real(24.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// Showcase:36:27
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let mut l4 = {
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "spin")?
        };
        let l3 = rt::Value::Real(360.0_f64);
        f.bin(rt::BinaryOp::Rem, &l2, &l3)?
    };
    let _ = {
        let l5 = p1.clone();
        let l6 = l4.clone();
        f.put(&l5, "from", l6.clone())?;
        l6
    };
    let _ = {
        let l10 = p1.clone();
        let l11 = {
            let l8 = l4.clone();
            let l9 = rt::Value::Real(360.0_f64);
            f.bin(rt::BinaryOp::Add, &l8, &l9)?
        };
        f.put(&l10, "to", l11.clone())?;
        l11
    };
    let _ = {
        let l16 = p1.clone();
        let l17 = {
            let l14 = {
                let l13 = p0.clone();
                f.get(&l13, "turnSeconds")?
            };
            let l15 = rt::Value::Real(1000.0_f64);
            f.bin(rt::BinaryOp::Mul, &l14, &l15)?
        };
        f.put(&l16, "duration", l17.clone())?;
        l17
    };
    let _ = {
        let l19 = p1.clone();
        f.call(&l19, "restart", &[], false)?
    };
    if rt::make::truthy(&{
        let l20 = p2.clone();
        f.get(&l20, "dragging")?
    }) {
        let _ = {
            let l21 = p1.clone();
            f.call(&l21, "pause", &[], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Showcase:51:19
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 1000.0_f64)));
}

// Showcase:53:17
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "dragging")?
    });
    Ok(rt::Value::Undefined)
}

// Showcase:58:23
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Showcase:59:14
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(((-24.0_f64) + f.num(o0, p0)?)));
}

// Showcase:61:16
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bloom")?
    });
    Ok(rt::Value::Undefined)
}

// Showcase:62:15
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "dark")?
    });
    Ok(rt::Value::Undefined)
}

// Showcase:63:15
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}
