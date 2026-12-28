use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Animated",
    content: [
        211, 228, 183, 72, 114, 208, 125, 208, 142, 174, 53, 100, 145, 115, 223, 216, 17, 93, 62,
        238, 168, 189, 120, 29, 73, 180, 138, 96, 144, 170, 64, 182,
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
        Some(e4),
        Some(e5),
        Some(e6),
        Some(e7),
        Some(e8),
        Some(e9),
        Some(e10),
        Some(e11),
        Some(e12),
    ],
    scripts: &[],
};

// Animated:7:28
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(9.0_f64);
        let l2 = rt::Value::Real(9.0_f64);
        f.builtin(rt::Builtin::QtPoint, &[l1, l2])?
    });
    Ok(rt::Value::Undefined)
}

// Animated:8:29
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(9.0_f64);
        let l2 = rt::Value::Real(9.0_f64);
        f.builtin(rt::Builtin::QtSize, &[l1, l2])?
    });
    Ok(rt::Value::Undefined)
}

// Animated:10:29
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(9.0_f64);
        let l2 = rt::Value::Real(9.0_f64);
        f.builtin(rt::Builtin::QtPoint, &[l1, l2])?
    });
    Ok(rt::Value::Undefined)
}

// Animated:11:41
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Animated:11:70
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([("x", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Animated:12:41
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Animated:12:72
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([("width", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Animated:13:41
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Animated:13:69
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([("g", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Animated:14:44
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Animated:14:71
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::make::record([("x", {
        let l1 = p0.clone();
        f.get(&l1, "n")?
    })]));
    Ok(rt::Value::Undefined)
}

// Animated:15:9
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let p3 = f.param(3)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "start", &[], false)?
    };
    let _ = {
        let l2 = p1.clone();
        f.call(&l2, "start", &[], false)?
    };
    let _ = {
        let l3 = p2.clone();
        f.call(&l3, "start", &[], false)?
    };
    let _ = {
        let l4 = p3.clone();
        f.call(&l4, "start", &[], false)?
    };
    Ok(rt::Value::Undefined)
}

// Animated:16:9
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l7 = p0.clone();
        let l8 = {
            let l5 = rt::make::list([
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
                    f.get(&l3, "c")?
                },
                {
                    let l4 = p0.clone();
                    f.get(&l4, "end")?
                },
            ]);
            let l6 = rt::make::text(" ");
            f.call(&l5, "join", &[l6], true)?
        };
        f.put(&l7, "seen", l8.clone())?;
        l8
    };
    Ok(rt::Value::Undefined)
}
