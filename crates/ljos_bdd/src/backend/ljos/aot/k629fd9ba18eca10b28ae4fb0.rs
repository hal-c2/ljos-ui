use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Base",
    content: [
        98, 159, 217, 186, 24, 236, 161, 11, 40, 174, 79, 176, 102, 196, 84, 118, 66, 187, 201, 23,
        224, 229, 129, 171, 180, 186, 161, 212, 80, 211, 231, 65,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "p",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "on",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "named",
            kind: rt::Kind::String,
            write: false,
        },
        rt::PropSite {
            name: "bare",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "byId",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "off",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "called",
            kind: rt::Kind::String,
            write: false,
        },
        rt::PropSite {
            name: "row",
            kind: rt::Kind::String,
            write: true,
        },
        rt::PropSite {
            name: "seen",
            kind: rt::Kind::String,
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
    ],
    scripts: &[],
};

// Base:8:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l5 = {
            let l3 = {
                let l2 = l1.clone();
                f.builtin(rt::Builtin::Number, &[l2])?
            };
            let l4 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::BitOr, &l3, &l4)?
        };
        l1 = l5.clone();
        l5
    };
    let _ = {
        let l7 = p0.clone();
        let l8 = l1.clone();
        f.put(&l7, "p", l8.clone())?;
        l8
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = rt::Value::Bool(!rt::make::truthy(&{
            let l10 = p0.clone();
            f.get(&l10, "on")?
        }));
        f.put(&l11, "on", l12.clone())?;
        l12
    };
    let _ = {
        let l14 = p0.clone();
        let l15 = rt::make::text("written");
        f.put(&l14, "named", l15.clone())?;
        l15
    };
    Ok(rt::Value::Undefined)
}

// Base:13:34
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.own_object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Base:14:34
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Base:15:34
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.own_object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Bool(!(f.bool(o0, p0)?)));
}

// Base:16:39
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.own_object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::String(f.str(o0, p0)?));
}

// Base:17:37
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(1, 0)?;
    let p0 = f.prop(o0, 3)?;
    let p1 = f.prop(o0, 4)?;
    let p2 = f.prop(o0, 5)?;
    let p3 = f.prop(o0, 6)?;
    return Ok(rt::Value::String(rt::js::concat(
        &(rt::js::concat(
            &(rt::js::concat(
                &(rt::js::concat(
                    &(rt::js::concat(
                        &(rt::js::concat(
                            &rt::js::number_text(f.num(o0, p0)?),
                            &(rt::Atom::from(" ")),
                        )),
                        &rt::js::number_text(f.num(o0, p1)?),
                    )),
                    &(rt::Atom::from(" ")),
                )),
                &rt::Atom::from(if f.bool(o0, p2)? { "true" } else { "false" }),
            )),
            &(rt::Atom::from(" ")),
        )),
        &(f.str(o0, p3)?),
    )));
}

// Base:18:30
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let o1 = f.object(1, 0)?;
    let p0 = f.prop(o0, 7)?;
    let p1 = f.prop(o1, 8)?;
    let _ = {
        let l1 = f.str(o1, p1)?;
        f.set(o0, p0, rt::Value::String(l1.clone()))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}
