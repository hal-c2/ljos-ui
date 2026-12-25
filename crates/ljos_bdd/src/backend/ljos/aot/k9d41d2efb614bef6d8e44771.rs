use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        157, 65, 210, 239, 182, 20, 190, 246, 216, 228, 71, 113, 115, 165, 132, 250, 123, 89, 42,
        203, 0, 182, 105, 93, 193, 173, 105, 111, 131, 114, 208, 225,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "index",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "modelData",
            kind: rt::Kind::String,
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
    ],
    scripts: &["shape.ts"],
};

// Main:9:48
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "taps")?
            };
            let l3 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::Gt, &l2, &l3)?
        }) {
            rt::make::record([
                ("x", {
                    let l5 = {
                        let l4 = p0.clone();
                        f.get(&l4, "taps")?
                    };
                    let l6 = rt::Value::Real(10.0_f64);
                    f.bin(rt::BinaryOp::Mul, &l5, &l6)?
                }),
                ("y", rt::Value::Real(5.0_f64)),
            ])
        } else {
            rt::make::record([
                ("x", rt::Value::Real(0.0_f64)),
                ("y", rt::Value::Real(0.0_f64)),
            ])
        },
    );
    Ok(rt::Value::Undefined)
}

// Main:10:43
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "spot")?
        };
        f.get(&l2, "x")?
    });
    Ok(rt::Value::Undefined)
}

// Main:13:27
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let _ = {
        let l5 = p0.clone();
        let l3 = f.number(&f.get(&l5, "taps")?)?;
        let l4 = l3 + 1.0;
        f.put(&l5, "taps", rt::Value::Real(l4))?;
        rt::Value::Real(l3)
    };
    let _ = {
        let l9 = p0.clone();
        let l10 = if rt::make::truthy(&{
            let l7 = {
                let l6 = p0.clone();
                f.get(&l6, "taps")?
            };
            let l8 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Gt, &l7, &l8)?
        }) {
            rt::make::text("idle")
        } else {
            rt::make::text("busy")
        };
        f.put(&l9, "mode", l10.clone())?;
        l10
    };
    Ok(rt::Value::Undefined)
}

// Main:16:24
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok(s0_c0(f)?);
    Ok(rt::Value::Undefined)
}

// Main:20:33
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(1, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::String(rt::js::concat(
        &(rt::Atom::from("cell")),
        &rt::js::number_text(f.num(o0, p0)?),
    )));
}

// Main:21:51
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(1, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    return Ok(rt::Value::String(rt::js::concat(
        &rt::js::number_text(f.num(o0, p0)?),
        &(f.str(o0, p1)?),
    )));
}

// Main:22:44
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l5 = p0.clone();
        let l6 = {
            let l3 = {
                let l1 = p0.clone();
                f.get(&l1, "row")?
            };
            let l4 = {
                let l2 = p1.clone();
                f.get(&l2, "tag")?
            };
            f.bin(rt::BinaryOp::Add, &l3, &l4)?
        };
        f.put(&l5, "row", l6.clone())?;
        l6
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

fn s0_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([
        rt::make::text("a"),
        rt::make::text("b"),
        rt::make::text("c"),
    ]))
}
