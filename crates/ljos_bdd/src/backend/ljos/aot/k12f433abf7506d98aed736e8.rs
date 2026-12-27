use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Switch",
    content: [
        18, 244, 51, 171, 247, 80, 109, 152, 174, 215, 54, 232, 186, 133, 254, 184, 196, 173, 53,
        64, 105, 10, 188, 41, 100, 246, 119, 217, 244, 205, 213, 168,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "label",
            kind: rt::Kind::String,
            write: false,
        },
        rt::PropSite {
            name: "on",
            kind: rt::Kind::Bool,
            write: false,
        },
    ],
    signals: &["toggled"],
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
    scripts: &["logic/glyphs.ts"],
};

// Switch:14:26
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

// Switch:23:35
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

// Switch:26:16
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Switch:27:15
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "tint")?
    });
    Ok(rt::Value::Undefined)
}

// Switch:28:16
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "glyph")?
    });
    Ok(rt::Value::Undefined)
}

// Switch:30:15
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::String(f.str(o0, p0)?));
}

// Switch:31:17
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// Switch:32:18
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// Switch:33:20
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let s0 = f.signal(o0, 0)?;
    let _ = { f.emit(o0, s0, &[])? };
    Ok(rt::Value::Undefined)
}

// Switch:38:35
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Switch:39:22
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// Switch:41:15
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::String(f.str(o0, p0)?));
}

// Switch:42:16
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "on")?
        }) {
            {
                let l3 = {
                    let l2 = p0.clone();
                    f.peek(&l2, "theme")?
                };
                f.get(&l3, "text")?
            }
        } else {
            {
                let l5 = {
                    let l4 = p0.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "muted")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    's2: {
        let l4 = l1.clone();
        let l5: usize = 'p3: {
            if f.eq(&l4, &rt::make::text(""), true)? {
                break 'p3 0;
            }
            if f.eq(&l4, &rt::make::text("heart"), true)? {
                break 'p3 1;
            }
            if f.eq(&l4, &rt::make::text("run"), true)? {
                break 'p3 2;
            }
            if f.eq(&l4, &rt::make::text("timer"), true)? {
                break 'p3 3;
            }
            if f.eq(&l4, &rt::make::text("stopwatch"), true)? {
                break 'p3 4;
            }
            if f.eq(&l4, &rt::make::text("music"), true)? {
                break 'p3 5;
            }
            if f.eq(&l4, &rt::make::text("bell"), true)? {
                break 'p3 6;
            }
            if f.eq(&l4, &rt::make::text("gear"), true)? {
                break 'p3 7;
            }
            if f.eq(&l4, &rt::make::text("moon"), true)? {
                break 'p3 8;
            }
            if f.eq(&l4, &rt::make::text("sun"), true)? {
                break 'p3 9;
            }
            if f.eq(&l4, &rt::make::text("spark"), true)? {
                break 'p3 10;
            }
            if f.eq(&l4, &rt::make::text("play"), true)? {
                break 'p3 11;
            }
            if f.eq(&l4, &rt::make::text("pause"), true)? {
                break 'p3 12;
            }
            if f.eq(&l4, &rt::make::text("prev"), true)? {
                break 'p3 13;
            }
            if f.eq(&l4, &rt::make::text("next"), true)? {
                break 'p3 14;
            }
            if f.eq(&l4, &rt::make::text("check"), true)? {
                break 'p3 15;
            }
            if f.eq(&l4, &rt::make::text("close"), true)? {
                break 'p3 16;
            }
            if f.eq(&l4, &rt::make::text("plus"), true)? {
                break 'p3 17;
            }
            if f.eq(&l4, &rt::make::text("minus"), true)? {
                break 'p3 18;
            }
            if f.eq(&l4, &rt::make::text("bolt"), true)? {
                break 'p3 19;
            }
            if f.eq(&l4, &rt::make::text("flag"), true)? {
                break 'p3 20;
            }
            if f.eq(&l4, &rt::make::text("message"), true)? {
                break 'p3 21;
            }
            if f.eq(&l4, &rt::make::text("calendar"), true)? {
                break 'p3 22;
            }
            if f.eq(&l4, &rt::make::text("volume"), true)? {
                break 'p3 23;
            }
            if f.eq(&l4, &rt::make::text("back"), true)? {
                break 'p3 24;
            }
            usize::MAX
        };
        if l5 == 0 {
            return Ok(rt::make::text(""));
        }
        if l5 <= 1 {
            return Ok(rt::make::text(
                "M 12 20 C 6 16 3 13 3 9 C 3 6 5 4 7.5 4 C 9.5 4 11 5.2 12 7 C 13 5.2 14.5 4 16.5 4 C 19 4 21 6 21 9 C 21 13 18 16 12 20 Z",
            ));
        }
        if l5 <= 2 {
            return Ok(rt::make::text(
                "M 14 3.5 A 1.6 1.6 0 1 1 14 6.7 A 1.6 1.6 0 1 1 14 3.5 M 6 21 L 9.5 15 L 13 17 L 14 12 M 9 10 L 12.5 8.5 L 15 11 L 19 12 M 14 12 L 11 11 M 13 17 L 16 21",
            ));
        }
        if l5 <= 3 {
            return Ok(rt::make::text(
                "M 12 7 A 7 7 0 1 1 12 21 A 7 7 0 1 1 12 7 M 12 14 L 15 11 M 10 2.5 L 14 2.5 M 12 2.5 L 12 7",
            ));
        }
        if l5 <= 4 {
            return Ok(rt::make::text(
                "M 12 6 A 7.5 7.5 0 1 1 12 21 A 7.5 7.5 0 1 1 12 6 M 12 13.5 L 12 9.5 M 12 3 L 12 6 M 18 6 L 19.5 7.5",
            ));
        }
        if l5 <= 5 {
            return Ok(rt::make::text(
                "M 9 18 A 3 3 0 1 1 9 17.9 M 12 18 L 12 4 L 20 2 L 20 15 A 3 3 0 1 1 20 14.9",
            ));
        }
        if l5 <= 6 {
            return Ok(rt::make::text(
                "M 6 17 L 6 11 A 6 6 0 0 1 18 11 L 18 17 L 20 19 L 4 19 Z M 10 21.5 L 14 21.5",
            ));
        }
        if l5 <= 7 {
            return Ok(rt::make::text(
                "M 12 8 A 4 4 0 1 1 12 16 A 4 4 0 1 1 12 8 M 12 2 L 12 5 M 12 19 L 12 22 M 2 12 L 5 12 M 19 12 L 22 12 M 5 5 L 7 7 M 17 17 L 19 19 M 5 19 L 7 17 M 17 7 L 19 5",
            ));
        }
        if l5 <= 8 {
            return Ok(rt::make::text(
                "M 20 14.5 A 8.5 8.5 0 1 1 9.5 4 A 7 7 0 0 0 20 14.5 Z",
            ));
        }
        if l5 <= 9 {
            return Ok(rt::make::text(
                "M 12 8 A 4 4 0 1 1 12 16 A 4 4 0 1 1 12 8 M 12 2 L 12 4 M 12 20 L 12 22 M 2 12 L 4 12 M 20 12 L 22 12 M 4.9 4.9 L 6.3 6.3 M 17.7 17.7 L 19.1 19.1 M 4.9 19.1 L 6.3 17.7 M 17.7 6.3 L 19.1 4.9",
            ));
        }
        if l5 <= 10 {
            return Ok(rt::make::text(
                "M 12 2 L 14 10 L 22 12 L 14 14 L 12 22 L 10 14 L 2 12 L 10 10 Z",
            ));
        }
        if l5 <= 11 {
            return Ok(rt::make::text("M 7 4 L 20 12 L 7 20 Z"));
        }
        if l5 <= 12 {
            return Ok(rt::make::text("M 7 4 L 7 20 M 17 4 L 17 20"));
        }
        if l5 <= 13 {
            return Ok(rt::make::text("M 5 4 L 5 20 M 19 4 L 8 12 L 19 20 Z"));
        }
        if l5 <= 14 {
            return Ok(rt::make::text("M 19 4 L 19 20 M 5 4 L 16 12 L 5 20 Z"));
        }
        if l5 <= 15 {
            return Ok(rt::make::text("M 4 12.5 L 9.5 18 L 20 6"));
        }
        if l5 <= 16 {
            return Ok(rt::make::text("M 5 5 L 19 19 M 19 5 L 5 19"));
        }
        if l5 <= 17 {
            return Ok(rt::make::text("M 12 4 L 12 20 M 4 12 L 20 12"));
        }
        if l5 <= 18 {
            return Ok(rt::make::text("M 4 12 L 20 12"));
        }
        if l5 <= 19 {
            return Ok(rt::make::text(
                "M 13 2 L 5 13 L 11 13 L 10 22 L 19 10 L 13 10 Z",
            ));
        }
        if l5 <= 20 {
            return Ok(rt::make::text(
                "M 5 22 L 5 3 M 5 4 L 18 4 L 15 8.5 L 18 13 L 5 13",
            ));
        }
        if l5 <= 21 {
            return Ok(rt::make::text(
                "M 3 5 L 21 5 L 21 17 L 9 17 L 4 21 L 4 17 L 3 17 Z",
            ));
        }
        if l5 <= 22 {
            return Ok(rt::make::text(
                "M 3 5 L 21 5 L 21 21 L 3 21 Z M 3 10 L 21 10 M 8 2.5 L 8 7 M 16 2.5 L 16 7",
            ));
        }
        if l5 <= 23 {
            return Ok(rt::make::text(
                "M 3 9 L 7 9 L 12 4 L 12 20 L 7 15 L 3 15 Z M 16 8.5 C 17.5 10 17.5 14 16 15.5 M 19 5.5 C 22 9 22 15 19 18.5",
            ));
        }
        if l5 <= 24 {
            return Ok(rt::make::text("M 10 5 L 3 12 L 10 19 M 3 12 L 21 12"));
        }
    }
    Ok(rt::Value::Undefined)
}
