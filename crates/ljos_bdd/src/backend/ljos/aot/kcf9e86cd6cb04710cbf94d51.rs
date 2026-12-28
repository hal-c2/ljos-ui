use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        207, 158, 134, 205, 108, 176, 71, 16, 203, 249, 77, 81, 95, 236, 129, 63, 46, 90, 59, 143,
        127, 199, 164, 178, 120, 206, 30, 116, 84, 235, 17, 163,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        None, // literal: a regular expression
        Some(e1),
        Some(e2),
        Some(e3),
        Some(e4),
        Some(e5),
        Some(e6),
        Some(e7),
        Some(e8),
        None, // spread
        None, // array
        Some(e11),
        Some(e12),
        Some(e13),
        Some(e14),
        Some(e15),
        Some(e16),
    ],
    scripts: &[],
};

// Main:10:28
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "ints")?
    });
    Ok(rt::Value::Undefined)
}

// Main:10:55
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "n")?
            };
            let l3 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::Gt, &l2, &l3)?
        }) {
            {
                let l4 = p0.clone();
                f.get(&l4, "ints")?
            }
        } else {
            rt::make::list([])
        },
    );
    Ok(rt::Value::Undefined)
}

// Main:11:70
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "got", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

// Main:12:9
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = rt::make::list([rt::make::text("a"), {
            let l2 = p1.clone();
            f.get(&l2, "n")?
        }]);
        f.call(&l1, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:13:9
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l4 = rt::make::list([
            rt::make::list([{
                let l2 = p1.clone();
                f.get(&l2, "n")?
            }]),
            rt::make::list([]),
            rt::make::record([(
                "deep",
                rt::make::list([{
                    let l3 = p1.clone();
                    f.get(&l3, "n")?
                }]),
            )]),
        ]);
        f.call(&l1, "sendMessage", &[l4], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:14:9
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::list([]);
        f.call(&l1, "sendMessage", &[l2], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:15:9
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = {
            let l2 = p1.clone();
            f.get(&l2, "held")?
        };
        f.call(&l1, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:16:9
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l6 = {
            let (l2, l4) = {
                let l3 = p1.clone();
                f.look(&l3, "ints")?
            };
            let l5 = f.call(&l2, "slice", &[], true)?;
            f.still(l4)?;
            l5
        };
        f.call(&l1, "sendMessage", &[l6], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:19:9
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = {
            let l2 = p1.clone();
            f.get(&l2, "ints")?
        };
        f.call(&l1, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:20:9
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l2 = {
        let l1 = p0.clone();
        f.get(&l1, "ints")?
    };
    let _ = {
        let l3 = p1.clone();
        let l4 = l2.clone();
        f.call(&l3, "sendMessage", &[l4], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:21:9
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = {
            let l2 = p1.clone();
            f.get(&l2, "copy")?
        };
        f.call(&l1, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:22:9
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = {
            let l2 = p1.clone();
            f.get(&l2, "chosen")?
        };
        f.call(&l1, "sendMessage", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:23:9
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::text("none");
        f.call(&l1, "sendMessage", &[l2], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:24:9
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::text("deep");
        f.call(&l1, "sendMessage", &[l2], false)?
    };
    Ok(rt::Value::Undefined)
}
