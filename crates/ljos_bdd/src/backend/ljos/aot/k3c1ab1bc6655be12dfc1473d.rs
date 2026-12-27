use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Maps",
    content: [
        60, 26, 177, 188, 102, 85, 190, 18, 223, 193, 71, 61, 141, 160, 217, 187, 100, 227, 239,
        125, 70, 147, 56, 115, 191, 100, 30, 209, 22, 159, 139, 195,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        Some(e1),
        Some(e2),
        None, // literal: a regular expression
    ],
    scripts: &[],
};

// Maps:7:30
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([
        (
            "features",
            rt::make::record([("liga", {
                let l2 = {
                    let l1 = p0.clone();
                    f.get(&l1, "n")?
                };
                let l3 = rt::Value::Real(3.0_f64);
                f.bin(rt::BinaryOp::Sub, &l2, &l3)?
            })]),
        ),
        (
            "variableAxes",
            rt::make::record([("wght", {
                let l5 = {
                    let l4 = p0.clone();
                    f.get(&l4, "n")?
                };
                let l6 = rt::Value::Real(100.0_f64);
                f.bin(rt::BinaryOp::Mul, &l5, &l6)?
            })]),
        ),
    ]));
    Ok(rt::Value::Undefined)
}

// Maps:11:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l7 = p0.clone();
        let l8 = rt::make::record([
            (
                "features",
                rt::make::record([("liga", {
                    let l2 = {
                        let l1 = p0.clone();
                        f.get(&l1, "n")?
                    };
                    let l3 = rt::Value::Real(3.0_f64);
                    f.bin(rt::BinaryOp::Sub, &l2, &l3)?
                })]),
            ),
            (
                "variableAxes",
                rt::make::record([("wght", {
                    let l5 = {
                        let l4 = p0.clone();
                        f.get(&l4, "n")?
                    };
                    let l6 = rt::Value::Real(100.0_f64);
                    f.bin(rt::BinaryOp::Mul, &l5, &l6)?
                })]),
            ),
        ]);
        f.put(&l7, "written", l8.clone())?;
        l8
    };
    let _ = {
        let l13 = p0.clone();
        let l14 = {
            let l12 = {
                let l11 = {
                    let l10 = p0.clone();
                    f.peek(&l10, "written")?
                };
                f.peek(&l11, "variableAxes")?
            };
            f.get(&l12, "wght")?
        };
        f.put(&l13, "axis", l14.clone())?;
        l14
    };
    Ok(rt::Value::Undefined)
}

// Maps:15:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l9 = rt::make::record([(
            "f",
            rt::make::record([
                (
                    "features",
                    rt::make::record([("liga", {
                        let l4 = {
                            let l3 = p2.clone();
                            f.get(&l3, "n")?
                        };
                        let l5 = rt::Value::Real(3.0_f64);
                        f.bin(rt::BinaryOp::Sub, &l4, &l5)?
                    })]),
                ),
                (
                    "variableAxes",
                    rt::make::record([("wght", {
                        let l7 = {
                            let l6 = p2.clone();
                            f.get(&l6, "n")?
                        };
                        let l8 = rt::Value::Real(100.0_f64);
                        f.bin(rt::BinaryOp::Mul, &l7, &l8)?
                    })]),
                ),
            ]),
        )]);
        f.call(&l1, "createObject", &[l2, l9], false)?
    };
    Ok(rt::Value::Undefined)
}
