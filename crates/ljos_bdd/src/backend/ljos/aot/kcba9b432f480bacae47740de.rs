use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        203, 169, 180, 50, 244, 128, 186, 202, 228, 119, 64, 222, 60, 134, 164, 111, 77, 49, 151,
        145, 165, 160, 223, 188, 58, 118, 248, 230, 134, 209, 227, 195,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Main:6:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::Value::Real(220.0_f64);
        let l9 = {
            let l2 = rt::Value::Real(360.0_f64);
            let l8 = {
                let l6 = {
                    let l4 = {
                        let l3 = p0.clone();
                        f.call(&l3, "widest", &[], true)?
                    };
                    let l5 = rt::Value::Real(8.0_f64);
                    f.bin(rt::BinaryOp::Add, &l4, &l5)?
                };
                let l7 = rt::Value::Real(8.0_f64);
                f.bin(rt::BinaryOp::Add, &l6, &l7)?
            };
            f.builtin(rt::Builtin::MathMin, &[l2, l8])?
        };
        f.builtin(rt::Builtin::MathMax, &[l1, l9])?
    });
    Ok(rt::Value::Undefined)
}

// Main:8:11
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
                let mut l10 = {
                    let l8 = p0.clone();
                    let l9 = l2.clone();
                    f.call(&l8, "itemAt", &[l9], true)?
                };
                if rt::make::truthy(&l10.clone()) {
                    let _ = {
                        let l14 = {
                            let l11 = l1.clone();
                            let l13 = {
                                let l12 = l10.clone();
                                f.get(&l12, "implicitWidth")?
                            };
                            f.builtin(rt::Builtin::MathMax, &[l11, l13])?
                        };
                        l1 = l14.clone();
                        l14
                    };
                } else {
                }
            }
            let _ = {
                let l16 = f.number(&l2)?;
                let l17 = l16 + 1.0;
                l2 = rt::Value::Real(l17);
                rt::Value::Real(l16)
            };
        }
    }
    return Ok(l1.clone());
    Ok(rt::Value::Undefined)
}

// Main:20:35
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = rt::Value::Real(100.0_f64);
        let l4 = {
            let l1 = p0.clone();
            let l2 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Add, &l1, &l2)?
        };
        f.bin(rt::BinaryOp::Mul, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}
