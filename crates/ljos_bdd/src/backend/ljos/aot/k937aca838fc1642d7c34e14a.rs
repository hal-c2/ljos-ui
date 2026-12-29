use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "QuickSettings",
    content: [
        147, 122, 202, 131, 143, 193, 100, 45, 124, 52, 225, 74, 123, 66, 254, 10, 61, 195, 213,
        43, 106, 194, 254, 77, 223, 254, 113, 237, 240, 107, 66, 96,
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
        Some(e8),
        Some(e9),
        Some(e10),
        Some(e11),
        Some(e12),
        Some(e13),
        Some(e14),
        Some(e15),
        Some(e16),
        Some(e17),
        Some(e18),
        Some(e19),
        Some(e20),
    ],
    scripts: &[],
};

// QuickSettings:11:16
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:12:12
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(58.0_f64)
        } else {
            rt::Value::Real(30.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// QuickSettings:13:15
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::make::text("BATTERY {0} %");
        let l2 = rt::make::text("");
        let l3 = rt::make::text("BATTERY {0} %");
        let l4 = rt::make::text("0");
        let l7 = {
            let l6 = {
                let l5 = p0.clone();
                f.peek(&l5, "watch")?
            };
            f.get(&l6, "battery")?
        };
        f.builtin(rt::Builtin::Message, &[l1, l2, l3, l4, l7])?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:17:35
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "horizontalCenter")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:18:12
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(86.0_f64)
        } else {
            rt::Value::Real(58.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// QuickSettings:22:15
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "track")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:24:20
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l7 = {
            let l5 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "parent")?
                };
                f.get(&l2, "width")?
            };
            let l6 = {
                let l4 = {
                    let l3 = p1.clone();
                    f.peek(&l3, "watch")?
                };
                f.get(&l4, "battery")?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        let l8 = rt::Value::Real(100.0_f64);
        f.bin(rt::BinaryOp::Div, &l7, &l8)?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:25:21
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "height")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:27:19
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "green")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:32:27
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:36:20
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:39:17
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "quiet")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:40:19
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "magenta")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:41:24
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = {
            let l1 = p0.clone();
            f.get(&l1, "watch")?
        };
        let l5 = rt::Value::Bool(!rt::make::truthy(&{
            let l3 = {
                let l2 = p0.clone();
                f.peek(&l2, "watch")?
            };
            f.get(&l3, "quiet")?
        }));
        f.put(&l4, "quiet", l5.clone())?;
        l5
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// QuickSettings:44:20
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:47:17
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "alwaysOn")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:48:24
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = {
            let l1 = p0.clone();
            f.get(&l1, "watch")?
        };
        let l5 = rt::Value::Bool(!rt::make::truthy(&{
            let l3 = {
                let l2 = p0.clone();
                f.peek(&l2, "watch")?
            };
            f.get(&l3, "alwaysOn")?
        }));
        f.put(&l4, "alwaysOn", l5.clone())?;
        l5
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// QuickSettings:51:20
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:54:17
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "bloom")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:55:19
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "amber")?
    });
    Ok(rt::Value::Undefined)
}

// QuickSettings:56:24
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = {
            let l1 = p0.clone();
            f.get(&l1, "watch")?
        };
        let l5 = rt::Value::Bool(!rt::make::truthy(&{
            let l3 = {
                let l2 = p0.clone();
                f.peek(&l2, "watch")?
            };
            f.get(&l3, "bloom")?
        }));
        f.put(&l4, "bloom", l5.clone())?;
        l5
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}
