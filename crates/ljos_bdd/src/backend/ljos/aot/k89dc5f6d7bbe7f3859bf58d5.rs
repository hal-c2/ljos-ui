use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        137, 220, 95, 109, 123, 190, 127, 56, 89, 191, 88, 213, 14, 172, 255, 15, 111, 122, 194,
        186, 186, 18, 64, 151, 255, 58, 76, 211, 199, 168, 38, 98,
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
        let l11 = p0.clone();
        let l12 = {
            let l10 = {
                let l7 = s0_c0(f)?;
                let l8 = rt::Value::Real(0.0_f64);
                f.index(&l7, &l8)?
            };
            if rt::make::nullish(&l10) {
                {
                    let l9 = rt::Value::Real(1.0_f64);
                    f.unary(rt::UnaryOp::Neg, &l9)?
                }
            } else {
                l10
            }
        };
        f.put(&l11, "first", l12.clone())?;
        l12
    };
    Ok(rt::Value::Undefined)
}

fn s0_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([
        rt::Value::Real(4.0_f64),
        rt::Value::Real(5.0_f64),
    ]))
}
