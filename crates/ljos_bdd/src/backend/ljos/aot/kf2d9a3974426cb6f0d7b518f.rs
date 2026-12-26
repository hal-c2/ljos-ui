use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        242, 217, 163, 151, 68, 38, 203, 111, 13, 123, 81, 143, 18, 208, 217, 229, 250, 48, 171,
        108, 201, 128, 133, 96, 242, 241, 210, 211, 144, 230, 232, 227,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "reading",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "second",
            kind: rt::Kind::Number,
            write: false,
        },
    ],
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

// Main:6:42
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        f.clock_now(0.0_f64)?
    } else {
        0.0_f64
    }));
}

// Main:7:42
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        f.clock_now(1.0_f64)?
    } else {
        0.0_f64
    }));
}

// Main:8:39
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).year));
}

// Main:9:40
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).month));
}

// Main:10:38
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).day));
}

// Main:11:42
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(
        f.local(f.instant(f.num(o0, p0)?)?).day_of_week,
    ));
}

// Main:12:40
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).hours));
}

// Main:13:42
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).minutes));
}

// Main:14:42
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).seconds));
}
