use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Look",
    content: [
        85, 248, 137, 117, 4, 71, 228, 4, 251, 168, 58, 234, 184, 183, 109, 129, 32, 238, 76, 145,
        152, 175, 175, 252, 166, 101, 182, 209, 164, 142, 101, 68,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // untyped parameter: a of a function
        Some(e2),
        Some(e3),
        None, // untyped parameter: name of a function
    ],
    scripts: &[],
};

// Look:9:33
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l2 = rt::make::text("accent");
        let l3 = rt::Value::Real(7.0_f64);
        f.call(&l1, "ink", &[l2, l3], true)?
    });
    Ok(rt::Value::Undefined)
}

// Look:13:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l3 = {
            let l2 = l1.clone();
            f.builtin(rt::Builtin::String, &[l2])?
        };
        l1 = l3.clone();
        l3
    };
    return Ok(
        if rt::make::truthy(&{
            let l5 = l1.clone();
            let l6 = rt::make::text("accent");
            f.bin(rt::BinaryOp::StrictEq, &l5, &l6)?
        }) {
            {
                let l7 = p0.clone();
                f.get(&l7, "accent")?
            }
        } else {
            {
                let l8 = p0.clone();
                f.get(&l8, "ground")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Look:14:11
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let mut l3 = f.argv(2);
    let _ = {
        let l5 = {
            let l4 = l3.clone();
            f.builtin(rt::Builtin::Number, &[l4])?
        };
        l3 = l5.clone();
        l5
    };
    {
        let mut l7 = rt::Value::Real(0.0_f64);
        'l8: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l10 = l7.clone();
                let l11 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Le, &l10, &l11)?
            }) {
                break 'l8;
            }
            'b9: {
                let mut l19 = {
                    let l12 = p0.clone();
                    let l13 = l1.clone();
                    let l15 = {
                        let l14 = p0.clone();
                        f.get(&l14, "text")?
                    };
                    let l18 = {
                        let l16 = l7.clone();
                        let l17 = rt::Value::Real(4.0_f64);
                        f.bin(rt::BinaryOp::Div, &l16, &l17)?
                    };
                    f.call(&l12, "mix", &[l13, l15, l18], true)?
                };
                let mut l20 = rt::Value::Real(f64::INFINITY);
                'l21: for l23 in f.items(&l2.clone())? {
                    f.tick()?;
                    let mut l24 = l23;
                    'b22: {
                        let _ = {
                            let l33 = {
                                let l25 = l20.clone();
                                let l32 = {
                                    let l30 = {
                                        let l28 = {
                                            let l26 = l24.clone();
                                            f.get(&l26, "r")?
                                        };
                                        let l29 = {
                                            let l27 = l19.clone();
                                            f.get(&l27, "r")?
                                        };
                                        f.bin(rt::BinaryOp::Sub, &l28, &l29)?
                                    };
                                    let l31 = rt::Value::Real(10.0_f64);
                                    f.bin(rt::BinaryOp::Mul, &l30, &l31)?
                                };
                                f.builtin(rt::Builtin::MathMin, &[l25, l32])?
                            };
                            l20 = l33.clone();
                            l33
                        };
                    }
                }
                if rt::make::truthy(&{
                    let l35 = l20.clone();
                    let l36 = l3.clone();
                    f.bin(rt::BinaryOp::Ge, &l35, &l36)?
                }) {
                    return Ok(l19.clone());
                } else {
                }
            }
            let _ = {
                let l37 = f.number(&l7)?;
                let l38 = l37 + 1.0;
                l7 = rt::Value::Real(l38);
                rt::Value::Real(l37)
            };
        }
    }
    return Ok({
        let l39 = p0.clone();
        f.get(&l39, "text")?
    });
    Ok(rt::Value::Undefined)
}
