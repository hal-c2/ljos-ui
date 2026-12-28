use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Values",
    content: [
        82, 102, 19, 170, 25, 215, 220, 177, 119, 64, 158, 26, 221, 51, 38, 25, 65, 32, 103, 147,
        27, 113, 123, 117, 247, 211, 227, 69, 244, 107, 73, 231,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Values:16:35
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l11 = rt::make::list([
            {
                let l1 = p0.clone();
                f.get(&l1, "at")?
            },
            {
                let l2 = p0.clone();
                f.get(&l2, "area")?
            },
            {
                let l3 = p0.clone();
                f.get(&l3, "turn")?
            },
            {
                let l4 = p0.clone();
                f.get(&l4, "tint")?
            },
            {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "face")?
                };
                f.get(&l6, "family")?
            },
            {
                let l8 = {
                    let l7 = p0.clone();
                    f.peek(&l7, "face")?
                };
                f.get(&l8, "pixelSize")?
            },
            {
                let l10 = {
                    let l9 = p0.clone();
                    f.peek(&l9, "face")?
                };
                f.get(&l10, "bold")?
            },
        ]);
        let l12 = rt::make::text(" ");
        f.call(&l11, "join", &[l12], true)?
    });
    Ok(rt::Value::Undefined)
}

// Values:20:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l3 = rt::make::record([
            (
                "at",
                rt::make::record([
                    ("x", rt::Value::Real(1.0_f64)),
                    ("y", rt::Value::Real(2.0_f64)),
                ]),
            ),
            (
                "area",
                rt::make::record([("width", rt::Value::Real(4.0_f64))]),
            ),
            ("turn", rt::make::record([("x", rt::Value::Real(1.0_f64))])),
            ("tint", rt::make::record([("r", rt::Value::Real(1.0_f64))])),
            (
                "face",
                rt::make::record([
                    ("family", rt::make::text("given")),
                    ("pixelSize", rt::Value::Real(7.0_f64)),
                    ("bold", rt::Value::Bool(true)),
                ]),
            ),
        ]);
        f.call(&l1, "createObject", &[l2, l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Values:21:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l3 = rt::make::record([
            (
                "at",
                rt::make::record([
                    ("x", rt::Value::Real(1.0_f64)),
                    ("y", rt::Value::Real(2.0_f64)),
                ]),
            ),
            (
                "area",
                rt::make::record([("width", rt::Value::Real(4.0_f64))]),
            ),
            ("turn", rt::make::record([("x", rt::Value::Real(1.0_f64))])),
            ("tint", rt::make::record([("r", rt::Value::Real(1.0_f64))])),
            (
                "face",
                rt::make::record([
                    ("family", rt::make::text("given")),
                    ("pixelSize", rt::Value::Real(7.0_f64)),
                    ("bold", rt::Value::Bool(true)),
                ]),
            ),
        ]);
        let l4 = rt::Value::Real(1.0_f64);
        f.call(&l1, "incubateObject", &[l2, l3, l4], false)?
    };
    Ok(rt::Value::Undefined)
}
