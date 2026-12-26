use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Base",
    content: [
        12, 170, 238, 130, 184, 67, 109, 235, 113, 38, 238, 241, 222, 182, 187, 219, 79, 128, 215,
        61, 73, 33, 186, 79, 38, 147, 87, 28, 222, 53, 129, 141,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "p",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "p",
            kind: rt::Kind::Number,
            write: true,
        },
    ],
    signals: &[],
    methods: &[rt::MethodSite {
        name: "sum",
        expr: 2,
    }],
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

// Base:5:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 2.0_f64)));
}

// Base:6:28
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Base:7:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l5 = {
            let l3 = {
                let l2 = l1.clone();
                f.builtin(rt::Builtin::Number, &[l2])?
            };
            let l4 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::BitOr, &l3, &l4)?
        };
        l1 = l5.clone();
        l5
    };
    return Ok({
        let l11 = {
            let l9 = {
                let l7 = p0.clone();
                f.get(&l7, "p")?
            };
            let l10 = {
                let l8 = p1.clone();
                f.get(&l8, "p")?
            };
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        let l12 = l1.clone();
        f.bin(rt::BinaryOp::Add, &l11, &l12)?
    });
    Ok(rt::Value::Undefined)
}

// Base:8:30
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    f.guard(o0, 0)?;
    return Ok(rt::Value::Real({
        let mut l1 = 100.0_f64;
        'r1: {
            let _ = {
                let l2 = rt::js::bit_or(l1, 0.0_f64);
                l1 = l2;
                l2
            };
            break 'r1 ((f.num(o0, p0)? + f.num(o0, p0)?) + l1);
            unreachable!()
        }
    }));
}

// Base:9:9
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l5 = {
            let l3 = {
                let l2 = l1.clone();
                f.builtin(rt::Builtin::Number, &[l2])?
            };
            let l4 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::BitOr, &l3, &l4)?
        };
        l1 = l5.clone();
        l5
    };
    let _ = {
        let l7 = p0.clone();
        let l8 = l1.clone();
        f.put(&l7, "p", l8.clone())?;
        l8
    };
    Ok(rt::Value::Undefined)
}

// Base:10:9
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let _ = {
        let l1 = (f.num(o0, p0)? + 1.0_f64);
        f.set(o0, p1, rt::Value::Real(l1))?;
        l1
    };
    let _ = {
        let l2 = f.num(o0, p0)?;
        let l3 = l2 + 1.0;
        f.set(o0, p1, rt::Value::Real(l3))?;
        l2
    };
    Ok(rt::Value::Undefined)
}

// Base:16:35
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l10 = {
            let l6 = {
                let l4 = {
                    let l1 = p0.clone();
                    let l2 = rt::make::text(" ");
                    f.bin(rt::BinaryOp::Add, &l1, &l2)?
                };
                let l5 = {
                    let l3 = p1.clone();
                    f.get(&l3, "p")?
                };
                f.bin(rt::BinaryOp::Add, &l4, &l5)?
            };
            let l7 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l6, &l7)?
        };
        let l11 = {
            let l8 = p1.clone();
            let l9 = rt::Value::Real(100.0_f64);
            f.call(&l8, "sum", &[l9], true)?
        };
        f.bin(rt::BinaryOp::Add, &l10, &l11)?
    });
    Ok(rt::Value::Undefined)
}

// Base:17:28
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l2 = p0.clone();
        let l3 = {
            let l1 = p1.clone();
            f.get(&l1, "seen")?
        };
        f.put(&l2, "row", l3.clone())?;
        l3
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Base:18:33
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "asked")?
    });
    Ok(rt::Value::Undefined)
}

// Base:19:29
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l2 = p0.clone();
        let l3 = {
            let l1 = p1.clone();
            f.get(&l1, "asked")?
        };
        f.put(&l2, "p", l3.clone())?;
        l3
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}
