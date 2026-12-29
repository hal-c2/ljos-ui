use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Base",
    content: [
        53, 88, 156, 210, 172, 197, 71, 220, 122, 228, 34, 190, 14, 213, 65, 74, 230, 204, 23, 64,
        153, 155, 199, 92, 47, 233, 44, 236, 145, 246, 172, 240,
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
            name: "p",
            kind: rt::Kind::Number,
            write: true,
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
        rt::PropSite {
            name: "asked",
            kind: rt::Kind::Number,
            write: false,
        },
    ],
    signals: &[],
    methods: &[rt::MethodSite {
        name: "sum",
        expr: 2,
    }],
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
    ],
    scripts: &[],
};

// Base:6:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 2.0_f64)));
}

// Base:7:30
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Base:8:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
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
    return Ok({
        let l11 = {
            let l9 = {
                let l7 = p0.clone();
                f.get(&l7, "p")?
            };
            let l10 = {
                let l8 = p1.clone();
                f.get(&l8, "p")?
            };
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        let l12 = l1.clone();
        f.bin(rt::BinaryOp::Add, &l11, &l12)?
    });
    Ok(rt::Value::Undefined)
}

// Base:9:32
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    f.guard(o0, 0)?;
    return Ok(rt::Value::Real({
        let mut l1 = 100.0_f64;
        'r1: {
            let _ = {
                let l2 = rt::js::bit_or(l1, 0.0_f64);
                l1 = l2;
                l2
            };
            break 'r1 ((f.num(o0, p0)? + f.num(o0, p0)?) + l1);
            unreachable!()
        }
    }));
}

// Base:10:11
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
    Ok(rt::Value::Undefined)
}

// Base:11:11
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let _ = {
        let l1 = (f.num(o0, p0)? + 1.0_f64);
        f.set(o0, p1, rt::Value::Real(l1))?;
        l1
    };
    let _ = {
        let l2 = f.num(o0, p0)?;
        let l3 = l2 + 1.0;
        f.set(o0, p1, rt::Value::Real(l3))?;
        l2
    };
    Ok(rt::Value::Undefined)
}

// Base:17:34
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(rt::make::list([
        {
            let l1 = p0.clone();
            f.own(0).get(&l1, "p")?
        },
        {
            let l2 = p1.clone();
            f.get(&l2, "p")?
        },
    ]));
    Ok(rt::Value::Undefined)
}

// Base:18:37
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    return Ok({
        let l29 = {
            let l22 = {
                let l20 = {
                    let l13 = {
                        let l11 = {
                            let l7 = {
                                let l5 = {
                                    let l2 = {
                                        let l1 = p0.clone();
                                        f.own(0).get(&l1, "p")?
                                    };
                                    let l3 = rt::make::text(" ");
                                    f.bin(rt::BinaryOp::Add, &l2, &l3)?
                                };
                                let l6 = {
                                    let l4 = p1.clone();
                                    f.get(&l4, "p")?
                                };
                                f.bin(rt::BinaryOp::Add, &l5, &l6)?
                            };
                            let l8 = rt::make::text(" ");
                            f.bin(rt::BinaryOp::Add, &l7, &l8)?
                        };
                        let l12 = {
                            let l9 = p1.clone();
                            let l10 = rt::Value::Real(100.0_f64);
                            f.call(&l9, "sum", &[l10], true)?
                        };
                        f.bin(rt::BinaryOp::Add, &l11, &l12)?
                    };
                    let l14 = rt::make::text(" ");
                    f.bin(rt::BinaryOp::Add, &l13, &l14)?
                };
                let l21 = {
                    let (l15, l17) = {
                        let l16 = p2.clone();
                        f.look(&l16, "both")?
                    };
                    let l19 = rt::Value::Real(0.0_f64);
                    let l18 = f.index(&l15, &l19)?;
                    f.still(l17)?;
                    l18
                };
                f.bin(rt::BinaryOp::Add, &l20, &l21)?
            };
            let l23 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l22, &l23)?
        };
        let l30 = {
            let (l24, l26) = {
                let l25 = p2.clone();
                f.look(&l25, "both")?
            };
            let l28 = rt::Value::Real(1.0_f64);
            let l27 = f.index(&l24, &l28)?;
            f.still(l26)?;
            l27
        };
        f.bin(rt::BinaryOp::Add, &l29, &l30)?
    });
    Ok(rt::Value::Undefined)
}

// Base:19:30
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let o1 = f.object(1, 0)?;
    let p0 = f.prop(o0, 2)?;
    let p1 = f.prop(o1, 3)?;
    let _ = {
        let l1 = f.str(o1, p1)?;
        f.set(o0, p0, rt::Value::String(l1.clone()))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// Base:20:35
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Base:21:31
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l2 = p0.clone();
        let l3 = {
            let l1 = p1.clone();
            f.get(&l1, "asked")?
        };
        f.own(0).put(&l2, "p", l3.clone())?;
        l3
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}
