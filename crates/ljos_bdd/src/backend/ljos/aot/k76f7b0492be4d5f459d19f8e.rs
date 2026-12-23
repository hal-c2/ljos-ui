use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Pages",
    content: [
        118, 247, 176, 73, 43, 228, 213, 244, 89, 209, 159, 142, 115, 192, 251, 102, 170, 184, 9,
        93, 234, 84, 224, 128, 224, 72, 134, 144, 115, 251, 222, 92,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "shift",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "travel",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "fromX",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "fromY",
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
        Some(e45),
        Some(e46),
        Some(e47),
        Some(e48),
        Some(e49),
        Some(e50),
        Some(e51),
        Some(e52),
        Some(e53),
        Some(e54),
        Some(e55),
        Some(e56),
        Some(e57),
        Some(e58),
        Some(e59),
        Some(e60),
        Some(e61),
        Some(e62),
        Some(e63),
        Some(e64),
        Some(e65),
        Some(e66),
        Some(e67),
        Some(e68),
        Some(e69),
        Some(e70),
        Some(e71),
        Some(e72),
        Some(e73),
        Some(e74),
        Some(e75),
        Some(e76),
        Some(e77),
        Some(e78),
        Some(e79),
        Some(e80),
        Some(e81),
        Some(e82),
        Some(e83),
        Some(e84),
        Some(e85),
        Some(e86),
        Some(e87),
        Some(e88),
        Some(e89),
        Some(e90),
        Some(e91),
        Some(e92),
        Some(e93),
        Some(e94),
        Some(e95),
    ],
    scripts: &[],
};

// Pages:18:36
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l5 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "width")?
            };
            let l4 = {
                let l3 = p0.clone();
                f.get(&l3, "height")?
            };
            f.builtin(rt::Builtin::MathMin, &[l2, l4])?
        };
        let l6 = rt::Value::Real(0.32_f64);
        f.bin(rt::BinaryOp::Mul, &l5, &l6)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:20:28
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "page")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:21:21
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let p2 = f.param(2)?;
    let mut l2 = {
        let l1 = p0.clone();
        f.get(&l1, "shown")?
    };
    if rt::make::truthy(&{
        let l4 = l2.clone();
        let l5 = {
            let l3 = p0.clone();
            f.get(&l3, "cameFrom")?
        };
        f.bin(rt::BinaryOp::StrictEq, &l4, &l5)?
    }) {
        let _ = rt::Value::Undefined;
        return Ok(rt::Value::Undefined);
    } else {
    }
    let _ = {
        let l21 = p0.clone();
        let l22 = if rt::make::truthy(&{
            let l14 = {
                let l6 = l2.clone();
                let l7 = rt::make::text("face");
                f.bin(rt::BinaryOp::StrictEq, &l6, &l7)?
            };
            if rt::make::truthy(&l14) {
                l14
            } else {
                {
                    let l13 = {
                        let l8 = l2.clone();
                        let l9 = rt::make::text("notifications");
                        f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
                    };
                    if rt::make::truthy(&l13) {
                        {
                            let l11 = {
                                let l10 = p0.clone();
                                f.get(&l10, "cameFrom")?
                            };
                            let l12 = rt::make::text("notification");
                            f.bin(rt::BinaryOp::StrictEq, &l11, &l12)?
                        }
                    } else {
                        l13
                    }
                }
            }
        }) {
            {
                let l15 = rt::Value::Real(1.0_f64);
                f.unary(rt::UnaryOp::Neg, &l15)?
            }
        } else {
            if rt::make::truthy(&{
                let l20 = {
                    let l16 = l2.clone();
                    let l17 = rt::make::text("notifications");
                    f.bin(rt::BinaryOp::StrictEq, &l16, &l17)?
                };
                if rt::make::truthy(&l20) {
                    l20
                } else {
                    {
                        let l18 = l2.clone();
                        let l19 = rt::make::text("settings");
                        f.bin(rt::BinaryOp::StrictEq, &l18, &l19)?
                    }
                }
            }) {
                rt::Value::Real(0.0_f64)
            } else {
                rt::Value::Real(1.0_f64)
            }
        };
        f.put(&l21, "fromX", l22.clone())?;
        l22
    };
    let _ = {
        let l33 = p0.clone();
        let l34 = if rt::make::truthy(&{
            let l29 = {
                let l24 = l2.clone();
                let l25 = rt::make::text("notifications");
                f.bin(rt::BinaryOp::StrictEq, &l24, &l25)?
            };
            if rt::make::truthy(&l29) {
                {
                    let l27 = {
                        let l26 = p0.clone();
                        f.get(&l26, "cameFrom")?
                    };
                    let l28 = rt::make::text("face");
                    f.bin(rt::BinaryOp::StrictEq, &l27, &l28)?
                }
            } else {
                l29
            }
        }) {
            rt::Value::Real(1.0_f64)
        } else {
            if rt::make::truthy(&{
                let l30 = l2.clone();
                let l31 = rt::make::text("settings");
                f.bin(rt::BinaryOp::StrictEq, &l30, &l31)?
            }) {
                {
                    let l32 = rt::Value::Real(1.0_f64);
                    f.unary(rt::UnaryOp::Neg, &l32)?
                }
            } else {
                rt::Value::Real(0.0_f64)
            }
        };
        f.put(&l33, "fromY", l34.clone())?;
        l34
    };
    let _ = {
        let l36 = p0.clone();
        let l37 = l2.clone();
        f.put(&l36, "cameFrom", l37.clone())?;
        l37
    };
    let _ = {
        let l39 = p1.clone();
        f.call(&l39, "restart", &[], false)?
    };
    let _ = {
        let l40 = p2.clone();
        f.call(&l40, "restart", &[], false)?
    };
    Ok(rt::Value::Undefined)
}

// Pages:39:17
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Pages:43:19
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "enterScreen")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:50:17
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(p0.clone());
    Ok(rt::Value::Undefined)
}

// Pages:54:19
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "enterScreen")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:63:31
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l4 = p0.clone();
        let l5 = {
            let l3 = {
                let l2 = p1.clone();
                f.peek(&l2, "translation")?
            };
            f.get(&l3, "x")?
        };
        f.put(&l4, "dx", l5.clone())?;
        l5
    };
    let _ = {
        let l9 = p0.clone();
        let l10 = {
            let l8 = {
                let l7 = p1.clone();
                f.peek(&l7, "translation")?
            };
            f.get(&l8, "y")?
        };
        f.put(&l9, "dy", l10.clone())?;
        l10
    };
    Ok(rt::Value::Undefined)
}

// Pages:67:26
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    if rt::make::truthy(&rt::Value::Bool(!rt::make::truthy(&{
        let l1 = p0.clone();
        f.get(&l1, "active")?
    }))) {
        let _ = {
            let (l2, l4) = {
                let l3 = p1.clone();
                f.look(&l3, "watch")?
            };
            let l7 = {
                let l6 = p1.clone();
                f.get(&l6, "dx")?
            };
            let l9 = {
                let l8 = p1.clone();
                f.get(&l8, "dy")?
            };
            let l5 = f.call(&l2, "swiped", &[l7, l9], false)?;
            f.still(l4)?;
            l5
        };
        let _ = {
            let l10 = p1.clone();
            let l11 = rt::Value::Real(0.0_f64);
            f.put(&l10, "dx", l11.clone())?;
            l11
        };
        let _ = {
            let l13 = p1.clone();
            let l14 = rt::Value::Real(0.0_f64);
            f.put(&l13, "dy", l14.clone())?;
            l14
        };
    } else {
        let _ = {
            let (l16, l18) = {
                let l17 = p1.clone();
                f.look(&l17, "watch")?
            };
            let l19 = f.call(&l16, "touch", &[], false)?;
            f.still(l18)?;
            l19
        };
    }
    Ok(rt::Value::Undefined)
}

// Pages:81:16
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "width")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:82:17
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "height")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:83:12
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let p2 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(
        (((1.0_f64 - f.num(o0, p0)?) * f.num(o0, p1)?) * f.num(o0, p2)?),
    ));
}

// Pages:84:12
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let p2 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(
        (((1.0_f64 - f.num(o0, p0)?) * f.num(o0, p1)?) * f.num(o0, p2)?),
    ));
}

// Pages:85:16
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((0.94_f64 + (0.06_f64 * f.num(o0, p0)?))));
}

// Pages:88:27
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:89:22
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "page")?
            };
            let l4 = rt::make::text("face");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        };
        if rt::make::truthy(&l9) {
            {
                let l7 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.peek(&l5, "watch")?
                    };
                    f.get(&l6, "face")?
                };
                let l8 = rt::Value::Real(0.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }
        } else {
            l9
        }
    });
    Ok(rt::Value::Undefined)
}

// Pages:90:20
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:91:20
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:92:20
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:93:20
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:94:20
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:97:27
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:98:22
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "page")?
            };
            let l4 = rt::make::text("face");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        };
        if rt::make::truthy(&l9) {
            {
                let l7 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.peek(&l5, "watch")?
                    };
                    f.get(&l6, "face")?
                };
                let l8 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }
        } else {
            l9
        }
    });
    Ok(rt::Value::Undefined)
}

// Pages:99:20
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:100:20
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:101:20
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:102:20
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:103:20
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:107:27
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:108:22
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("face");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:111:39
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "nextFace", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Pages:113:32
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "nextFace", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Pages:114:27
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let _ = {
        let (l3, l5) = {
            let l4 = p0.clone();
            f.look(&l4, "watch")?
        };
        let l6 = f.call(&l3, "touch", &[], false)?;
        f.still(l5)?;
        l6
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// Pages:118:27
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:119:22
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("notifications");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:120:20
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:121:20
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:122:20
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:123:20
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:124:20
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:127:27
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:128:22
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("notification");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:129:20
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:130:20
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:131:20
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:132:20
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:133:20
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:136:27
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:137:22
fn e48(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("health");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:138:20
fn e49(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:139:20
fn e50(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:140:20
fn e51(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:141:20
fn e52(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:142:20
fn e53(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:145:27
fn e54(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:146:22
fn e55(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("workout");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:147:20
fn e56(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:148:20
fn e57(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:149:20
fn e58(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:150:20
fn e59(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:151:20
fn e60(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:154:27
fn e61(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:155:22
fn e62(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("timer");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:156:20
fn e63(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:157:20
fn e64(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:158:20
fn e65(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:159:20
fn e66(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:160:20
fn e67(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:163:27
fn e68(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:164:22
fn e69(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("stopwatch");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:165:20
fn e70(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:166:20
fn e71(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:167:20
fn e72(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:168:20
fn e73(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:169:20
fn e74(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:172:27
fn e75(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:173:22
fn e76(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("music");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:174:20
fn e77(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:175:20
fn e78(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:176:20
fn e79(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:177:20
fn e80(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:178:20
fn e81(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:181:27
fn e82(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:182:22
fn e83(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("settings");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:183:20
fn e84(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:184:20
fn e85(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:185:20
fn e86(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:186:20
fn e87(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:187:20
fn e88(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:191:27
fn e89(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:192:22
fn e90(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "page")?
        };
        let l4 = rt::make::text("launcher");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// Pages:193:20
fn e91(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:194:20
fn e92(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "watch")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:195:20
fn e93(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "clock")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:196:20
fn e94(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "round")?
    });
    Ok(rt::Value::Undefined)
}

// Pages:197:20
fn e95(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "inset")?
    });
    Ok(rt::Value::Undefined)
}
