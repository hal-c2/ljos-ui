use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        160, 116, 42, 255, 119, 17, 187, 184, 181, 220, 145, 104, 188, 107, 75, 66, 29, 168, 88,
        154, 148, 164, 221, 185, 67, 167, 1, 167, 12, 131, 123, 223,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "width",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "height",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "round",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "shown",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "sleeps",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "inset",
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
        Some(e37),
        Some(e38),
        Some(e39),
        Some(e40),
        Some(e41),
        Some(e42),
        Some(e43),
        Some(e44),
    ],
    scripts: &["logic/dial.ts"],
};

// Main:22:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "canvas")?
    });
    Ok(rt::Value::Undefined)
}

// Main:25:35
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    return Ok(rt::Value::Bool(
        (rt::js::abs((f.num(o0, p0)? - f.num(o0, p1)?)) < 20.0_f64),
    ));
}

// Main:28:35
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        46.0_f64
    } else {
        26.0_f64
    }));
}

// Main:29:36
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    let p1 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        (f.num(o0, p1)? / 2.0_f64)
    } else {
        96.0_f64
    }));
}

// Main:31:34
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "ambient")?
        };
        if rt::make::truthy(&l3) {
            rt::Value::Bool(!rt::make::truthy(&{
                let l2 = p0.clone();
                f.get(&l2, "alwaysOn")?
            }))
        } else {
            l3
        }
    });
    Ok(rt::Value::Undefined)
}

// Main:40:21
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    if rt::make::truthy(&{
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "shown")?
        };
        if rt::make::truthy(&l3) {
            {
                let l2 = p1.clone();
                f.get(&l2, "ticking")?
            }
        } else {
            l3
        }
    }) {
        let _ = {
            let l4 = p1.clone();
            f.call(&l4, "refresh", &[], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Main:48:16
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bloom")?
    });
    Ok(rt::Value::Undefined)
}

// Main:53:16
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// Main:54:18
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "ticking")?
    });
    Ok(rt::Value::Undefined)
}

// Main:59:16
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:65:19
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "tickEvery")?
    });
    Ok(rt::Value::Undefined)
}

// Main:67:18
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "shown")?
        };
        if rt::make::truthy(&l3) {
            {
                let l2 = p1.clone();
                f.get(&l2, "ticking")?
            }
        } else {
            l3
        }
    });
    Ok(rt::Value::Undefined)
}

// Main:68:22
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "refresh", &[], false)?
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Main:75:18
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "shown")?
        };
        if rt::make::truthy(&l3) {
            {
                let l2 = p1.clone();
                f.get(&l2, "sampling")?
            }
        } else {
            l3
        }
    });
    Ok(rt::Value::Undefined)
}

// Main:76:22
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "sample", &[], false)?
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Main:84:18
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    let p1 = f.prop(o0, 3)?;
    return Ok(rt::Value::Bool({
        let l1 = f.bool(o0, p0)?;
        if l1 { f.bool(o0, p1)? } else { l1 }
    }));
}

// Main:85:22
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "sleep", &[], false)?
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Main:88:17
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:89:9
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    if rt::make::truthy(&{
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "sleeps")?
        };
        if rt::make::truthy(&l3) {
            {
                let l2 = p0.clone();
                f.get(&l2, "shown")?
            }
        } else {
            l3
        }
    }) {
        let _ = {
            let l4 = p1.clone();
            f.call(&l4, "restart", &[], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Main:89:9
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    if rt::make::truthy(&{
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "sleeps")?
        };
        if rt::make::truthy(&l3) {
            {
                let l2 = p0.clone();
                f.get(&l2, "shown")?
            }
        } else {
            l3
        }
    }) {
        let _ = {
            let l4 = p1.clone();
            f.call(&l4, "restart", &[], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Main:99:19
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::Value::Real(1.0_f64);
        let l5 = {
            let l3 = {
                let l2 = p0.clone();
                f.get(&l2, "timerDue")?
            };
            let l4 = f.now()?;
            f.bin(rt::BinaryOp::Sub, &l3, &l4)?
        };
        f.builtin(rt::Builtin::MathMax, &[l1, l5])?
    });
    Ok(rt::Value::Undefined)
}

// Main:100:18
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "counting")?
    });
    Ok(rt::Value::Undefined)
}

// Main:101:22
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "ring", &[], false)?
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Main:104:21
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = l1.clone();
        let l3 = rt::Value::Bool(true);
        f.put(&l2, "accepted", l3.clone())?;
        l3
    };
    let _ = {
        'a5: {
            let mut l7 = {
                let l6 = l1.clone();
                f.get(&l6, "key")?
            };
            if rt::make::truthy(&{
                let l12 = {
                    let l8 = l7.clone();
                    let l9 = rt::Value::Real(16777216.0_f64);
                    rt::Value::Bool(f.is(&l8, &l9)?)
                };
                if rt::make::truthy(&l12) {
                    l12
                } else {
                    {
                        let l10 = l7.clone();
                        let l11 = rt::Value::Real(16777232.0_f64);
                        rt::Value::Bool(f.is(&l10, &l11)?)
                    }
                }
            }) {
                break 'a5 ({
                    let l13 = p1.clone();
                    f.call(&l13, "pressSide", &[], true)?
                });
            } else {
            }
            if rt::make::truthy(&{
                let l18 = {
                    let l14 = l7.clone();
                    let l15 = rt::Value::Real(16777220.0_f64);
                    rt::Value::Bool(f.is(&l14, &l15)?)
                };
                if rt::make::truthy(&l18) {
                    l18
                } else {
                    {
                        let l16 = l7.clone();
                        let l17 = rt::Value::Real(16777221.0_f64);
                        rt::Value::Bool(f.is(&l16, &l17)?)
                    }
                }
            }) {
                break 'a5 ({
                    let l19 = p1.clone();
                    f.call(&l19, "select", &[], true)?
                });
            } else {
            }
            break 'a5 ({
                let l20 = l1.clone();
                let l21 = rt::Value::Bool(false);
                f.put(&l20, "accepted", l21.clone())?;
                l21
            });
            rt::Value::Undefined
        }
    };
    Ok(rt::Value::Undefined)
}

// Main:115:18
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let mut l8 = {
        let l7 = {
            let l5 = {
                let l4 = {
                    let l3 = {
                        let l2 = l1.clone();
                        f.peek(&l2, "angleDelta")?
                    };
                    f.get(&l3, "y")?
                };
                f.unary(rt::UnaryOp::Neg, &l4)?
            };
            let l6 = rt::Value::Real(120.0_f64);
            f.bin(rt::BinaryOp::Div, &l5, &l6)?
        };
        f.builtin(rt::Builtin::MathRound, &[l7])?
    };
    let _ = {
        let l9 = p0.clone();
        let l17 = if rt::make::truthy(&{
            let l10 = l8.clone();
            let l11 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictNe, &l10, &l11)?
        }) {
            l8.clone()
        } else {
            if rt::make::truthy(&{
                let l14 = {
                    let l13 = {
                        let l12 = l1.clone();
                        f.peek(&l12, "angleDelta")?
                    };
                    f.get(&l13, "y")?
                };
                let l15 = rt::Value::Real(0.0_f64);
                f.bin(rt::BinaryOp::Lt, &l14, &l15)?
            }) {
                rt::Value::Real(1.0_f64)
            } else {
                {
                    let l16 = rt::Value::Real(1.0_f64);
                    f.unary(rt::UnaryOp::Neg, &l16)?
                }
            }
        };
        f.call(&l9, "turnCrown", &[l17], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:124:23
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Main:125:16
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:126:16
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:127:16
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:128:16
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// Main:129:16
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 5)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// Main:130:18
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(rt::Value::Bool(!rt::make::truthy(&{
        let l1 = p0.clone();
        f.get(&l1, "ambient")?
    })));
    Ok(rt::Value::Undefined)
}

// Main:134:23
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Main:135:16
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:136:16
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:137:16
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Main:138:16
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// Main:139:18
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "ambient")?
        };
        if rt::make::truthy(&l3) {
            rt::Value::Bool(!rt::make::truthy(&{
                let l2 = p1.clone();
                f.get(&l2, "dark")?
            }))
        } else {
            l3
        }
    });
    Ok(rt::Value::Undefined)
}

// Main:145:23
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Main:146:18
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "ambient")?
    });
    Ok(rt::Value::Undefined)
}

// Main:149:35
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Main:151:31
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    if rt::make::truthy(&{
        let l1 = p0.clone();
        f.get(&l1, "pressed")?
    }) {
        let _ = {
            let l2 = p1.clone();
            f.call(&l2, "touch", &[], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Main:161:23
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Main:163:24
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "canvas")?
    });
    Ok(rt::Value::Undefined)
}

// Main:167:23
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l3 = {
            let l2 = p1.clone();
            f.hand(&l2, "width")?
        };
        let l5 = {
            let l4 = p1.clone();
            f.hand(&l4, "height")?
        };
        let l7 = {
            let l6 = p1.clone();
            f.hand(&l6, "round")?
        };
        let l9 = {
            let l8 = p1.clone();
            f.hand(&l8, "corner")?
        };
        let l10 = s0_f3(f, &[l3, l5, l7, l9])?;
        f.handed_back(l1, l10)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(rt::make::record([
        ("hour", {
            let l10 = {
                let l8 = {
                    let l4 = l1.clone();
                    let l5 = rt::Value::Real(12.0_f64);
                    f.bin(rt::BinaryOp::Rem, &l4, &l5)?
                };
                let l9 = {
                    let l6 = l2.clone();
                    let l7 = rt::Value::Real(60.0_f64);
                    f.bin(rt::BinaryOp::Div, &l6, &l7)?
                };
                f.bin(rt::BinaryOp::Add, &l8, &l9)?
            };
            let l11 = rt::Value::Real(30.0_f64);
            f.bin(rt::BinaryOp::Mul, &l10, &l11)?
        }),
        ("minute", {
            let l16 = {
                let l14 = l2.clone();
                let l15 = {
                    let l12 = l3.clone();
                    let l13 = rt::Value::Real(60.0_f64);
                    f.bin(rt::BinaryOp::Div, &l12, &l13)?
                };
                f.bin(rt::BinaryOp::Add, &l14, &l15)?
            };
            let l17 = rt::Value::Real(6.0_f64);
            f.bin(rt::BinaryOp::Mul, &l16, &l17)?
        }),
        ("second", {
            let l18 = l3.clone();
            let l19 = rt::Value::Real(6.0_f64);
            f.bin(rt::BinaryOp::Mul, &l18, &l19)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

fn s0_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l4 = args.get(3).cloned().unwrap_or(rt::Value::Undefined);
    let mut l5 = args.get(4).cloned().unwrap_or(rt::Value::Undefined);
    let mut l6 = args.get(5).cloned().unwrap_or(rt::Value::Undefined);
    let mut l7 = args.get(6).cloned().unwrap_or(rt::Value::Undefined);
    let mut l8 = rt::make::text("");
    {
        let mut l9 = rt::Value::Real(0.0_f64);
        'l10: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l12 = l9.clone();
                let l13 = l4.clone();
                f.bin(rt::BinaryOp::Lt, &l12, &l13)?
            }) {
                break 'l10;
            }
            'b11: {
                let mut l20 = {
                    let l18 = {
                        let l16 = {
                            let l14 = l9.clone();
                            let l15 = l4.clone();
                            f.bin(rt::BinaryOp::Div, &l14, &l15)?
                        };
                        let l17 = rt::Value::Real(3.141592653589793_f64);
                        f.bin(rt::BinaryOp::Mul, &l16, &l17)?
                    };
                    let l19 = rt::Value::Real(2.0_f64);
                    f.bin(rt::BinaryOp::Mul, &l18, &l19)?
                };
                let mut l25 = if rt::make::truthy(&{
                    let l23 = {
                        let l21 = l9.clone();
                        let l22 = l5.clone();
                        f.bin(rt::BinaryOp::Rem, &l21, &l22)?
                    };
                    let l24 = rt::Value::Real(0.0_f64);
                    f.bin(rt::BinaryOp::StrictEq, &l23, &l24)?
                }) {
                    l6.clone()
                } else {
                    l7.clone()
                };
                let mut l31 = {
                    let l29 = l1.clone();
                    let l30 = {
                        let l27 = {
                            let l26 = l20.clone();
                            f.builtin(rt::Builtin::MathSin, &[l26])?
                        };
                        let l28 = l3.clone();
                        f.bin(rt::BinaryOp::Mul, &l27, &l28)?
                    };
                    f.bin(rt::BinaryOp::Add, &l29, &l30)?
                };
                let mut l37 = {
                    let l35 = l2.clone();
                    let l36 = {
                        let l33 = {
                            let l32 = l20.clone();
                            f.builtin(rt::Builtin::MathCos, &[l32])?
                        };
                        let l34 = l3.clone();
                        f.bin(rt::BinaryOp::Mul, &l33, &l34)?
                    };
                    f.bin(rt::BinaryOp::Sub, &l35, &l36)?
                };
                let mut l45 = {
                    let l43 = l1.clone();
                    let l44 = {
                        let l41 = {
                            let l38 = l20.clone();
                            f.builtin(rt::Builtin::MathSin, &[l38])?
                        };
                        let l42 = {
                            let l39 = l3.clone();
                            let l40 = l25.clone();
                            f.bin(rt::BinaryOp::Sub, &l39, &l40)?
                        };
                        f.bin(rt::BinaryOp::Mul, &l41, &l42)?
                    };
                    f.bin(rt::BinaryOp::Add, &l43, &l44)?
                };
                let mut l53 = {
                    let l51 = l2.clone();
                    let l52 = {
                        let l49 = {
                            let l46 = l20.clone();
                            f.builtin(rt::Builtin::MathCos, &[l46])?
                        };
                        let l50 = {
                            let l47 = l3.clone();
                            let l48 = l25.clone();
                            f.bin(rt::BinaryOp::Sub, &l47, &l48)?
                        };
                        f.bin(rt::BinaryOp::Mul, &l49, &l50)?
                    };
                    f.bin(rt::BinaryOp::Sub, &l51, &l52)?
                };
                let _ = {
                    let l79 = l8.clone();
                    let l78 = {
                        let l76 = {
                            let l74 = {
                                let l70 = {
                                    let l68 = {
                                        let l64 = {
                                            let l62 = {
                                                let l58 = {
                                                    let l56 = rt::make::text("M ");
                                                    let l57 = {
                                                        let l54 = l31.clone();
                                                        let l55 = rt::Value::Real(1.0_f64);
                                                        f.script().call(
                                                            &l54,
                                                            "toFixed",
                                                            &[l55],
                                                            true,
                                                        )?
                                                    };
                                                    f.bin(rt::BinaryOp::Add, &l56, &l57)?
                                                };
                                                let l59 = rt::make::text(" ");
                                                f.bin(rt::BinaryOp::Add, &l58, &l59)?
                                            };
                                            let l63 = {
                                                let l60 = l37.clone();
                                                let l61 = rt::Value::Real(1.0_f64);
                                                f.script().call(&l60, "toFixed", &[l61], true)?
                                            };
                                            f.bin(rt::BinaryOp::Add, &l62, &l63)?
                                        };
                                        let l65 = rt::make::text(" L ");
                                        f.bin(rt::BinaryOp::Add, &l64, &l65)?
                                    };
                                    let l69 = {
                                        let l66 = l45.clone();
                                        let l67 = rt::Value::Real(1.0_f64);
                                        f.script().call(&l66, "toFixed", &[l67], true)?
                                    };
                                    f.bin(rt::BinaryOp::Add, &l68, &l69)?
                                };
                                let l71 = rt::make::text(" ");
                                f.bin(rt::BinaryOp::Add, &l70, &l71)?
                            };
                            let l75 = {
                                let l72 = l53.clone();
                                let l73 = rt::Value::Real(1.0_f64);
                                f.script().call(&l72, "toFixed", &[l73], true)?
                            };
                            f.bin(rt::BinaryOp::Add, &l74, &l75)?
                        };
                        let l77 = rt::make::text(" ");
                        f.bin(rt::BinaryOp::Add, &l76, &l77)?
                    };
                    let l78 = f.bin(rt::BinaryOp::Add, &l79, &l78)?;
                    l8 = l78.clone();
                    l78
                };
            }
            let _ = {
                let l80 = f.number(&l9)?;
                let l81 = l80 + 1.0;
                l9 = rt::Value::Real(l81);
                rt::Value::Real(l80)
            };
        }
    }
    return Ok(l8.clone());
    Ok(rt::Value::Undefined)
}

fn s0_f2(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l10 = {
        let l8 = {
            let l6 = {
                let l4 = l1.clone();
                let l5 = l2.clone();
                f.bin(rt::BinaryOp::Div, &l4, &l5)?
            };
            let l7 = rt::Value::Real(3.141592653589793_f64);
            f.bin(rt::BinaryOp::Mul, &l6, &l7)?
        };
        let l9 = rt::Value::Real(2.0_f64);
        f.bin(rt::BinaryOp::Mul, &l8, &l9)?
    };
    return Ok(rt::make::record([
        ("x", {
            let l12 = {
                let l11 = l10.clone();
                f.builtin(rt::Builtin::MathSin, &[l11])?
            };
            let l13 = l3.clone();
            f.bin(rt::BinaryOp::Mul, &l12, &l13)?
        }),
        ("y", {
            let l16 = {
                let l15 = {
                    let l14 = l10.clone();
                    f.builtin(rt::Builtin::MathCos, &[l14])?
                };
                f.unary(rt::UnaryOp::Neg, &l15)?
            };
            let l17 = l3.clone();
            f.bin(rt::BinaryOp::Mul, &l16, &l17)?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

fn s0_f3(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    let mut l4 = args.get(3).cloned().unwrap_or(rt::Value::Undefined);
    let mut l21 = {
        let l19 = {
            let l17 = {
                let l15 = {
                    let l13 = {
                        let l11 = {
                            let l9 = {
                                let l7 = {
                                    let l5 = rt::make::text("M 0 0 L ");
                                    let l6 = l1.clone();
                                    f.bin(rt::BinaryOp::Add, &l5, &l6)?
                                };
                                let l8 = rt::make::text(" 0 L ");
                                f.bin(rt::BinaryOp::Add, &l7, &l8)?
                            };
                            let l10 = l1.clone();
                            f.bin(rt::BinaryOp::Add, &l9, &l10)?
                        };
                        let l12 = rt::make::text(" ");
                        f.bin(rt::BinaryOp::Add, &l11, &l12)?
                    };
                    let l14 = l2.clone();
                    f.bin(rt::BinaryOp::Add, &l13, &l14)?
                };
                let l16 = rt::make::text(" L 0 ");
                f.bin(rt::BinaryOp::Add, &l15, &l16)?
            };
            let l18 = l2.clone();
            f.bin(rt::BinaryOp::Add, &l17, &l18)?
        };
        let l20 = rt::make::text(" Z ");
        f.bin(rt::BinaryOp::Add, &l19, &l20)?
    };
    if rt::make::truthy(&l3.clone()) {
        let mut l26 = {
            let l24 = {
                let l22 = l1.clone();
                let l23 = l2.clone();
                f.builtin(rt::Builtin::MathMin, &[l22, l23])?
            };
            let l25 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Div, &l24, &l25)?
        };
        let mut l29 = {
            let l27 = l1.clone();
            let l28 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Div, &l27, &l28)?
        };
        let mut l32 = {
            let l30 = l2.clone();
            let l31 = rt::Value::Real(2.0_f64);
            f.bin(rt::BinaryOp::Div, &l30, &l31)?
        };
        return Ok({
            let l79 = {
                let l77 = {
                    let l73 = {
                        let l71 = {
                            let l69 = {
                                let l67 = {
                                    let l65 = {
                                        let l63 = {
                                            let l61 = {
                                                let l59 = {
                                                    let l55 = {
                                                        let l53 = {
                                                            let l51 = {
                                                                let l49 = {
                                                                    let l47 = {
                                                                        let l45 = {
                                                                            let l43 = {
                                                                                let l41 = {
                                                                                    let l37 = {
                                                                                        let l35 = {
                                                                                            let l33 = l21.clone();
                                                                                            let l34 = rt::make::text("M ");
                                                                                            f.bin(rt::BinaryOp::Add, &l33, &l34)?
                                                                                        };
                                                                                        let l36 = l29.clone();
                                                                                        f.bin(rt::BinaryOp::Add, &l35, &l36)?
                                                                                    };
                                                                                    let l38 = rt::make::text(" ");
                                                                                    f.bin(rt::BinaryOp::Add, &l37, &l38)?
                                                                                };
                                                                                let l42 = {
                                                                                    let l39 =
                                                                                        l32.clone();
                                                                                    let l40 =
                                                                                        l26.clone();
                                                                                    f.bin(rt::BinaryOp::Sub, &l39, &l40)?
                                                                                };
                                                                                f.bin(rt::BinaryOp::Add, &l41, &l42)?
                                                                            };
                                                                            let l44 =
                                                                                rt::make::text(
                                                                                    " A ",
                                                                                );
                                                                            f.bin(
                                                                                rt::BinaryOp::Add,
                                                                                &l43,
                                                                                &l44,
                                                                            )?
                                                                        };
                                                                        let l46 = l26.clone();
                                                                        f.bin(
                                                                            rt::BinaryOp::Add,
                                                                            &l45,
                                                                            &l46,
                                                                        )?
                                                                    };
                                                                    let l48 = rt::make::text(" ");
                                                                    f.bin(
                                                                        rt::BinaryOp::Add,
                                                                        &l47,
                                                                        &l48,
                                                                    )?
                                                                };
                                                                let l50 = l26.clone();
                                                                f.bin(
                                                                    rt::BinaryOp::Add,
                                                                    &l49,
                                                                    &l50,
                                                                )?
                                                            };
                                                            let l52 = rt::make::text(" 0 1 1 ");
                                                            f.bin(rt::BinaryOp::Add, &l51, &l52)?
                                                        };
                                                        let l54 = l29.clone();
                                                        f.bin(rt::BinaryOp::Add, &l53, &l54)?
                                                    };
                                                    let l56 = rt::make::text(" ");
                                                    f.bin(rt::BinaryOp::Add, &l55, &l56)?
                                                };
                                                let l60 = {
                                                    let l57 = l32.clone();
                                                    let l58 = l26.clone();
                                                    f.bin(rt::BinaryOp::Add, &l57, &l58)?
                                                };
                                                f.bin(rt::BinaryOp::Add, &l59, &l60)?
                                            };
                                            let l62 = rt::make::text(" A ");
                                            f.bin(rt::BinaryOp::Add, &l61, &l62)?
                                        };
                                        let l64 = l26.clone();
                                        f.bin(rt::BinaryOp::Add, &l63, &l64)?
                                    };
                                    let l66 = rt::make::text(" ");
                                    f.bin(rt::BinaryOp::Add, &l65, &l66)?
                                };
                                let l68 = l26.clone();
                                f.bin(rt::BinaryOp::Add, &l67, &l68)?
                            };
                            let l70 = rt::make::text(" 0 1 1 ");
                            f.bin(rt::BinaryOp::Add, &l69, &l70)?
                        };
                        let l72 = l29.clone();
                        f.bin(rt::BinaryOp::Add, &l71, &l72)?
                    };
                    let l74 = rt::make::text(" ");
                    f.bin(rt::BinaryOp::Add, &l73, &l74)?
                };
                let l78 = {
                    let l75 = l32.clone();
                    let l76 = l26.clone();
                    f.bin(rt::BinaryOp::Sub, &l75, &l76)?
                };
                f.bin(rt::BinaryOp::Add, &l77, &l78)?
            };
            let l80 = rt::make::text(" Z");
            f.bin(rt::BinaryOp::Add, &l79, &l80)?
        });
    } else {
    }
    let mut l81 = l4.clone();
    return Ok({
        let l174 = {
            let l172 = {
                let l170 = {
                    let l168 = {
                        let l166 = {
                            let l164 = {
                                let l162 = {
                                    let l160 = {
                                        let l158 = {
                                            let l156 = {
                                                let l152 = {
                                                    let l150 = {
                                                        let l148 = {
                                                            let l146 = {
                                                                let l144 = {
                                                                    let l142 = {
                                                                        let l140 = {
                                                                            let l138 = {
                                                                                let l136 = {
                                                                                    let l134 = {
                                                                                        let l132 = {
                                                                                            let l130 = {
                                                                                                let l126 = { let l124 = { let l122 = { let l120 = { let l118 = { let l116 = { let l112 = { let l110 = { let l108 = { let l106 = { let l104 = { let l102 = { let l100 = { let l98 = { let l96 = { let l94 = { let l92 = { let l90 = { let l86 = { let l84 = { let l82 = l21.clone(); let l83 = rt::make::text("M "); f.bin(rt::BinaryOp::Add, &l82, &l83)? }; let l85 = l81.clone(); f.bin(rt::BinaryOp::Add, &l84, &l85)? }; let l87 = rt::make::text(" 0 L "); f.bin(rt::BinaryOp::Add, &l86, &l87)? }; let l91 = { let l88 = l1.clone(); let l89 = l81.clone(); f.bin(rt::BinaryOp::Sub, &l88, &l89)? }; f.bin(rt::BinaryOp::Add, &l90, &l91)? }; let l93 = rt::make::text(" 0 A "); f.bin(rt::BinaryOp::Add, &l92, &l93)? }; let l95 = l81.clone(); f.bin(rt::BinaryOp::Add, &l94, &l95)? }; let l97 = rt::make::text(" "); f.bin(rt::BinaryOp::Add, &l96, &l97)? }; let l99 = l81.clone(); f.bin(rt::BinaryOp::Add, &l98, &l99)? }; let l101 = rt::make::text(" 0 0 1 "); f.bin(rt::BinaryOp::Add, &l100, &l101)? }; let l103 = l1.clone(); f.bin(rt::BinaryOp::Add, &l102, &l103)? }; let l105 = rt::make::text(" "); f.bin(rt::BinaryOp::Add, &l104, &l105)? }; let l107 = l81.clone(); f.bin(rt::BinaryOp::Add, &l106, &l107)? }; let l109 = rt::make::text(" L "); f.bin(rt::BinaryOp::Add, &l108, &l109)? }; let l111 = l1.clone(); f.bin(rt::BinaryOp::Add, &l110, &l111)? }; let l113 = rt::make::text(" "); f.bin(rt::BinaryOp::Add, &l112, &l113)? }; let l117 = { let l114 = l2.clone(); let l115 = l81.clone(); f.bin(rt::BinaryOp::Sub, &l114, &l115)? }; f.bin(rt::BinaryOp::Add, &l116, &l117)? }; let l119 = rt::make::text(" A "); f.bin(rt::BinaryOp::Add, &l118, &l119)? }; let l121 = l81.clone(); f.bin(rt::BinaryOp::Add, &l120, &l121)? }; let l123 = rt::make::text(" "); f.bin(rt::BinaryOp::Add, &l122, &l123)? }; let l125 = l81.clone(); f.bin(rt::BinaryOp::Add, &l124, &l125)? };
                                                                                                let l127 = rt::make::text(" 0 0 1 ");
                                                                                                f.bin(rt::BinaryOp::Add, &l126, &l127)?
                                                                                            };
                                                                                            let l131 = {
                                                                                                let l128 = l1.clone();
                                                                                                let l129 = l81.clone();
                                                                                                f.bin(rt::BinaryOp::Sub, &l128, &l129)?
                                                                                            };
                                                                                            f.bin(rt::BinaryOp::Add, &l130, &l131)?
                                                                                        };
                                                                                        let l133 = rt::make::text(" ");
                                                                                        f.bin(rt::BinaryOp::Add, &l132, &l133)?
                                                                                    };
                                                                                    let l135 =
                                                                                        l2.clone();
                                                                                    f.bin(rt::BinaryOp::Add, &l134, &l135)?
                                                                                };
                                                                                let l137 =
                                                                                    rt::make::text(
                                                                                        " L ",
                                                                                    );
                                                                                f.bin(rt::BinaryOp::Add, &l136, &l137)?
                                                                            };
                                                                            let l139 = l81.clone();
                                                                            f.bin(
                                                                                rt::BinaryOp::Add,
                                                                                &l138,
                                                                                &l139,
                                                                            )?
                                                                        };
                                                                        let l141 =
                                                                            rt::make::text(" ");
                                                                        f.bin(
                                                                            rt::BinaryOp::Add,
                                                                            &l140,
                                                                            &l141,
                                                                        )?
                                                                    };
                                                                    let l143 = l2.clone();
                                                                    f.bin(
                                                                        rt::BinaryOp::Add,
                                                                        &l142,
                                                                        &l143,
                                                                    )?
                                                                };
                                                                let l145 = rt::make::text(" A ");
                                                                f.bin(
                                                                    rt::BinaryOp::Add,
                                                                    &l144,
                                                                    &l145,
                                                                )?
                                                            };
                                                            let l147 = l81.clone();
                                                            f.bin(rt::BinaryOp::Add, &l146, &l147)?
                                                        };
                                                        let l149 = rt::make::text(" ");
                                                        f.bin(rt::BinaryOp::Add, &l148, &l149)?
                                                    };
                                                    let l151 = l81.clone();
                                                    f.bin(rt::BinaryOp::Add, &l150, &l151)?
                                                };
                                                let l153 = rt::make::text(" 0 0 1 0 ");
                                                f.bin(rt::BinaryOp::Add, &l152, &l153)?
                                            };
                                            let l157 = {
                                                let l154 = l2.clone();
                                                let l155 = l81.clone();
                                                f.bin(rt::BinaryOp::Sub, &l154, &l155)?
                                            };
                                            f.bin(rt::BinaryOp::Add, &l156, &l157)?
                                        };
                                        let l159 = rt::make::text(" L 0 ");
                                        f.bin(rt::BinaryOp::Add, &l158, &l159)?
                                    };
                                    let l161 = l81.clone();
                                    f.bin(rt::BinaryOp::Add, &l160, &l161)?
                                };
                                let l163 = rt::make::text(" A ");
                                f.bin(rt::BinaryOp::Add, &l162, &l163)?
                            };
                            let l165 = l81.clone();
                            f.bin(rt::BinaryOp::Add, &l164, &l165)?
                        };
                        let l167 = rt::make::text(" ");
                        f.bin(rt::BinaryOp::Add, &l166, &l167)?
                    };
                    let l169 = l81.clone();
                    f.bin(rt::BinaryOp::Add, &l168, &l169)?
                };
                let l171 = rt::make::text(" 0 0 1 ");
                f.bin(rt::BinaryOp::Add, &l170, &l171)?
            };
            let l173 = l81.clone();
            f.bin(rt::BinaryOp::Add, &l172, &l173)?
        };
        let l175 = rt::make::text(" 0 Z");
        f.bin(rt::BinaryOp::Add, &l174, &l175)?
    });
    Ok(rt::Value::Undefined)
}
