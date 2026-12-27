use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "NoteList",
    content: [
        91, 180, 24, 188, 194, 176, 221, 173, 109, 168, 117, 187, 70, 248, 150, 152, 139, 148, 251,
        170, 106, 58, 156, 98, 115, 77, 242, 16, 236, 39, 176, 208,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "scroll",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "listTop",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "shownScroll",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "width",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "chosen",
            kind: rt::Kind::Bool,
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
        Some(e26),
        Some(e27),
        Some(e28),
        Some(e29),
        Some(e30),
        Some(e31),
        Some(e32),
        Some(e33),
        Some(e34),
        Some(e35),
        Some(e36),
        Some(e37),
        Some(e38),
        Some(e39),
        Some(e40),
        Some(e41),
        Some(e42),
        Some(e43),
        Some(e44),
        Some(e45),
        Some(e46),
        Some(e47),
        Some(e48),
    ],
    scripts: &["logic/notes.ts"],
};

// NoteList:13:37
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(92.0_f64)
        } else {
            rt::Value::Real(64.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:15:36
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l10 = {
            let l1 = rt::Value::Real(0.0_f64);
            let l6 = {
                let l4 = {
                    let l3 = {
                        let l2 = p0.clone();
                        f.peek(&l2, "watch")?
                    };
                    f.get(&l3, "choice")?
                };
                let l5 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Sub, &l4, &l5)?
            };
            f.builtin(rt::Builtin::MathMax, &[l1, l6])?
        };
        let l11 = {
            let l8 = {
                let l7 = p0.clone();
                f.get(&l7, "rowHeight")?
            };
            let l9 = rt::Value::Real(8.0_f64);
            f.bin(rt::BinaryOp::Add, &l8, &l9)?
        };
        f.bin(rt::BinaryOp::Mul, &l10, &l11)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:16:32
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// NoteList:19:23
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "moveSmall")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:25:16
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:26:12
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(48.0_f64)
        } else {
            rt::Value::Real(22.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:27:15
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "unread")?
            };
            let l4 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::Gt, &l3, &l4)?
        }) {
            {
                let l5 = rt::make::text("{0} NEW");
                let l6 = rt::make::text("");
                let l7 = rt::make::text("{0} NEW");
                let l8 = rt::make::text("0");
                let l11 = {
                    let l10 = {
                        let l9 = p0.clone();
                        f.peek(&l9, "watch")?
                    };
                    f.get(&l10, "unread")?
                };
                f.builtin(rt::Builtin::Message, &[l5, l6, l7, l8, l11])?
            }
        } else {
            {
                let l12 = rt::make::text("NOTIFICATIONS");
                let l13 = rt::make::text("");
                let l14 = rt::make::text("NOTIFICATIONS");
                let l15 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l12, l13, l14, l15])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:32:12
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "inset")?
        };
        let l3 = rt::Value::Real(8.0_f64);
        f.bin(rt::BinaryOp::Sub, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:33:12
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// NoteList:34:16
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l7 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l8 = {
            let l5 = rt::Value::Real(2.0_f64);
            let l6 = {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "inset")?
                };
                let l4 = rt::Value::Real(8.0_f64);
                f.bin(rt::BinaryOp::Sub, &l3, &l4)?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        f.bin(rt::BinaryOp::Sub, &l7, &l8)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:35:17
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l6 = {
            let l3 = {
                let l1 = p0.clone();
                f.get(&l1, "height")?
            };
            let l4 = {
                let l2 = p0.clone();
                f.get(&l2, "listTop")?
            };
            f.bin(rt::BinaryOp::Sub, &l3, &l4)?
        };
        let l7 = if rt::make::truthy(&{
            let l5 = p0.clone();
            f.get(&l5, "round")?
        }) {
            rt::Value::Real(110.0_f64)
        } else {
            rt::Value::Real(96.0_f64)
        };
        f.bin(rt::BinaryOp::Sub, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:39:16
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real((-f.num(o0, p0)?)));
}

// NoteList:40:20
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 4)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// NoteList:43:24
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "inbox")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:48:52
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l4 = {
            let l1 = p0.clone();
            f.get(&l1, "index")?
        };
        let l5 = {
            let l3 = {
                let l2 = p1.clone();
                f.peek(&l2, "watch")?
            };
            f.get(&l3, "choice")?
        };
        f.bin(rt::BinaryOp::StrictEq, &l4, &l5)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:49:28
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "width")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:50:29
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "rowHeight")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:53:38
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::make::text("Open the message from {0}");
        let l2 = rt::make::text("");
        let l3 = rt::make::text("Open the message from {0}");
        let l4 = rt::make::text("0");
        let l7 = {
            let l6 = {
                let l5 = p0.clone();
                f.peek(&l5, "modelData")?
            };
            f.get(&l6, "from")?
        };
        f.builtin(rt::Builtin::Message, &[l1, l2, l3, l4, l7])?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:54:45
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l7 = {
            let l6 = {
                let l5 = p1.clone();
                f.peek(&l5, "modelData")?
            };
            f.get(&l6, "kind")?
        };
        let l4 = f.call(&l1, "noteTitle", &[l7], true)?;
        f.still(l3)?;
        l4
    });
    Ok(rt::Value::Undefined)
}

// NoteList:55:47
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l7 = {
            let l6 = {
                let l5 = p1.clone();
                f.peek(&l5, "modelData")?
            };
            f.get(&l6, "id")?
        };
        let l4 = f.call(&l1, "open", &[l7], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// NoteList:57:28
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "pressed")?
        }) {
            {
                let l2 = p1.clone();
                f.get(&l2, "pressScale")?
            }
        } else {
            rt::Value::Real(1.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:61:39
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:63:31
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "chosen")?
        }) {
            {
                let l3 = {
                    let l2 = p1.clone();
                    f.peek(&l2, "theme")?
                };
                f.get(&l3, "selected")?
            }
        } else {
            {
                let l5 = {
                    let l4 = p1.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "surface")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:64:39
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "chosen")?
        }) {
            {
                let l3 = {
                    let l2 = p1.clone();
                    f.peek(&l2, "theme")?
                };
                f.get(&l3, "cyan")?
            }
        } else {
            {
                let l5 = {
                    let l4 = p1.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "line")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:65:39
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(1, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        2.0_f64
    } else {
        1.0_f64
    }));
}

// NoteList:69:49
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "verticalCenter")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:72:32
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "modelData")?
        };
        f.get(&l2, "glyph")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:73:32
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "modelData")?
                };
                f.get(&l2, "kind")?
            };
            let l4 = rt::make::text("battery");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l6 = {
                    let l5 = p1.clone();
                    f.peek(&l5, "theme")?
                };
                f.get(&l6, "amber")?
            }
        } else {
            {
                let l8 = {
                    let l7 = p1.clone();
                    f.peek(&l7, "theme")?
                };
                f.get(&l8, "cyan")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// NoteList:79:31
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "modelData")?
        };
        f.get(&l2, "from")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:80:32
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:85:40
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "right")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:87:43
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "baseline")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:88:31
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l7 = {
            let l6 = {
                let l5 = p1.clone();
                f.peek(&l5, "modelData")?
            };
            f.get(&l6, "minutesAgo")?
        };
        let l4 = f.call(&l1, "ago", &[l7], true)?;
        f.still(l3)?;
        l4
    });
    Ok(rt::Value::Undefined)
}

// NoteList:89:32
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:94:38
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:96:32
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(1, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(((f.num(o0, p0)? - 56.0_f64) - 18.0_f64)));
}

// NoteList:97:31
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l7 = {
            let l6 = {
                let l5 = p1.clone();
                f.peek(&l5, "modelData")?
            };
            f.get(&l6, "kind")?
        };
        let l4 = f.call(&l1, "noteTitle", &[l7], true)?;
        f.still(l3)?;
        l4
    });
    Ok(rt::Value::Undefined)
}

// NoteList:98:32
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:104:35
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let _ = {
        let (l3, l5) = {
            let l4 = p0.clone();
            f.look(&l4, "watch")?
        };
        let l9 = {
            let l8 = {
                let l7 = p1.clone();
                f.peek(&l7, "modelData")?
            };
            f.get(&l8, "id")?
        };
        let l6 = f.call(&l3, "open", &[l9], false)?;
        f.still(l5)?;
        l6
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// NoteList:112:27
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:114:18
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "unread")?
        };
        let l4 = rt::Value::Real(0.0_f64);
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:120:20
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "green")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:125:20
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:131:35
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:132:25
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:133:31
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// NoteList:134:18
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "unread")?
        };
        let l4 = rt::Value::Real(0.0_f64);
        f.bin(rt::BinaryOp::Gt, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:135:16
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// NoteList:138:20
fn e48(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "clearAll", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = rt::make::list([]);
    'l3: for l5 in f.items(&s0_c0(f)?)? {
        f.tick()?;
        let mut l6 = l5;
        'b4: {
            if rt::make::truthy(&{
                let l10 = {
                    let l7 = l1.clone();
                    let l9 = {
                        let l8 = l6.clone();
                        f.script().get(&l8, "id")?
                    };
                    f.script().call(&l7, "indexOf", &[l9], true)?
                };
                let l11 = rt::Value::Real(0.0_f64);
                f.bin(rt::BinaryOp::Lt, &l10, &l11)?
            }) {
                let _ = {
                    let l12 = l6.clone();
                    rt::make::push(&mut l2, l12)
                };
            } else {
            }
        }
    }
    return Ok(l2.clone());
    Ok(rt::Value::Undefined)
}

fn s0_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l13 = 'l2: {
        let l12 = s0_c0(f)?;
        let mut l4 = rt::make::list([]);
        for (l5, l6) in f.items(&l12)?.into_iter().enumerate() {
            f.tick()?;
            let mut l8 = l6.clone();
            let l7 = {
                let l10 = {
                    let l9 = l8.clone();
                    f.script().get(&l9, "id")?
                };
                let l11 = l1.clone();
                f.bin(rt::BinaryOp::StrictEq, &l10, &l11)?
            };
            if rt::make::truthy(&l7) {
                rt::make::push(&mut l4, l6);
            }
        }
        l4
    };
    return Ok({
        let l16 = {
            let l14 = l13.clone();
            let l15 = rt::Value::Real(0.0_f64);
            f.script().index(&l14, &l15)?
        };
        if rt::make::nullish(&l16) {
            s0_c1(f)?
        } else {
            l16
        }
    });
    Ok(rt::Value::Undefined)
}

fn s0_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([
        rt::make::record([
            ("id", rt::Value::Real(1.0_f64)),
            ("kind", rt::make::text("message")),
            ("from", rt::make::text("Ásta")),
            ("glyph", rt::make::text("message")),
            ("minutesAgo", rt::Value::Real(2.0_f64)),
        ]),
        rt::make::record([
            ("id", rt::Value::Real(2.0_f64)),
            ("kind", rt::make::text("calendar")),
            ("from", rt::make::text("Calendar")),
            ("glyph", rt::make::text("calendar")),
            ("minutesAgo", rt::Value::Real(9.0_f64)),
        ]),
        rt::make::record([
            ("id", rt::Value::Real(3.0_f64)),
            ("kind", rt::make::text("coach")),
            ("from", rt::make::text("Coach")),
            ("glyph", rt::make::text("run")),
            ("minutesAgo", rt::Value::Real(34.0_f64)),
        ]),
        rt::make::record([
            ("id", rt::Value::Real(4.0_f64)),
            ("kind", rt::make::text("battery")),
            ("from", rt::make::text("Watch")),
            ("glyph", rt::make::text("bolt")),
            ("minutesAgo", rt::Value::Real(61.0_f64)),
        ]),
    ]))
}

fn s0_c1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::record([
        ("id", rt::Value::Real(0.0_f64)),
        ("kind", rt::make::text("message")),
        ("from", rt::make::text("")),
        ("glyph", rt::make::text("")),
        ("minutesAgo", rt::Value::Real(0.0_f64)),
    ]))
}
