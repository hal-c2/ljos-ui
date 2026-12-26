use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        145, 201, 213, 102, 193, 179, 149, 177, 125, 134, 77, 214, 100, 149, 172, 36, 44, 94, 134,
        130, 22, 244, 205, 206, 184, 83, 144, 98, 24, 66, 138, 187,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &["health.ts"],
};

// Main:9:13
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = p0.clone();
        let l5 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "samples")?
            };
            let l3 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        };
        f.put(&l4, "samples", l5.clone())?;
        l5
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = {
            let l9 = {
                let l7 = p0.clone();
                f.get(&l7, "bpm")?
            };
            let l10 = {
                let l8 = p0.clone();
                f.get(&l8, "samples")?
            };
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        f.put(&l11, "bpm", l12.clone())?;
        l12
    };
    let _ = {
        let l21 = p0.clone();
        let l22 = {
            let l14 = f.mark();
            let l16 = {
                let l15 = p0.clone();
                f.hand(&l15, "history")?
            };
            let l18 = {
                let l17 = p0.clone();
                f.hand(&l17, "bpm")?
            };
            let l19 = rt::Value::Real(3.0_f64);
            let l20 = s0_f0(f, &[l16, l18, l19])?;
            f.handed_back(l14, l20)?
        };
        f.put(&l21, "history", l22.clone())?;
        l22
    };
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l4 = rt::make::list([]);
    {
        let mut l12 = {
            let l5 = rt::Value::Real(0.0_f64);
            let l11 = {
                let l9 = {
                    let l7 = {
                        let l6 = l1.clone();
                        f.script().get(&l6, "length")?
                    };
                    let l8 = l3.clone();
                    f.bin(rt::BinaryOp::Sub, &l7, &l8)?
                };
                let l10 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Add, &l9, &l10)?
            };
            f.builtin(rt::Builtin::MathMax, &[l5, l11])?
        };
        'l13: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l16 = l12.clone();
                let l17 = {
                    let l15 = l1.clone();
                    f.script().get(&l15, "length")?
                };
                f.bin(rt::BinaryOp::Lt, &l16, &l17)?
            }) {
                break 'l13;
            }
            'b14: {
                let _ = {
                    let l21 = {
                        let l20 = {
                            let l18 = l1.clone();
                            let l19 = l12.clone();
                            f.script().index(&l18, &l19)?
                        };
                        if rt::make::nullish(&l20) {
                            l2.clone()
                        } else {
                            l20
                        }
                    };
                    rt::make::push(&mut l4, l21)
                };
            }
            let _ = {
                let l22 = f.number(&l12)?;
                let l23 = l22 + 1.0;
                l12 = rt::Value::Real(l23);
                rt::Value::Real(l22)
            };
        }
    }
    let _ = {
        let l24 = l2.clone();
        rt::make::push(&mut l4, l24)
    };
    return Ok(l4.clone());
    Ok(rt::Value::Undefined)
}
