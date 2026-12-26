use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        137, 52, 122, 251, 199, 122, 200, 200, 143, 127, 137, 198, 65, 149, 28, 221, 74, 118, 238,
        231, 220, 27, 171, 227, 185, 34, 231, 237, 153, 228, 204, 38,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3), Some(e4)],
    scripts: &[],
};

// Main:8:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l5 = p0.clone();
        let l6 = {
            let l2 = p1.clone();
            let l3 = rt::Value::Null;
            let l4 = rt::make::record([("implicitWidth", l1.clone())]);
            f.call(&l2, "createObject", &[l3, l4], true)?
        };
        f.put(&l5, "last", l6.clone())?;
        l6
    };
    let _ = {
        let l8 = p2.clone();
        let l10 = {
            let l9 = p0.clone();
            f.get(&l9, "last")?
        };
        f.call(&l8, "addItem", &[l10], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:12:11
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    'l1: for l3 in f.items(&rt::make::list([
        rt::Value::Real(100.0_f64),
        rt::Value::Real(240.0_f64),
        rt::Value::Real(300.0_f64),
    ]))? {
        f.tick()?;
        let mut l4 = l3;
        'b2: {
            let _ = {
                let l5 = p0.clone();
                let l6 = l4.clone();
                f.call(&l5, "add", &[l6], false)?
            };
        }
    }
    Ok(rt::Value::Undefined)
}

// Main:13:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "last")?
        };
        let l4 = f.call(&l1, "destroy", &[], false)?;
        f.still(l3)?;
        l4
    };
    Ok(rt::Value::Undefined)
}

// Main:18:28
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::Value::Real(220.0_f64);
        let l11 = {
            let l2 = rt::Value::Real(360.0_f64);
            let l10 = {
                let l8 = {
                    let l5 = {
                        let l3 = p0.clone();
                        f.call(&l3, "widest", &[], true)?
                    };
                    let l6 = {
                        let l4 = p0.clone();
                        f.get(&l4, "leftPadding")?
                    };
                    f.bin(rt::BinaryOp::Add, &l5, &l6)?
                };
                let l9 = {
                    let l7 = p0.clone();
                    f.get(&l7, "rightPadding")?
                };
                f.bin(rt::BinaryOp::Add, &l8, &l9)?
            };
            f.builtin(rt::Builtin::MathMin, &[l2, l10])?
        };
        f.builtin(rt::Builtin::MathMax, &[l1, l11])?
    });
    Ok(rt::Value::Undefined)
}

// Main:19:13
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = rt::Value::Real(0.0_f64);
    {
        let mut l2 = rt::Value::Real(0.0_f64);
        'l3: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l6 = l2.clone();
                let l7 = {
                    let l5 = p0.clone();
                    f.get(&l5, "count")?
                };
                f.bin(rt::BinaryOp::Lt, &l6, &l7)?
            }) {
                break 'l3;
            }
            'b4: {
                let _ = {
                    let l13 = {
                        let l8 = l1.clone();
                        let l12 = {
                            let l11 = {
                                let l9 = p0.clone();
                                let l10 = l2.clone();
                                f.call(&l9, "itemAt", &[l10], true)?
                            };
                            f.get(&l11, "implicitWidth")?
                        };
                        f.builtin(rt::Builtin::MathMax, &[l8, l12])?
                    };
                    l1 = l13.clone();
                    l13
                };
            }
            let _ = {
                let l15 = f.number(&l2)?;
                let l16 = l15 + 1.0;
                l2 = rt::Value::Real(l16);
                rt::Value::Real(l16)
            };
        }
    }
    return Ok(l1.clone());
    Ok(rt::Value::Undefined)
}
