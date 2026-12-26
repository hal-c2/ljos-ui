use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "HeartPage",
    content: [
        192, 223, 201, 99, 201, 62, 245, 170, 255, 156, 115, 169, 2, 134, 119, 66, 207, 131, 108,
        47, 29, 160, 174, 139, 186, 130, 193, 172, 207, 214, 192, 182,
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
    ],
    scripts: &[],
};

// HeartPage:11:16
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:12:12
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(50.0_f64)
        } else {
            rt::Value::Real(24.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:18:12
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "inset")?
        };
        let l3 = rt::Value::Real(4.0_f64);
        f.bin(rt::BinaryOp::Add, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:19:12
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(96.0_f64)
        } else {
            rt::Value::Real(76.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:20:16
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l7 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l8 = {
            let l5 = rt::Value::Real(2.0_f64);
            let l6 = {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "inset")?
                };
                let l4 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Add, &l3, &l4)?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        f.bin(rt::BinaryOp::Sub, &l7, &l8)?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:21:22
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(104.0_f64)
        } else {
            rt::Value::Real(150.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:22:16
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:23:16
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:27:35
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// HeartPage:28:25
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:29:31
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(44.0_f64)
        } else {
            rt::Value::Real(30.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:42:39
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:43:32
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// HeartPage:45:32
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "index")?
            };
            let l3 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l6 = {
                    let l5 = {
                        let l4 = p1.clone();
                        f.peek(&l4, "watch")?
                    };
                    f.peek(&l5, "rings")?
                };
                f.get(&l6, "move")?
            }
        } else {
            if rt::make::truthy(&{
                let l8 = {
                    let l7 = p0.clone();
                    f.get(&l7, "index")?
                };
                let l9 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
            }) {
                {
                    let l12 = {
                        let l11 = {
                            let l10 = p1.clone();
                            f.peek(&l10, "watch")?
                        };
                        f.peek(&l11, "rings")?
                    };
                    f.get(&l12, "exercise")?
                }
            } else {
                {
                    let l15 = {
                        let l14 = {
                            let l13 = p1.clone();
                            f.peek(&l13, "watch")?
                        };
                        f.peek(&l14, "rings")?
                    };
                    f.get(&l15, "stand")?
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:47:31
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "index")?
            };
            let l3 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l5 = {
                    let l4 = p1.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "magenta")?
            }
        } else {
            if rt::make::truthy(&{
                let l7 = {
                    let l6 = p0.clone();
                    f.get(&l6, "index")?
                };
                let l8 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }) {
                {
                    let l10 = {
                        let l9 = p1.clone();
                        f.peek(&l9, "theme")?
                    };
                    f.get(&l10, "green")?
                }
            } else {
                {
                    let l12 = {
                        let l11 = p1.clone();
                        f.peek(&l11, "theme")?
                    };
                    f.get(&l12, "cyan")?
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:53:27
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "index")?
            };
            let l3 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l4 = rt::make::text("Move");
                let l5 = rt::make::text("");
                let l6 = rt::make::text("Move");
                let l7 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l4, l5, l6, l7])?
            }
        } else {
            if rt::make::truthy(&{
                let l9 = {
                    let l8 = p0.clone();
                    f.get(&l8, "index")?
                };
                let l10 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l9, &l10)?
            }) {
                {
                    let l11 = rt::make::text("Exercise");
                    let l12 = rt::make::text("");
                    let l13 = rt::make::text("Exercise");
                    let l14 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l11, l12, l13, l14])?
                }
            } else {
                {
                    let l15 = rt::make::text("Stand");
                    let l16 = rt::make::text("");
                    let l17 = rt::make::text("Stand");
                    let l18 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l15, l16, l17, l18])?
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// HeartPage:54:28
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "muted")?
    });
    Ok(rt::Value::Undefined)
}
