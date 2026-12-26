use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Pulse",
    content: [
        252, 238, 109, 140, 218, 191, 62, 195, 181, 36, 77, 39, 103, 132, 141, 174, 103, 92, 77,
        82, 204, 251, 15, 25, 98, 51, 200, 241, 137, 252, 234, 140,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "height",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "chartHeight",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "implicitHeight",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "beat",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "width",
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
    ],
    scripts: &["logic/health.ts"],
};

// Pulse:15:21
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 5)?;
    let o1 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o1, 1)?;
    return Ok(rt::Value::Real(
        ((f.num(o0, p0)? + 14.0_f64) + f.num(o1, p1)?),
    ));
}

// Pulse:21:36
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "samples")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:22:23
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    if rt::make::truthy(&{
        let l1 = p0.clone();
        f.get(&l1, "visible")?
    }) {
        let _ = {
            let l2 = p1.clone();
            f.call(&l2, "restart", &[], false)?
        };
        let _ = {
            let l3 = p2.clone();
            f.call(&l3, "restart", &[], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Pulse:31:21
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Pulse:38:21
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Pulse:47:17
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Pulse:57:35
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Pulse:58:16
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    return Ok({
        let l10 = {
            let l7 = {
                let l5 = {
                    let l2 = {
                        let l1 = p0.clone();
                        f.get(&l1, "width")?
                    };
                    let l3 = rt::Value::Real(12.0_f64);
                    f.bin(rt::BinaryOp::Add, &l2, &l3)?
                };
                let l6 = {
                    let l4 = p1.clone();
                    f.get(&l4, "implicitWidth")?
                };
                f.bin(rt::BinaryOp::Add, &l5, &l6)?
            };
            let l8 = rt::Value::Real(8.0_f64);
            f.bin(rt::BinaryOp::Add, &l7, &l8)?
        };
        let l11 = {
            let l9 = p2.clone();
            f.get(&l9, "implicitWidth")?
        };
        f.bin(rt::BinaryOp::Add, &l10, &l11)?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:59:17
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 8)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Pulse:64:37
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Pulse:65:20
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:66:19
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "magenta")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:68:20
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real((1.0_f64 + (f.num(o0, p0)? * 0.18_f64))));
}

// Pulse:70:31
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:72:24
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "magenta")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:78:16
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l3 = rt::Value::Real(12.0_f64);
        f.bin(rt::BinaryOp::Add, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:79:19
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = rt::make::text("");
        let l4 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "bpm")?
        };
        f.bin(rt::BinaryOp::Add, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:80:20
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Pulse:87:27
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "right")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:89:31
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "baseline")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:91:20
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Pulse:99:22
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:101:16
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Pulse:102:17
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Pulse:104:26
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::make::text("Heart rate, the last {0} seconds");
        let l2 = rt::make::text("");
        let l3 = rt::make::text("Heart rate, the last {0} seconds");
        let l4 = rt::make::text("0");
        let l7 = {
            let l6 = {
                let l5 = p0.clone();
                f.peek(&l5, "watch")?
            };
            f.get(&l6, "historyKeep")?
        };
        f.builtin(rt::Builtin::Message, &[l1, l2, l3, l4, l7])?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:107:27
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:109:30
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "line")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:113:27
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 10)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 4)?;
    return Ok(rt::Value::String(rt::js::concat(
        &(rt::js::concat(
            &(rt::js::concat(
                &(rt::js::concat(
                    &(rt::js::concat(
                        &(rt::Atom::from("M 0 ")),
                        &rt::js::number_text((f.num(o0, p0)? / 2.0_f64)),
                    )),
                    &(rt::Atom::from(" L ")),
                )),
                &rt::js::number_text(f.num(o0, p1)?),
            )),
            &(rt::Atom::from(" ")),
        )),
        &rt::js::number_text((f.num(o0, p0)? / 2.0_f64)),
    )));
}

// Pulse:117:30
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Pulse:123:27
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    return Ok({
        let l1 = f.mark();
        let l4 = {
            let l3 = {
                let l2 = p1.clone();
                f.peek(&l2, "watch")?
            };
            f.hand(&l3, "history")?
        };
        let l6 = {
            let l5 = p2.clone();
            f.hand(&l5, "width")?
        };
        let l8 = {
            let l7 = p2.clone();
            f.hand(&l7, "height")?
        };
        let l9 = rt::Value::Real(40.0_f64);
        let l10 = rt::Value::Real(180.0_f64);
        let l13 = {
            let l12 = {
                let l11 = p1.clone();
                f.peek(&l11, "watch")?
            };
            f.hand(&l12, "historyKeep")?
        };
        let l14 = s0_f2(f, &[l4, l6, l8, l9, l10, l13])?;
        f.handed_back(l1, l14)?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:129:16
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 10)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? - 7.0_f64)));
}

// Pulse:130:16
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l17 = {
            let l15 = {
                let l1 = p0.clone();
                f.get(&l1, "height")?
            };
            let l16 = {
                let l13 = {
                    let l2 = rt::Value::Real(0.0_f64);
                    let l11 = {
                        let l3 = rt::Value::Real(1.0_f64);
                        let l10 = {
                            let l8 = {
                                let l6 = {
                                    let l5 = {
                                        let l4 = p1.clone();
                                        f.peek(&l4, "watch")?
                                    };
                                    f.get(&l5, "bpm")?
                                };
                                let l7 = rt::Value::Real(40.0_f64);
                                f.bin(rt::BinaryOp::Sub, &l6, &l7)?
                            };
                            let l9 = rt::Value::Real(140.0_f64);
                            f.bin(rt::BinaryOp::Div, &l8, &l9)?
                        };
                        f.builtin(rt::Builtin::MathMin, &[l3, l10])?
                    };
                    f.builtin(rt::Builtin::MathMax, &[l2, l11])?
                };
                let l14 = {
                    let l12 = p0.clone();
                    f.get(&l12, "height")?
                };
                f.bin(rt::BinaryOp::Mul, &l13, &l14)?
            };
            f.bin(rt::BinaryOp::Sub, &l15, &l16)?
        };
        let l18 = rt::Value::Real(7.0_f64);
        f.bin(rt::BinaryOp::Sub, &l17, &l18)?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:133:22
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "samples")?
        };
        let l4 = rt::Value::Real(0.0_f64);
        f.bin(rt::BinaryOp::Gt, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:134:20
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:135:19
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// Pulse:138:31
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pulse:140:23
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l18 = {
        let l16 = {
            let l9 = rt::Value::Real(64.0_f64);
            let l10 = {
                let l7 = rt::Value::Real(5.0_f64);
                let l8 = {
                    let l6 = {
                        let l4 = l1.clone();
                        let l5 = rt::Value::Real(4.1_f64);
                        f.bin(rt::BinaryOp::Div, &l4, &l5)?
                    };
                    f.builtin(rt::Builtin::MathSin, &[l6])?
                };
                f.bin(rt::BinaryOp::Mul, &l7, &l8)?
            };
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        let l17 = {
            let l14 = rt::Value::Real(2.5_f64);
            let l15 = {
                let l13 = {
                    let l11 = l1.clone();
                    let l12 = rt::Value::Real(1.3_f64);
                    f.bin(rt::BinaryOp::Div, &l11, &l12)?
                };
                f.builtin(rt::Builtin::MathSin, &[l13])?
            };
            f.bin(rt::BinaryOp::Mul, &l14, &l15)?
        };
        f.bin(rt::BinaryOp::Add, &l16, &l17)?
    };
    if rt::make::truthy(&rt::Value::Bool(!rt::make::truthy(&l2.clone()))) {
        return Ok({
            let l19 = l18.clone();
            f.builtin(rt::Builtin::MathRound, &[l19])?
        });
    } else {
    }
    let mut l24 = {
        let l20 = rt::Value::Real(1.0_f64);
        let l23 = {
            let l21 = l3.clone();
            let l22 = rt::Value::Real(60.0_f64);
            f.bin(rt::BinaryOp::Div, &l21, &l22)?
        };
        f.builtin(rt::Builtin::MathMin, &[l20, l23])?
    };
    return Ok({
        let l36 = {
            let l34 = {
                let l27 = l18.clone();
                let l28 = {
                    let l25 = rt::Value::Real(78.0_f64);
                    let l26 = l24.clone();
                    f.bin(rt::BinaryOp::Mul, &l25, &l26)?
                };
                f.bin(rt::BinaryOp::Add, &l27, &l28)?
            };
            let l35 = {
                let l32 = rt::Value::Real(4.0_f64);
                let l33 = {
                    let l31 = {
                        let l29 = l1.clone();
                        let l30 = rt::Value::Real(2.2_f64);
                        f.bin(rt::BinaryOp::Div, &l29, &l30)?
                    };
                    f.builtin(rt::Builtin::MathSin, &[l31])?
                };
                f.bin(rt::BinaryOp::Mul, &l32, &l33)?
            };
            f.bin(rt::BinaryOp::Add, &l34, &l35)?
        };
        f.builtin(rt::Builtin::MathRound, &[l36])?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l4 = rt::make::list([]);
    {
        let mut l12 = {
            let l5 = rt::Value::Real(0.0_f64);
            let l11 = {
                let l9 = {
                    let l7 = {
                        let l6 = l1.clone();
                        f.script().get(&l6, "length")?
                    };
                    let l8 = l3.clone();
                    f.bin(rt::BinaryOp::Sub, &l7, &l8)?
                };
                let l10 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Add, &l9, &l10)?
            };
            f.builtin(rt::Builtin::MathMax, &[l5, l11])?
        };
        'l13: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l16 = l12.clone();
                let l17 = {
                    let l15 = l1.clone();
                    f.script().get(&l15, "length")?
                };
                f.bin(rt::BinaryOp::Lt, &l16, &l17)?
            }) {
                break 'l13;
            }
            'b14: {
                let _ = {
                    let l21 = {
                        let l20 = {
                            let l18 = l1.clone();
                            let l19 = l12.clone();
                            f.script().index(&l18, &l19)?
                        };
                        if rt::make::nullish(&l20) {
                            l2.clone()
                        } else {
                            l20
                        }
                    };
                    rt::make::push(&mut l4, l21)
                };
            }
            let _ = {
                let l22 = f.number(&l12)?;
                let l23 = l22 + 1.0;
                l12 = rt::Value::Real(l23);
                rt::Value::Real(l22)
            };
        }
    }
    let _ = {
        let l24 = l2.clone();
        rt::make::push(&mut l4, l24)
    };
    return Ok(l4.clone());
    Ok(rt::Value::Undefined)
}

fn s0_f2(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l4 = args.get(3).cloned().unwrap_or(rt::Value::Undefined);
    let mut l5 = args.get(4).cloned().unwrap_or(rt::Value::Undefined);
    let mut l6 = args.get(5).cloned().unwrap_or(rt::Value::Undefined);
    if rt::make::truthy(&{
        let l8 = {
            let l7 = l1.clone();
            f.script().get(&l7, "length")?
        };
        let l9 = rt::Value::Real(0.0_f64);
        f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
    }) {
        return Ok(rt::make::text(""));
    } else {
    }
    let mut l16 = {
        let l14 = l2.clone();
        let l15 = {
            let l10 = rt::Value::Real(1.0_f64);
            let l13 = {
                let l11 = l6.clone();
                let l12 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Sub, &l11, &l12)?
            };
            f.builtin(rt::Builtin::MathMax, &[l10, l13])?
        };
        f.bin(rt::BinaryOp::Div, &l14, &l15)?
    };
    let mut l24 = {
        let l22 = l2.clone();
        let l23 = {
            let l20 = l16.clone();
            let l21 = {
                let l18 = {
                    let l17 = l1.clone();
                    f.script().get(&l17, "length")?
                };
                let l19 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Sub, &l18, &l19)?
            };
            f.bin(rt::BinaryOp::Mul, &l20, &l21)?
        };
        f.bin(rt::BinaryOp::Sub, &l22, &l23)?
    };
    let mut l25 = rt::make::text("");
    {
        let mut l26 = rt::Value::Real(0.0_f64);
        'l27: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l30 = l26.clone();
                let l31 = {
                    let l29 = l1.clone();
                    f.script().get(&l29, "length")?
                };
                f.bin(rt::BinaryOp::Lt, &l30, &l31)?
            }) {
                break 'l27;
            }
            'b28: {
                let mut l41 = {
                    let l39 = {
                        let l35 = {
                            let l34 = {
                                let l32 = l1.clone();
                                let l33 = l26.clone();
                                f.script().index(&l32, &l33)?
                            };
                            if rt::make::nullish(&l34) {
                                l4.clone()
                            } else {
                                l34
                            }
                        };
                        let l36 = l4.clone();
                        f.bin(rt::BinaryOp::Sub, &l35, &l36)?
                    };
                    let l40 = {
                        let l37 = l5.clone();
                        let l38 = l4.clone();
                        f.bin(rt::BinaryOp::Sub, &l37, &l38)?
                    };
                    f.bin(rt::BinaryOp::Div, &l39, &l40)?
                };
                let mut l50 = {
                    let l48 = l3.clone();
                    let l49 = {
                        let l46 = {
                            let l42 = rt::Value::Real(0.0_f64);
                            let l45 = {
                                let l43 = rt::Value::Real(1.0_f64);
                                let l44 = l41.clone();
                                f.builtin(rt::Builtin::MathMin, &[l43, l44])?
                            };
                            f.builtin(rt::Builtin::MathMax, &[l42, l45])?
                        };
                        let l47 = l3.clone();
                        f.bin(rt::BinaryOp::Mul, &l46, &l47)?
                    };
                    f.bin(rt::BinaryOp::Sub, &l48, &l49)?
                };
                let _ = {
                    let l68 = l25.clone();
                    let l67 = {
                        let l65 = {
                            let l61 = {
                                let l59 = if rt::make::truthy(&{
                                    let l51 = l26.clone();
                                    let l52 = rt::Value::Real(0.0_f64);
                                    f.bin(rt::BinaryOp::StrictEq, &l51, &l52)?
                                }) {
                                    rt::make::text("M ")
                                } else {
                                    rt::make::text(" L ")
                                };
                                let l60 = {
                                    let l57 = {
                                        let l55 = l24.clone();
                                        let l56 = {
                                            let l53 = l26.clone();
                                            let l54 = l16.clone();
                                            f.bin(rt::BinaryOp::Mul, &l53, &l54)?
                                        };
                                        f.bin(rt::BinaryOp::Add, &l55, &l56)?
                                    };
                                    let l58 = rt::Value::Real(1.0_f64);
                                    f.script().call(&l57, "toFixed", &[l58], true)?
                                };
                                f.bin(rt::BinaryOp::Add, &l59, &l60)?
                            };
                            let l62 = rt::make::text(" ");
                            f.bin(rt::BinaryOp::Add, &l61, &l62)?
                        };
                        let l66 = {
                            let l63 = l50.clone();
                            let l64 = rt::Value::Real(1.0_f64);
                            f.script().call(&l63, "toFixed", &[l64], true)?
                        };
                        f.bin(rt::BinaryOp::Add, &l65, &l66)?
                    };
                    let l67 = f.bin(rt::BinaryOp::Add, &l68, &l67)?;
                    l25 = l67.clone();
                    l67
                };
            }
            let _ = {
                let l69 = f.number(&l26)?;
                let l70 = l69 + 1.0;
                l26 = rt::Value::Real(l70);
                rt::Value::Real(l69)
            };
        }
    }
    return Ok(l25.clone());
    Ok(rt::Value::Undefined)
}

fn s0_f3(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(rt::make::record([
        ("move", {
            let l3 = rt::Value::Real(1.0_f64);
            let l10 = {
                let l8 = {
                    let l6 = l1.clone();
                    let l7 = {
                        let l4 = l2.clone();
                        let l5 = rt::Value::Real(2.6_f64);
                        f.bin(rt::BinaryOp::Mul, &l4, &l5)?
                    };
                    f.bin(rt::BinaryOp::Add, &l6, &l7)?
                };
                let l9 = rt::Value::Real(10000.0_f64);
                f.bin(rt::BinaryOp::Div, &l8, &l9)?
            };
            f.builtin(rt::Builtin::MathMin, &[l3, l10])?
        }),
        ("exercise", {
            let l11 = rt::Value::Real(1.0_f64);
            let l18 = {
                let l16 = {
                    let l14 = rt::Value::Real(22.0_f64);
                    let l15 = {
                        let l12 = l2.clone();
                        let l13 = rt::Value::Real(60.0_f64);
                        f.bin(rt::BinaryOp::Div, &l12, &l13)?
                    };
                    f.bin(rt::BinaryOp::Add, &l14, &l15)?
                };
                let l17 = rt::Value::Real(30.0_f64);
                f.bin(rt::BinaryOp::Div, &l16, &l17)?
            };
            f.builtin(rt::Builtin::MathMin, &[l11, l18])?
        }),
        ("stand", {
            let l19 = rt::Value::Real(7.0_f64);
            let l20 = rt::Value::Real(12.0_f64);
            f.bin(rt::BinaryOp::Div, &l19, &l20)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

fn s0_f4(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l4 = {
            let l2 = l1.clone();
            let l3 = rt::Value::Real(2.9_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        };
        let l5 = rt::Value::Real(1000.0_f64);
        f.bin(rt::BinaryOp::Div, &l4, &l5)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f5(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l4 = {
            let l2 = l1.clone();
            let l3 = rt::Value::Real(0.19_f64);
            f.bin(rt::BinaryOp::Mul, &l2, &l3)?
        };
        f.builtin(rt::Builtin::MathRound, &[l4])?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f6(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = rt::make::list([]);
    {
        let mut l3 = rt::Value::Real(0.0_f64);
        'l4: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l6 = l3.clone();
                let l7 = l1.clone();
                f.bin(rt::BinaryOp::Lt, &l6, &l7)?
            }) {
                break 'l4;
            }
            'b5: {
                let _ = {
                    let l13 = {
                        let l10 = {
                            let l8 = l3.clone();
                            let l9 = l1.clone();
                            f.bin(rt::BinaryOp::Sub, &l8, &l9)?
                        };
                        let l11 = rt::Value::Bool(false);
                        let l12 = rt::Value::Real(0.0_f64);
                        s0_f0(f, &[l10, l11, l12])?
                    };
                    rt::make::push(&mut l2, l13)
                };
            }
            let _ = {
                let l14 = f.number(&l3)?;
                let l15 = l14 + 1.0;
                l3 = rt::Value::Real(l15);
                rt::Value::Real(l14)
            };
        }
    }
    return Ok(l2.clone());
    Ok(rt::Value::Undefined)
}
