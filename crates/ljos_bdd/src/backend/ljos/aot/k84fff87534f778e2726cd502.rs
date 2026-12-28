use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Neon",
    content: [
        132, 255, 248, 117, 52, 247, 120, 226, 114, 108, 213, 2, 232, 214, 251, 197, 31, 252, 148,
        141, 250, 58, 243, 141, 222, 11, 80, 174, 186, 44, 238, 57,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "spread",
        kind: rt::Kind::Number,
        write: false,
    }],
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
    ],
    scripts: &[],
};

// Neon:10:26
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "cyan")?
    });
    Ok(rt::Value::Undefined)
}

// Neon:17:23
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Neon:20:18
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::Value::Bool(!rt::make::truthy(&{
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "bloom")?
    })));
    Ok(rt::Value::Undefined)
}

// Neon:24:23
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Neon:25:17
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Neon:26:18
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "bloom")?
    });
    Ok(rt::Value::Undefined)
}

// Neon:28:22
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "tint")?
    });
    Ok(rt::Value::Undefined)
}

// Neon:29:24
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "glow")?
    });
    Ok(rt::Value::Undefined)
}

// Neon:30:21
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}
