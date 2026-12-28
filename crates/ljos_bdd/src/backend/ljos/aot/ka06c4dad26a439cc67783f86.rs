use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        160, 108, 77, 173, 38, 164, 57, 204, 103, 120, 63, 134, 77, 246, 235, 158, 249, 151, 213,
        98, 75, 199, 60, 145, 74, 223, 152, 243, 221, 129, 238, 241,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &["spots.ts"],
};

// Main:8:13
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = p0.clone();
        let l5 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "count")?
            };
            let l3 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        };
        f.put(&l4, "count", l5.clone())?;
        l5
    };
    let _ = {
        let l14 = p0.clone();
        let l15 = {
            let l13 = 'c7: {
                {
                    let l11 = {
                        let l10 = {
                            let l8 = s0_c0(f)?;
                            let l9 = rt::Value::Real(0.0_f64);
                            f.index(&l8, &l9)?
                        };
                        if rt::make::nullish(&l10) {
                            break 'c7 rt::Value::Undefined;
                        }
                        l10
                    };
                    f.get(&l11, "x")?
                }
            };
            if rt::make::nullish(&l13) {
                {
                    let l12 = rt::Value::Real(1.0_f64);
                    f.unary(rt::UnaryOp::Neg, &l12)?
                }
            } else {
                l13
            }
        };
        f.put(&l14, "first", l15.clone())?;
        l15
    };
    Ok(rt::Value::Undefined)
}

fn s0_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([rt::make::record([
        ("x", rt::Value::Real(4.0_f64)),
        ("y", rt::Value::Real(5.0_f64)),
    ])]))
}
