use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Later",
    content: [
        240, 55, 182, 5, 237, 196, 39, 123, 189, 181, 231, 121, 144, 221, 133, 246, 102, 232, 167,
        117, 38, 134, 175, 59, 163, 235, 34, 248, 252, 23, 240, 0,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Later:8:9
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
        let l15 = rt::Value::Real(1.0_f64);
        f.call(&l1, "incubateObject", &[l2, l14, l15], false)?
    };
    Ok(rt::Value::Undefined)
}

// Later:14:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::text("Box.qml");
        let l14 = rt::make::record([
            (
                "at",
                rt::make::record([
                    ("x", {
                        let l3 = p1.clone();
                        f.get(&l3, "n")?
                    }),
                    ("y", rt::make::text("2")),
                ]),
            ),
            (
                "area",
                rt::make::record([("width", {
                    let l4 = p1.clone();
                    f.get(&l4, "n")?
                })]),
            ),
            (
                "r",
                rt::make::record([("width", {
                    let l5 = p1.clone();
                    f.get(&l5, "n")?
                })]),
            ),
            (
                "v",
                rt::make::record([("y", {
                    let l6 = p1.clone();
                    f.get(&l6, "n")?
                })]),
            ),
            (
                "q",
                rt::make::record([("x", {
                    let l7 = p1.clone();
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
                            let l8 = p1.clone();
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
                            let l11 = p1.clone();
                            f.get(&l11, "n")?
                        };
                        let l13 = rt::Value::Real(4.0_f64);
                        f.bin(rt::BinaryOp::Mul, &l12, &l13)?
                    }),
                    ("bold", rt::Value::Bool(true)),
                ]),
            ),
        ]);
        f.call(&l1, "setSource", &[l2, l14], false)?
    };
    Ok(rt::Value::Undefined)
}
