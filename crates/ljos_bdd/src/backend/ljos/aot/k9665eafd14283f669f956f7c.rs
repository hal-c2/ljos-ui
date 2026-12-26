use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        150, 101, 234, 253, 20, 40, 63, 102, 159, 149, 111, 124, 65, 6, 254, 223, 142, 252, 71,
        254, 189, 206, 163, 119, 227, 174, 3, 82, 174, 72, 214, 242,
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
