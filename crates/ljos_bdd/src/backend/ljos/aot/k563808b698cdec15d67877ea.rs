use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Created",
    content: [
        86, 56, 8, 182, 152, 205, 236, 21, 214, 120, 119, 234, 132, 221, 162, 135, 142, 186, 227,
        68, 16, 59, 158, 135, 98, 20, 125, 41, 151, 79, 26, 48,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Created:7:9
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l14 = rt::make::record([
            (
                "at",
                rt::make::record([
                    ("x", {
                        let l3 = p2.clone();
                        f.get(&l3, "n")?
                    }),
                    ("y", rt::make::text("2")),
                ]),
            ),
            (
                "area",
                rt::make::record([("width", {
                    let l4 = p2.clone();
                    f.get(&l4, "n")?
                })]),
            ),
            (
                "r",
                rt::make::record([("width", {
                    let l5 = p2.clone();
                    f.get(&l5, "n")?
                })]),
            ),
            (
                "v",
                rt::make::record([("y", {
                    let l6 = p2.clone();
                    f.get(&l6, "n")?
                })]),
            ),
            (
                "q",
                rt::make::record([("x", {
                    let l7 = p2.clone();
                    f.get(&l7, "n")?
                })]),
            ),
            (
                "c",
                rt::make::record([
                    ("hsvHue", rt::Value::Real(0.5_f64)),
                    ("hsvSaturation", rt::Value::Real(1.0_f64)),
                    ("hsvValue", {
                        let l9 = {
                            let l8 = p2.clone();
                            f.get(&l8, "n")?
                        };
                        let l10 = rt::Value::Real(2.0_f64);
                        f.bin(rt::BinaryOp::Sub, &l9, &l10)?
                    }),
                ]),
            ),
            (
                "f",
                rt::make::record([
                    ("family", rt::make::text("x")),
                    ("pixelSize", {
                        let l12 = {
                            let l11 = p2.clone();
                            f.get(&l11, "n")?
                        };
                        let l13 = rt::Value::Real(4.0_f64);
                        f.bin(rt::BinaryOp::Mul, &l12, &l13)?
                    }),
                    ("bold", rt::Value::Bool(true)),
                ]),
            ),
        ]);
        f.call(&l1, "createObject", &[l2, l14], false)?
    };
    Ok(rt::Value::Undefined)
}

// Created:13:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l10 = rt::make::record([
            (
                "at",
                rt::make::record([
                    ("x", rt::Value::Null),
                    ("y", {
                        let l4 = {
                            let l3 = p2.clone();
                            f.get(&l3, "n")?
                        };
                        let l5 = rt::Value::Real(2.0_f64);
                        f.bin(rt::BinaryOp::Gt, &l4, &l5)?
                    }),
                ]),
            ),
            (
                "area",
                rt::make::record([
                    ("width", {
                        let l7 = {
                            let l6 = p2.clone();
                            f.get(&l6, "n")?
                        };
                        let l8 = rt::make::text("px");
                        f.bin(rt::BinaryOp::Add, &l7, &l8)?
                    }),
                    ("height", {
                        let l9 = p2.clone();
                        f.get(&l9, "n")?
                    }),
                ]),
            ),
        ]);
        f.call(&l1, "createObject", &[l2, l10], false)?
    };
    Ok(rt::Value::Undefined)
}
