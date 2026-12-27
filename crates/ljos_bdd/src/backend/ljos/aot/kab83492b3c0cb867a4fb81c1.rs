use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        171, 131, 73, 43, 60, 12, 184, 103, 164, 251, 129, 193, 50, 111, 246, 111, 109, 110, 86,
        95, 210, 190, 38, 217, 155, 43, 94, 86, 107, 126, 111, 229,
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
        Some(e3),
        None, // method call: .push()
        None, // method call: .push()
        Some(e6),
        Some(e7),
    ],
    scripts: &[],
};

// Main:14:66
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "answer", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}

// Main:16:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l3 = rt::make::record([
            ("n", rt::Value::Real(5.0_f64)),
            (
                "extra",
                rt::make::record([(
                    "deep",
                    rt::make::list([rt::Value::Real(1.0_f64), rt::Value::Real(2.0_f64)]),
                )]),
            ),
        ]);
        f.call(&l1, "createObject", &[l2, l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:17:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l3 = rt::make::record([("n", rt::Value::Real(6.0_f64))]);
        let l4 = rt::Value::Real(1.0_f64);
        f.call(&l1, "incubateObject", &[l2, l3, l4], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:18:9
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::text("Box.qml");
        let l3 = rt::make::record([("n", rt::Value::Real(7.0_f64))]);
        f.call(&l1, "setSource", &[l2, l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:21:9
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = p1.clone();
        let l3 = rt::make::record([("n", rt::Value::Real(11.0_f64))]);
        let l4 = rt::Value::Real(0.0_f64);
        f.call(&l1, "replace", &[l2, l3, l4], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:22:9
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::record([
            (
                "list",
                rt::make::list([rt::Value::Real(1.0_f64), rt::Value::Real(2.0_f64)]),
            ),
            (
                "rec",
                rt::make::record([("a", rt::make::list([rt::Value::Real(3.0_f64)]))]),
            ),
            (
                "recs",
                rt::make::list([rt::make::record([("n", rt::Value::Real(1.0_f64))])]),
            ),
        ]);
        f.call(&l1, "sendMessage", &[l2], false)?
    };
    Ok(rt::Value::Undefined)
}
