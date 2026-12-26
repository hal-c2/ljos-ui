use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Strip",
    content: [
        100, 51, 206, 31, 232, 212, 10, 142, 175, 228, 140, 108, 169, 231, 241, 133, 87, 78, 20,
        166, 12, 250, 75, 103, 71, 236, 253, 105, 134, 163, 57, 113,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Strip:10:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(1.0_f64);
        let l2 = rt::Value::Real(1.0_f64);
        let l3 = rt::Value::Real(1.0_f64);
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l3])?
    });
    Ok(rt::Value::Undefined)
}

// Strip:16:12
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l5 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "size")?
                };
                f.get(&l2, "x")?
            };
            let l4 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Div, &l3, &l4)?
        };
        let l10 = {
            let l8 = {
                let l7 = {
                    let l6 = p0.clone();
                    f.peek(&l6, "size")?
                };
                f.get(&l7, "y")?
            };
            let l9 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Div, &l8, &l9)?
        };
        let l15 = {
            let l13 = {
                let l12 = {
                    let l11 = p0.clone();
                    f.peek(&l11, "size")?
                };
                f.get(&l12, "z")?
            };
            let l14 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Div, &l13, &l14)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l5, l10, l15])?
    });
    Ok(rt::Value::Undefined)
}

// Strip:21:25
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l8 = {
            let l6 = {
                let l3 = {
                    let l2 = {
                        let l1 = p0.clone();
                        f.peek(&l1, "tint")?
                    };
                    f.get(&l2, "r")?
                };
                let l4 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Mul, &l3, &l4)?
            };
            let l7 = {
                let l5 = p0.clone();
                f.get(&l5, "level")?
            };
            f.bin(rt::BinaryOp::Mul, &l6, &l7)?
        };
        let l16 = {
            let l14 = {
                let l11 = {
                    let l10 = {
                        let l9 = p0.clone();
                        f.peek(&l9, "tint")?
                    };
                    f.get(&l10, "g")?
                };
                let l12 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Mul, &l11, &l12)?
            };
            let l15 = {
                let l13 = p0.clone();
                f.get(&l13, "level")?
            };
            f.bin(rt::BinaryOp::Mul, &l14, &l15)?
        };
        let l24 = {
            let l22 = {
                let l19 = {
                    let l18 = {
                        let l17 = p0.clone();
                        f.peek(&l17, "tint")?
                    };
                    f.get(&l18, "b")?
                };
                let l20 = rt::Value::Real(4.0_f64);
                f.bin(rt::BinaryOp::Mul, &l19, &l20)?
            };
            let l23 = {
                let l21 = p0.clone();
                f.get(&l21, "level")?
            };
            f.bin(rt::BinaryOp::Mul, &l22, &l23)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l8, l16, l24])?
    });
    Ok(rt::Value::Undefined)
}
