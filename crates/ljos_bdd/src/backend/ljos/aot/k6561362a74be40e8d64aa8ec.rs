use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        101, 97, 54, 42, 116, 190, 64, 232, 214, 74, 168, 236, 62, 183, 74, 32, 48, 33, 99, 201,
        75, 236, 88, 160, 154, 12, 69, 146, 58, 111, 161, 196,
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
    return Ok(rt::make::record([("width", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Main:12:39
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::list([rt::make::record([("width", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })])]));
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
    return Ok(rt::make::record([("width", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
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
    return Ok(rt::make::record([("width", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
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
        let l2 = p0.clone();
        let l3 = rt::make::record([("width", {
            let l1 = p0.clone();
            f.get(&l1, "n")?
        })]);
        f.put(&l2, "written", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

// Main:21:11
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = rt::make::record([("width", {
            let l2 = p0.clone();
            f.get(&l2, "n")?
        })]);
        f.call(&l1, "send", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}
