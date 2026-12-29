use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "WallClock",
    content: [
        124, 148, 132, 249, 167, 166, 127, 168, 87, 139, 104, 160, 3, 208, 57, 8, 87, 157, 93, 234,
        19, 71, 242, 211, 212, 129, 93, 60, 170, 1, 254, 8,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "shown",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "precise",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "held",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "held",
            kind: rt::Kind::Number,
            write: true,
        },
        rt::PropSite {
            name: "reading",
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

// WallClock:21:37
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let p2 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        f.clock_now(if f.bool(o0, p1)? { 0.0_f64 } else { 1.0_f64 })?
    } else {
        f.num(o0, p2)?
    }));
}

// WallClock:27:23
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    let p1 = f.prop(o0, 4)?;
    let _ = {
        let l1 = f.num(o0, p1)?;
        f.set(o0, p0, rt::Value::Real(l1))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// WallClock:28:28
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    let p1 = f.prop(o0, 4)?;
    let _ = {
        let l1 = f.num(o0, p1)?;
        f.set(o0, p0, rt::Value::Real(l1))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// WallClock:30:34
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).hours));
}

// WallClock:31:36
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).minutes));
}

// WallClock:32:36
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).seconds));
}

// WallClock:34:36
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(
        f.local(f.instant(f.num(o0, p0)?)?).day_of_week,
    ));
}

// WallClock:35:32
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).day));
}

// WallClock:36:34
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.local(f.instant(f.num(o0, p0)?)?).month));
}
