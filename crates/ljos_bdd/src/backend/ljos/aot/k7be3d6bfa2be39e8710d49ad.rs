use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "NativePanel",
    content: [
        123, 227, 214, 191, 162, 190, 57, 232, 113, 13, 73, 173, 210, 253, 0, 184, 79, 62, 228, 64,
        147, 204, 7, 128, 183, 253, 206, 147, 181, 230, 165, 174,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "writes",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "log",
            kind: rt::Kind::String,
            write: false,
        },
        rt::PropSite {
            name: "log",
            kind: rt::Kind::String,
            write: true,
        },
        rt::PropSite {
            name: "seen",
            kind: rt::Kind::String,
            write: false,
        },
    ],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3), Some(e4), Some(e5)],
    scripts: &[],
};

// NativePanel:11:17
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "source")?
    });
    Ok(rt::Value::Undefined)
}

// NativePanel:12:17
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// NativePanel:13:26
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l9 = p0.clone();
        let l11 = f.get(&l9, "log")?;
        let l10 = {
            let l7 = {
                let l5 = rt::make::text("held");
                let l6 = if rt::make::truthy(&{
                    let l1 = p1.clone();
                    f.get(&l1, "held")?
                }) {
                    {
                        let l3 = {
                            let l2 = p1.clone();
                            f.peek(&l2, "held")?
                        };
                        f.get(&l3, "objectName")?
                    }
                } else {
                    {
                        let l4 = p1.clone();
                        f.get(&l4, "held")?
                    }
                };
                f.bin(rt::BinaryOp::Add, &l5, &l6)?
            };
            let l8 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l7, &l8)?
        };
        let l10 = f.bin(rt::BinaryOp::Add, &l11, &l10)?;
        f.put(&l9, "log", l10.clone())?;
        l10
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// NativePanel:15:32
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 1)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Bool((f.num(o0, p0)? > 0.0_f64)));
}

// NativePanel:16:31
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l14 = {
            let l9 = {
                let l7 = {
                    let l4 = if rt::make::truthy(&{
                        let l1 = p0.clone();
                        f.get(&l1, "held")?
                    }) {
                        {
                            let l3 = {
                                let l2 = p0.clone();
                                f.peek(&l2, "held")?
                            };
                            f.get(&l3, "objectName")?
                        }
                    } else {
                        rt::make::text("null")
                    };
                    let l5 = rt::make::text("/");
                    f.bin(rt::BinaryOp::Add, &l4, &l5)?
                };
                let l8 = {
                    let l6 = p1.clone();
                    f.get(&l6, "tab")?
                };
                f.bin(rt::BinaryOp::Add, &l7, &l8)?
            };
            let l10 = rt::make::text("/");
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        let l15 = if rt::make::truthy(&{
            let l11 = p0.clone();
            f.get(&l11, "view")?
        }) {
            {
                let l13 = {
                    let l12 = p0.clone();
                    f.peek(&l12, "view")?
                };
                f.get(&l13, "objectName")?
            }
        } else {
            rt::make::text("null")
        };
        f.bin(rt::BinaryOp::Add, &l14, &l15)?
    });
    Ok(rt::Value::Undefined)
}

// NativePanel:19:32
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    let p1 = f.prop(o0, 2)?;
    let p2 = f.prop(o0, 3)?;
    let _ = {
        let l1 = rt::js::concat(
            &(f.str(o0, p0)?),
            &(rt::js::concat(&(rt::Atom::from("completed")), &(f.str(o0, p2)?))),
        );
        f.set(o0, p1, rt::Value::String(l1.clone()))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}
