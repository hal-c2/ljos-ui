use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "NoteDetail",
    content: [
        48, 253, 19, 251, 19, 96, 81, 52, 136, 216, 206, 104, 170, 179, 161, 112, 212, 107, 215,
        156, 197, 62, 237, 254, 111, 118, 181, 174, 170, 181, 106, 99,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "wide",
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
        Some(e9),
        Some(e10),
        Some(e11),
        Some(e12),
        Some(e13),
        Some(e14),
        Some(e15),
        Some(e16),
        Some(e17),
        Some(e18),
        Some(e19),
        Some(e20),
        Some(e21),
        Some(e22),
        Some(e23),
        Some(e24),
        Some(e25),
    ],
    scripts: &[],
};

// NoteDetail:9:34
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l5 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l6 = {
            let l3 = rt::Value::Real(2.0_f64);
            let l4 = {
                let l2 = p0.clone();
                f.get(&l2, "inset")?
            };
            f.bin(rt::BinaryOp::Mul, &l3, &l4)?
        };
        f.bin(rt::BinaryOp::Sub, &l5, &l6)?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:13:35
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "horizontalCenter")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:14:12
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(48.0_f64)
        } else {
            rt::Value::Real(30.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteDetail:17:16
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.peek(&l2, "note")?
        };
        f.get(&l3, "glyph")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:18:16
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteDetail:22:35
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "horizontalCenter")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:23:22
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:25:15
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l16 = {
            let l6 = {
                let l4 = rt::make::text("");
                let l5 = {
                    let l3 = {
                        let l2 = {
                            let l1 = p0.clone();
                            f.peek(&l1, "watch")?
                        };
                        f.peek(&l2, "note")?
                    };
                    f.get(&l3, "from")?
                };
                f.bin(rt::BinaryOp::Add, &l4, &l5)?
            };
            let l7 = rt::make::text(" · ");
            f.bin(rt::BinaryOp::Add, &l6, &l7)?
        };
        let l17 = {
            let (l8, l10) = {
                let l9 = p0.clone();
                f.look(&l9, "watch")?
            };
            let l15 = {
                let l14 = {
                    let l13 = {
                        let l12 = p0.clone();
                        f.peek(&l12, "watch")?
                    };
                    f.peek(&l13, "note")?
                };
                f.get(&l14, "minutesAgo")?
            };
            let l11 = f.call(&l8, "ago", &[l15], true)?;
            f.still(l10)?;
            l11
        };
        f.bin(rt::BinaryOp::Add, &l16, &l17)?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:26:16
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "muted")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:31:12
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:32:22
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:34:16
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// NoteDetail:35:15
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = rt::make::text("");
        let l10 = {
            let (l1, l3) = {
                let l2 = p0.clone();
                f.look(&l2, "watch")?
            };
            let l8 = {
                let l7 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.peek(&l5, "watch")?
                    };
                    f.peek(&l6, "note")?
                };
                f.get(&l7, "kind")?
            };
            let l4 = f.call(&l1, "noteTitle", &[l8], true)?;
            f.still(l3)?;
            l4
        };
        f.bin(rt::BinaryOp::Add, &l9, &l10)?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:36:16
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "text")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:43:12
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:44:22
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:46:16
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// NoteDetail:47:15
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = rt::make::text("");
        let l10 = {
            let (l1, l3) = {
                let l2 = p0.clone();
                f.look(&l2, "watch")?
            };
            let l8 = {
                let l7 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.peek(&l5, "watch")?
                    };
                    f.peek(&l6, "note")?
                };
                f.get(&l7, "kind")?
            };
            let l4 = f.call(&l1, "noteBody", &[l8], true)?;
            f.still(l3)?;
            l4
        };
        f.bin(rt::BinaryOp::Add, &l9, &l10)?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:48:16
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "muted")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:56:35
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "horizontalCenter")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:57:25
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:58:31
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(40.0_f64)
        } else {
            rt::Value::Real(28.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteDetail:61:20
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:64:24
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "back", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// NoteDetail:67:20
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// NoteDetail:71:24
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l8 = {
            let l7 = {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "watch")?
                };
                f.peek(&l6, "note")?
            };
            f.get(&l7, "id")?
        };
        let l4 = f.call(&l1, "dismiss", &[l8], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}
