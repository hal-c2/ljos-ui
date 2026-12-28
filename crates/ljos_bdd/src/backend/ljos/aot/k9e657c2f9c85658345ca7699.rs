use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "WatchScene",
    content: [
        158, 101, 124, 47, 156, 133, 101, 131, 69, 202, 118, 153, 14, 10, 237, 98, 69, 204, 208,
        110, 247, 16, 131, 61, 222, 80, 195, 30, 195, 176, 211, 17,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "active",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "flex",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "bloom",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "dark",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "interactive",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "yaw0",
            kind: rt::Kind::Number,
            write: true,
        },
        rt::PropSite {
            name: "dragYaw",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "pitch0",
            kind: rt::Kind::Number,
            write: true,
        },
        rt::PropSite {
            name: "dragPitch",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "distance",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "pitch",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "yaw",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "glowLevel",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "crown",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "index",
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
    ],
    scripts: &[],
};

// WatchScene:54:38
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 2)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// WatchScene:58:39
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "m")?
        };
        let l4 = {
            let l3 = p0.clone();
            f.get(&l3, "m")?
        };
        let l6 = {
            let l5 = p0.clone();
            f.get(&l5, "m")?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l2, l4, l6])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:64:34
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(
        ((-9.0_f64) + ((-11.0_f64) * f.num(o0, p0)?)),
    ));
}

// WatchScene:67:5
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let mut l3 = f.argv(2);
    let mut l4 = f.argv(3);
    let mut l5 = rt::make::list([]);
    {
        let mut l6 = rt::Value::Real(0.0_f64);
        'l7: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l9 = l6.clone();
                let l10 = l4.clone();
                f.bin(rt::BinaryOp::Le, &l9, &l10)?
            }) {
                break 'l7;
            }
            'b8: {
                let mut l17 = {
                    let l15 = {
                        let l13 = {
                            let l11 = rt::Value::Real(2.0_f64);
                            let l12 = rt::Value::Real(3.141592653589793_f64);
                            f.bin(rt::BinaryOp::Mul, &l11, &l12)?
                        };
                        let l14 = l6.clone();
                        f.bin(rt::BinaryOp::Mul, &l13, &l14)?
                    };
                    let l16 = l4.clone();
                    f.bin(rt::BinaryOp::Div, &l15, &l16)?
                };
                let mut l19 = {
                    let l18 = l17.clone();
                    f.builtin(rt::Builtin::MathCos, &[l18])?
                };
                let mut l21 = {
                    let l20 = l17.clone();
                    f.builtin(rt::Builtin::MathSin, &[l20])?
                };
                let _ = {
                    let l29 = {
                        let l24 = {
                            let l22 = l1.clone();
                            let l23 = l19.clone();
                            f.bin(rt::BinaryOp::Mul, &l22, &l23)?
                        };
                        let l27 = {
                            let l25 = l1.clone();
                            let l26 = l21.clone();
                            f.bin(rt::BinaryOp::Mul, &l25, &l26)?
                        };
                        let l28 = l3.clone();
                        f.builtin(rt::Builtin::QtVector3d, &[l24, l27, l28])?
                    };
                    rt::make::push(&mut l5, l29)
                };
                let _ = {
                    let l37 = {
                        let l32 = {
                            let l30 = l2.clone();
                            let l31 = l19.clone();
                            f.bin(rt::BinaryOp::Mul, &l30, &l31)?
                        };
                        let l35 = {
                            let l33 = l2.clone();
                            let l34 = l21.clone();
                            f.bin(rt::BinaryOp::Mul, &l33, &l34)?
                        };
                        let l36 = l3.clone();
                        f.builtin(rt::Builtin::QtVector3d, &[l32, l35, l36])?
                    };
                    rt::make::push(&mut l5, l37)
                };
            }
            let _ = {
                let l38 = f.number(&l6)?;
                let l39 = l38 + 1.0;
                l6 = rt::Value::Real(l39);
                rt::Value::Real(l39)
            };
        }
    }
    return Ok(l5.clone());
    Ok(rt::Value::Undefined)
}

// WatchScene:78:5
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let mut l3 = f.argv(2);
    let mut l7 = rt::make::list([{
        let l4 = rt::Value::Real(0.0_f64);
        let l5 = rt::Value::Real(0.0_f64);
        let l6 = l2.clone();
        f.builtin(rt::Builtin::QtVector3d, &[l4, l5, l6])?
    }]);
    {
        let mut l8 = rt::Value::Real(0.0_f64);
        'l9: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l11 = l8.clone();
                let l12 = l3.clone();
                f.bin(rt::BinaryOp::Le, &l11, &l12)?
            }) {
                break 'l9;
            }
            'b10: {
                let mut l19 = {
                    let l17 = {
                        let l15 = {
                            let l13 = rt::Value::Real(2.0_f64);
                            let l14 = rt::Value::Real(3.141592653589793_f64);
                            f.bin(rt::BinaryOp::Mul, &l13, &l14)?
                        };
                        let l16 = l8.clone();
                        f.bin(rt::BinaryOp::Mul, &l15, &l16)?
                    };
                    let l18 = l3.clone();
                    f.bin(rt::BinaryOp::Div, &l17, &l18)?
                };
                let _ = {
                    let l29 = {
                        let l23 = {
                            let l21 = l1.clone();
                            let l22 = {
                                let l20 = l19.clone();
                                f.builtin(rt::Builtin::MathCos, &[l20])?
                            };
                            f.bin(rt::BinaryOp::Mul, &l21, &l22)?
                        };
                        let l27 = {
                            let l25 = l1.clone();
                            let l26 = {
                                let l24 = l19.clone();
                                f.builtin(rt::Builtin::MathSin, &[l24])?
                            };
                            f.bin(rt::BinaryOp::Mul, &l25, &l26)?
                        };
                        let l28 = l2.clone();
                        f.builtin(rt::Builtin::QtVector3d, &[l23, l27, l28])?
                    };
                    rt::make::push(&mut l7, l29)
                };
            }
            let _ = {
                let l30 = f.number(&l8)?;
                let l31 = l30 + 1.0;
                l8 = rt::Value::Real(l31);
                rt::Value::Real(l31)
            };
        }
    }
    return Ok(l7.clone());
    Ok(rt::Value::Undefined)
}

// WatchScene:88:5
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    let mut l4 = rt::make::list([{
        let l2 = rt::Value::Real(0.5_f64);
        let l3 = rt::Value::Real(0.5_f64);
        f.builtin(rt::Builtin::QtVector2d, &[l2, l3])?
    }]);
    {
        let mut l5 = rt::Value::Real(0.0_f64);
        'l6: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l8 = l5.clone();
                let l9 = l1.clone();
                f.bin(rt::BinaryOp::Le, &l8, &l9)?
            }) {
                break 'l6;
            }
            'b7: {
                let mut l16 = {
                    let l14 = {
                        let l12 = {
                            let l10 = rt::Value::Real(2.0_f64);
                            let l11 = rt::Value::Real(3.141592653589793_f64);
                            f.bin(rt::BinaryOp::Mul, &l10, &l11)?
                        };
                        let l13 = l5.clone();
                        f.bin(rt::BinaryOp::Mul, &l12, &l13)?
                    };
                    let l15 = l1.clone();
                    f.bin(rt::BinaryOp::Div, &l14, &l15)?
                };
                let _ = {
                    let l29 = {
                        let l22 = {
                            let l20 = rt::Value::Real(0.5_f64);
                            let l21 = {
                                let l18 = rt::Value::Real(0.5_f64);
                                let l19 = {
                                    let l17 = l16.clone();
                                    f.builtin(rt::Builtin::MathCos, &[l17])?
                                };
                                f.bin(rt::BinaryOp::Mul, &l18, &l19)?
                            };
                            f.bin(rt::BinaryOp::Add, &l20, &l21)?
                        };
                        let l28 = {
                            let l26 = rt::Value::Real(0.5_f64);
                            let l27 = {
                                let l24 = rt::Value::Real(0.5_f64);
                                let l25 = {
                                    let l23 = l16.clone();
                                    f.builtin(rt::Builtin::MathSin, &[l23])?
                                };
                                f.bin(rt::BinaryOp::Mul, &l24, &l25)?
                            };
                            f.bin(rt::BinaryOp::Add, &l26, &l27)?
                        };
                        f.builtin(rt::Builtin::QtVector2d, &[l22, l28])?
                    };
                    rt::make::push(&mut l4, l29)
                };
            }
            let _ = {
                let l30 = f.number(&l5)?;
                let l31 = l30 + 1.0;
                l5 = rt::Value::Real(l31);
                rt::Value::Real(l31)
            };
        }
    }
    return Ok(l4.clone());
    Ok(rt::Value::Undefined)
}

// WatchScene:96:5
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    return Ok({
        let l6 = {
            let l4 = {
                let l3 = l1.clone();
                f.get(&l3, "r")?
            };
            let l5 = l2.clone();
            f.bin(rt::BinaryOp::Mul, &l4, &l5)?
        };
        let l10 = {
            let l8 = {
                let l7 = l1.clone();
                f.get(&l7, "g")?
            };
            let l9 = l2.clone();
            f.bin(rt::BinaryOp::Mul, &l8, &l9)?
        };
        let l14 = {
            let l12 = {
                let l11 = l1.clone();
                f.get(&l11, "b")?
            };
            let l13 = l2.clone();
            f.bin(rt::BinaryOp::Mul, &l12, &l13)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l6, l10, l14])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:106:22
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// WatchScene:108:24
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        0.4_f64
    } else {
        0.25_f64
    }));
}

// WatchScene:117:20
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok(rt::Value::Real(rt::js::bit_or(
        rt::js::bit_or(1.0_f64, 2.0_f64),
        4.0_f64,
    )));
}

// WatchScene:125:18
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 4)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// WatchScene:128:26
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 2)?;
    let o1 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 5)?;
    let p2 = f.prop(o1, 6)?;
    let p3 = f.prop(o0, 7)?;
    let p4 = f.prop(o1, 8)?;
    if f.bool(o0, p0)? {
        let _ = {
            let l1 = f.num(o1, p2)?;
            f.set(o0, p1, rt::Value::Real(l1))?;
            l1
        };
        let _ = {
            let l2 = f.num(o1, p4)?;
            f.set(o0, p3, rt::Value::Real(l2))?;
            l2
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// WatchScene:134:31
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let mut l1 = f.argv(0);
    if rt::make::truthy(&rt::Value::Bool(!rt::make::truthy(&{
        let l2 = p0.clone();
        f.get(&l2, "active")?
    }))) {
        let _ = rt::Value::Undefined;
        return Ok(rt::Value::Undefined);
    } else {
    }
    let _ = {
        let l10 = p1.clone();
        let l11 = {
            let l8 = {
                let l3 = p0.clone();
                f.get(&l3, "yaw0")?
            };
            let l9 = {
                let l6 = {
                    let l5 = {
                        let l4 = p0.clone();
                        f.peek(&l4, "translation")?
                    };
                    f.get(&l5, "x")?
                };
                let l7 = rt::Value::Real(0.45_f64);
                f.bin(rt::BinaryOp::Mul, &l6, &l7)?
            };
            f.bin(rt::BinaryOp::Add, &l8, &l9)?
        };
        f.put(&l10, "dragYaw", l11.clone())?;
        l11
    };
    let mut l20 = {
        let l18 = {
            let l13 = p0.clone();
            f.get(&l13, "pitch0")?
        };
        let l19 = {
            let l16 = {
                let l15 = {
                    let l14 = p0.clone();
                    f.peek(&l14, "translation")?
                };
                f.get(&l15, "y")?
            };
            let l17 = rt::Value::Real(0.3_f64);
            f.bin(rt::BinaryOp::Mul, &l16, &l17)?
        };
        f.bin(rt::BinaryOp::Add, &l18, &l19)?
    };
    let _ = {
        let l32 = p1.clone();
        let l33 = {
            let l25 = {
                let l23 = {
                    let l21 = rt::Value::Real(70.0_f64);
                    f.unary(rt::UnaryOp::Neg, &l21)?
                };
                let l24 = {
                    let l22 = p1.clone();
                    f.get(&l22, "pitch")?
                };
                f.bin(rt::BinaryOp::Sub, &l23, &l24)?
            };
            let l31 = {
                let l29 = {
                    let l27 = rt::Value::Real(70.0_f64);
                    let l28 = {
                        let l26 = p1.clone();
                        f.get(&l26, "pitch")?
                    };
                    f.bin(rt::BinaryOp::Sub, &l27, &l28)?
                };
                let l30 = l20.clone();
                f.builtin(rt::Builtin::MathMin, &[l29, l30])?
            };
            f.builtin(rt::Builtin::MathMax, &[l25, l31])?
        };
        f.put(&l32, "dragPitch", l33.clone())?;
        l33
    };
    Ok(rt::Value::Undefined)
}

// WatchScene:144:12
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 9)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// WatchScene:155:21
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        2.6_f64
    } else {
        1.8_f64
    }));
}

// WatchScene:160:16
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::String(if f.bool(o0, p0)? {
        rt::Atom::from("#7fb4d8")
    } else {
        rt::Atom::from("#ffffff")
    }));
}

// WatchScene:161:21
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        1.3_f64
    } else {
        0.9_f64
    }));
}

// WatchScene:166:16
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::String(if f.bool(o0, p0)? {
        rt::Atom::from("#b04aa8")
    } else {
        rt::Atom::from("#ffffff")
    }));
}

// WatchScene:167:21
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        0.55_f64
    } else {
        0.4_f64
    }));
}

// WatchScene:171:16
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 3)?;
    return Ok(rt::Value::String(if f.bool(o0, p0)? {
        rt::Atom::from("#3a5a7a")
    } else {
        rt::Atom::from("#ffffff")
    }));
}

// WatchScene:176:26
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 10)?;
    let p1 = f.prop(o0, 8)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? + f.num(o0, p1)?)));
}

// WatchScene:179:30
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 11)?;
    let p1 = f.prop(o0, 6)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? + f.num(o0, p1)?)));
}

// WatchScene:183:24
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:187:24
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:195:32
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "screenR")?
        };
        let l5 = {
            let l4 = p0.clone();
            f.get(&l4, "screenZ")?
        };
        let l6 = rt::Value::Real(96.0_f64);
        f.call(&l1, "disc", &[l3, l5, l6], true)?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:196:27
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l2 = rt::Value::Real(96.0_f64);
        f.call(&l1, "discUv", &[l2], true)?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:206:37
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "face")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:208:37
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "screenLevel")?
        };
        let l4 = {
            let l3 = p0.clone();
            f.get(&l3, "screenLevel")?
        };
        let l6 = {
            let l5 = p0.clone();
            f.get(&l5, "screenLevel")?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l2, l4, l6])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:219:32
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l2 = rt::Value::Real(21.58_f64);
        let l3 = rt::Value::Real(21.92_f64);
        let l4 = rt::Value::Real(4.3_f64);
        let l5 = rt::Value::Real(96.0_f64);
        f.call(&l1, "annulus", &[l2, l3, l4, l5], true)?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:224:37
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "edgeTint")?
        };
        let l7 = {
            let l5 = rt::Value::Real(4.0_f64);
            let l6 = {
                let l4 = p0.clone();
                f.get(&l4, "glowLevel")?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        f.call(&l1, "glow", &[l3, l7], true)?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:235:24
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l3 = {
            let l1 = rt::Value::Real(22.45_f64);
            let l2 = rt::Value::Real(50.0_f64);
            f.bin(rt::BinaryOp::Div, &l1, &l2)?
        };
        let l6 = {
            let l4 = rt::Value::Real(0.7_f64);
            let l5 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Div, &l4, &l5)?
        };
        let l9 = {
            let l7 = rt::Value::Real(22.45_f64);
            let l8 = rt::Value::Real(50.0_f64);
            f.bin(rt::BinaryOp::Div, &l7, &l8)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l3, l6, l9])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:238:37
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "edgeTint")?
        };
        let l7 = {
            let l5 = rt::Value::Real(2.5_f64);
            let l6 = {
                let l4 = p0.clone();
                f.get(&l4, "glowLevel")?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        f.call(&l1, "glow", &[l3, l7], true)?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:242:27
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(14.83_f64);
        let l2 = rt::Value::Real(19.6_f64);
        let l4 = {
            let l3 = rt::Value::Real(1.4_f64);
            f.unary(rt::UnaryOp::Neg, &l3)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l4])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:243:23
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(0.08_f64);
        let l2 = rt::Value::Real(6.4_f64);
        let l3 = rt::Value::Real(0.32_f64);
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l3])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:244:23
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "edgeTint")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:245:24
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 12)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// WatchScene:248:27
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l2 = {
            let l1 = rt::Value::Real(14.83_f64);
            f.unary(rt::UnaryOp::Neg, &l1)?
        };
        let l3 = rt::Value::Real(19.6_f64);
        let l5 = {
            let l4 = rt::Value::Real(1.4_f64);
            f.unary(rt::UnaryOp::Neg, &l4)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l2, l3, l5])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:249:23
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(0.08_f64);
        let l2 = rt::Value::Real(6.4_f64);
        let l3 = rt::Value::Real(0.32_f64);
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l3])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:250:23
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "edgeTint")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:251:24
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 12)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// WatchScene:254:27
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(14.83_f64);
        let l3 = {
            let l2 = rt::Value::Real(19.6_f64);
            f.unary(rt::UnaryOp::Neg, &l2)?
        };
        let l5 = {
            let l4 = rt::Value::Real(1.4_f64);
            f.unary(rt::UnaryOp::Neg, &l4)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l1, l3, l5])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:255:23
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(0.08_f64);
        let l2 = rt::Value::Real(6.4_f64);
        let l3 = rt::Value::Real(0.32_f64);
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l3])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:256:23
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "edgeTint")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:257:24
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 12)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// WatchScene:260:27
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l2 = {
            let l1 = rt::Value::Real(14.83_f64);
            f.unary(rt::UnaryOp::Neg, &l1)?
        };
        let l4 = {
            let l3 = rt::Value::Real(19.6_f64);
            f.unary(rt::UnaryOp::Neg, &l3)?
        };
        let l6 = {
            let l5 = rt::Value::Real(1.4_f64);
            f.unary(rt::UnaryOp::Neg, &l5)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l2, l4, l6])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:261:23
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(0.08_f64);
        let l2 = rt::Value::Real(6.4_f64);
        let l3 = rt::Value::Real(0.32_f64);
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l3])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:262:23
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "edgeTint")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:263:24
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 12)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// WatchScene:268:27
fn e48(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(22.6_f64);
        let l2 = rt::Value::Real(0.0_f64);
        let l4 = {
            let l3 = rt::Value::Real(0.3_f64);
            f.unary(rt::UnaryOp::Neg, &l3)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l1, l2, l4])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:269:34
fn e49(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 13)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// WatchScene:272:28
fn e50(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:280:28
fn e51(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l3 = {
            let l1 = rt::Value::Real(3.0_f64);
            let l2 = rt::Value::Real(50.0_f64);
            f.bin(rt::BinaryOp::Div, &l1, &l2)?
        };
        let l6 = {
            let l4 = rt::Value::Real(0.25_f64);
            let l5 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Div, &l4, &l5)?
        };
        let l9 = {
            let l7 = rt::Value::Real(3.0_f64);
            let l8 = rt::Value::Real(50.0_f64);
            f.bin(rt::BinaryOp::Div, &l7, &l8)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l3, l6, l9])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:283:41
fn e52(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "accentTint")?
        };
        let l7 = {
            let l5 = rt::Value::Real(4.0_f64);
            let l6 = {
                let l4 = p0.clone();
                f.get(&l4, "glowLevel")?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        f.call(&l1, "glow", &[l3, l7], true)?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:289:27
fn e53(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l8 = {
            let l6 = rt::Value::Real(19.53_f64);
            let l7 = {
                let l4 = {
                    let l1 = rt::Value::Real(0.866_f64);
                    let l2 = rt::Value::Real(0.6_f64);
                    f.bin(rt::BinaryOp::Mul, &l1, &l2)?
                };
                let l5 = {
                    let l3 = p0.clone();
                    f.get(&l3, "press")?
                };
                f.bin(rt::BinaryOp::Mul, &l4, &l5)?
            };
            f.bin(rt::BinaryOp::Sub, &l6, &l7)?
        };
        let l17 = {
            let l15 = {
                let l9 = rt::Value::Real(11.27_f64);
                f.unary(rt::UnaryOp::Neg, &l9)?
            };
            let l16 = {
                let l13 = {
                    let l10 = rt::Value::Real(0.5_f64);
                    let l11 = rt::Value::Real(0.6_f64);
                    f.bin(rt::BinaryOp::Mul, &l10, &l11)?
                };
                let l14 = {
                    let l12 = p0.clone();
                    f.get(&l12, "press")?
                };
                f.bin(rt::BinaryOp::Mul, &l13, &l14)?
            };
            f.bin(rt::BinaryOp::Add, &l15, &l16)?
        };
        let l19 = {
            let l18 = rt::Value::Real(0.3_f64);
            f.unary(rt::UnaryOp::Neg, &l18)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l8, l17, l19])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:293:28
fn e54(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:304:31
fn e55(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::Value::Real(0.0_f64);
        let l6 = if rt::make::truthy(&{
            let l3 = {
                let l2 = p0.clone();
                f.get(&l2, "index")?
            };
            let l4 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            rt::Value::Real(24.0_f64)
        } else {
            {
                let l5 = rt::Value::Real(24.0_f64);
                f.unary(rt::UnaryOp::Neg, &l5)?
            }
        };
        let l8 = {
            let l7 = rt::Value::Real(1.2_f64);
            f.unary(rt::UnaryOp::Neg, &l7)?
        };
        f.builtin(rt::Builtin::QtVector3d, &[l1, l6, l8])?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:305:38
fn e56(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(1, 0)?;
    let p0 = f.prop(o0, 14)?;
    return Ok(rt::Value::Real(if (f.num(o0, p0)? == 0.0_f64) {
        0.0_f64
    } else {
        180.0_f64
    }));
}

// WatchScene:307:42
fn e57(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:308:81
fn e58(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:310:32
fn e59(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "linkPitch")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:311:46
fn e60(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:312:85
fn e61(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:314:36
fn e62(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "linkPitch")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:315:50
fn e63(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:316:89
fn e64(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:318:40
fn e65(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "linkPitch")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:319:54
fn e66(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:320:93
fn e67(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:322:44
fn e68(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "linkPitch")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:323:58
fn e69(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:324:97
fn e70(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:326:48
fn e71(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "linkPitch")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:327:62
fn e72(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:328:101
fn e73(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:330:52
fn e74(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "linkPitch")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:331:66
fn e75(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bend")?
    });
    Ok(rt::Value::Undefined)
}

// WatchScene:332:105
fn e76(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "metre")?
    });
    Ok(rt::Value::Undefined)
}
