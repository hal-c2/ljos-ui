use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "MusicPage",
    content: [
        141, 100, 210, 187, 160, 111, 158, 115, 124, 59, 168, 210, 92, 213, 47, 35, 192, 154, 214,
        16, 16, 7, 160, 63, 233, 154, 172, 32, 241, 86, 159, 153,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "cy",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "dial",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "volumeRadius",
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
    ],
    scripts: &["logic/watch.ts"],
};

// MusicPage:12:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l4 = {
            let l3 = p0.clone();
            f.get(&l3, "height")?
        };
        f.builtin(rt::Builtin::MathMin, &[l2, l4])?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:15:34
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "s")?
                };
                let l4 = rt::Value::Real(16.0_f64);
                f.bin(rt::BinaryOp::Sub, &l3, &l4)?
            }
        } else {
            {
                let l8 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.get(&l5, "width")?
                    };
                    let l7 = rt::Value::Real(60.0_f64);
                    f.bin(rt::BinaryOp::Sub, &l6, &l7)?
                };
                let l12 = {
                    let l10 = {
                        let l9 = p0.clone();
                        f.get(&l9, "height")?
                    };
                    let l11 = rt::Value::Real(240.0_f64);
                    f.bin(rt::BinaryOp::Sub, &l10, &l11)?
                };
                f.builtin(rt::Builtin::MathMin, &[l8, l12])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:16:32
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "height")?
                };
                let l4 = rt::Value::Real(2.0_f64);
                f.bin(rt::BinaryOp::Div, &l3, &l4)?
            }
        } else {
            {
                let l8 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.get(&l5, "height")?
                    };
                    let l7 = rt::Value::Real(2.0_f64);
                    f.bin(rt::BinaryOp::Div, &l6, &l7)?
                };
                let l9 = rt::Value::Real(70.0_f64);
                f.bin(rt::BinaryOp::Add, &l8, &l9)?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:19:42
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            {
                let l5 = {
                    let l3 = {
                        let l2 = p0.clone();
                        f.get(&l2, "dial")?
                    };
                    let l4 = rt::Value::Real(2.0_f64);
                    f.bin(rt::BinaryOp::Div, &l3, &l4)?
                };
                let l6 = rt::Value::Real(26.0_f64);
                f.bin(rt::BinaryOp::Sub, &l5, &l6)?
            }
        } else {
            {
                let l10 = {
                    let l8 = {
                        let l7 = p0.clone();
                        f.get(&l7, "dial")?
                    };
                    let l9 = rt::Value::Real(2.0_f64);
                    f.bin(rt::BinaryOp::Div, &l8, &l9)?
                };
                let l11 = rt::Value::Real(18.0_f64);
                f.bin(rt::BinaryOp::Add, &l10, &l11)?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:23:12
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l5 = {
            let l3 = {
                let l1 = p0.clone();
                f.get(&l1, "width")?
            };
            let l4 = {
                let l2 = p0.clone();
                f.get(&l2, "dial")?
            };
            f.bin(rt::BinaryOp::Sub, &l3, &l4)?
        };
        let l6 = rt::Value::Real(2.0_f64);
        f.bin(rt::BinaryOp::Div, &l5, &l6)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:24:12
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(
        (f.num(o0, p0)? - (f.num(o0, p1)? / 2.0_f64)),
    ));
}

// MusicPage:25:16
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:26:17
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "width")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:27:16
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:29:15
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:30:16
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l6 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "position")?
        };
        let l7 = {
            let l5 = {
                let l4 = {
                    let l3 = p0.clone();
                    f.peek(&l3, "watch")?
                };
                f.peek(&l4, "nowPlaying")?
            };
            f.get(&l5, "seconds")?
        };
        f.bin(rt::BinaryOp::Div, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:31:14
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "playing")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:36:23
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:38:26
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "track")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:43:26
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l3 = rt::Value::Real(2.0_f64);
        f.bin(rt::BinaryOp::Div, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:44:26
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:45:26
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:46:26
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:52:26
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:57:26
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "width")?
        };
        let l3 = rt::Value::Real(2.0_f64);
        f.bin(rt::BinaryOp::Div, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:58:26
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:59:26
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:60:26
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(f.num(o0, p0)?));
}

// MusicPage:62:29
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l6 = {
            let l4 = {
                let l1 = rt::Value::Real(60.0_f64);
                f.unary(rt::UnaryOp::Neg, &l1)?
            };
            let l5 = {
                let l3 = {
                    let l2 = p0.clone();
                    f.peek(&l2, "watch")?
                };
                f.get(&l3, "volume")?
            };
            f.bin(rt::BinaryOp::Mul, &l4, &l5)?
        };
        let l7 = rt::Value::Real(10.0_f64);
        f.bin(rt::BinaryOp::Div, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:67:23
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:70:33
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = rt::make::text("{0} of 10");
        let l2 = rt::make::text("");
        let l3 = rt::make::text("{0} of 10");
        let l4 = rt::make::text("0");
        let l7 = {
            let l6 = {
                let l5 = p0.clone();
                f.peek(&l5, "watch")?
            };
            f.get(&l6, "volume")?
        };
        f.builtin(rt::Builtin::Message, &[l1, l2, l3, l4, l7])?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:74:16
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:75:12
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(64.0_f64)
        } else {
            rt::Value::Real(44.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:80:12
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "inset")?
        };
        let l3 = rt::Value::Real(20.0_f64);
        f.bin(rt::BinaryOp::Add, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:81:16
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
                let l4 = rt::Value::Real(20.0_f64);
                f.bin(rt::BinaryOp::Add, &l3, &l4)?
            };
            f.bin(rt::BinaryOp::Mul, &l5, &l6)?
        };
        f.bin(rt::BinaryOp::Sub, &l7, &l8)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:82:12
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(112.0_f64)
        } else {
            rt::Value::Real(96.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:83:15
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.peek(&l2, "nowPlaying")?
        };
        f.get(&l3, "title")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:84:16
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:92:35
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:93:22
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:95:15
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.peek(&l2, "nowPlaying")?
        };
        f.get(&l3, "artist")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:96:16
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:100:35
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:101:22
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:103:15
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l14 = {
            let l6 = {
                let l5 = {
                    let l3 = {
                        let l2 = {
                            let l1 = p1.clone();
                            f.peek(&l1, "watch")?
                        };
                        f.get(&l2, "position")?
                    };
                    let l4 = rt::Value::Real(1000.0_f64);
                    f.bin(rt::BinaryOp::Mul, &l3, &l4)?
                };
                s0_f5(f, &[l5])?
            };
            let l7 = rt::make::text(" / ");
            f.bin(rt::BinaryOp::Add, &l6, &l7)?
        };
        let l15 = {
            let l13 = {
                let l11 = {
                    let l10 = {
                        let l9 = {
                            let l8 = p1.clone();
                            f.peek(&l8, "watch")?
                        };
                        f.peek(&l9, "nowPlaying")?
                    };
                    f.get(&l10, "seconds")?
                };
                let l12 = rt::Value::Real(1000.0_f64);
                f.bin(rt::BinaryOp::Mul, &l11, &l12)?
            };
            s0_f5(f, &[l13])?
        };
        f.bin(rt::BinaryOp::Add, &l14, &l15)?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:104:16
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:110:35
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:111:33
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:112:39
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(74.0_f64)
        } else {
            rt::Value::Real(70.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:116:20
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:119:24
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l6 = {
            let l5 = rt::Value::Real(1.0_f64);
            f.unary(rt::UnaryOp::Neg, &l5)?
        };
        let l4 = f.call(&l1, "skip", &[l6], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// MusicPage:124:20
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:125:19
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// MusicPage:126:20
fn e48(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "playing")?
        }) {
            rt::make::text("pause")
        } else {
            rt::make::text("play")
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:128:19
fn e49(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "playing")?
        }) {
            {
                let l3 = rt::make::text("Pause");
                let l4 = rt::make::text("");
                let l5 = rt::make::text("Pause");
                let l6 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l3, l4, l5, l6])?
            }
        } else {
            {
                let l7 = rt::make::text("Play");
                let l8 = rt::make::text("");
                let l9 = rt::make::text("Play");
                let l10 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l7, l8, l9, l10])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// MusicPage:130:24
fn e50(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = if rt::make::truthy(&{
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "playing")?
    }) {
        {
            let (l3, l5) = {
                let l4 = p0.clone();
                f.look(&l4, "watch")?
            };
            let l6 = f.call(&l3, "pause", &[], false)?;
            f.still(l5)?;
            l6
        }
    } else {
        {
            let (l7, l9) = {
                let l8 = p0.clone();
                f.look(&l8, "watch")?
            };
            let l10 = f.call(&l7, "play", &[], false)?;
            f.still(l9)?;
            l10
        }
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// MusicPage:134:20
fn e51(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// MusicPage:137:24
fn e52(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l5 = rt::Value::Real(1.0_f64);
        let l4 = f.call(&l1, "skip", &[l5], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l4 = {
        let l3 = l1.clone();
        f.builtin(rt::Builtin::MathAbs, &[l3])?
    };
    let mut l6 = {
        let l5 = l2.clone();
        f.builtin(rt::Builtin::MathAbs, &[l5])?
    };
    if rt::make::truthy(&{
        let l9 = {
            let l7 = l4.clone();
            let l8 = l6.clone();
            f.builtin(rt::Builtin::MathMax, &[l7, l8])?
        };
        let l10 = rt::Value::Real(48.0_f64);
        f.bin(rt::BinaryOp::Lt, &l9, &l10)?
    }) {
        return Ok(rt::make::text("none"));
    } else {
    }
    if rt::make::truthy(&{
        let l11 = l4.clone();
        let l12 = l6.clone();
        f.bin(rt::BinaryOp::Gt, &l11, &l12)?
    }) {
        return Ok(
            if rt::make::truthy(&{
                let l13 = l1.clone();
                let l14 = rt::Value::Real(0.0_f64);
                f.bin(rt::BinaryOp::Lt, &l13, &l14)?
            }) {
                rt::make::text("left")
            } else {
                rt::make::text("right")
            },
        );
    } else {
    }
    return Ok(
        if rt::make::truthy(&{
            let l15 = l2.clone();
            let l16 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::Lt, &l15, &l16)?
        }) {
            rt::make::text("up")
        } else {
            rt::make::text("down")
        },
    );
    Ok(rt::Value::Undefined)
}

fn s0_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    if rt::make::truthy(&{
        let l3 = l2.clone();
        let l4 = rt::make::text("none");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    }) {
        return Ok(l1.clone());
    } else {
    }
    if rt::make::truthy(&{
        let l5 = l1.clone();
        let l6 = rt::make::text("face");
        f.bin(rt::BinaryOp::StrictEq, &l5, &l6)?
    }) {
        return Ok(
            if rt::make::truthy(&{
                let l7 = l2.clone();
                let l8 = rt::make::text("up");
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }) {
                rt::make::text("notifications")
            } else {
                if rt::make::truthy(&{
                    let l9 = l2.clone();
                    let l10 = rt::make::text("down");
                    f.bin(rt::BinaryOp::StrictEq, &l9, &l10)?
                }) {
                    rt::make::text("settings")
                } else {
                    if rt::make::truthy(&{
                        let l11 = l2.clone();
                        let l12 = rt::make::text("left");
                        f.bin(rt::BinaryOp::StrictEq, &l11, &l12)?
                    }) {
                        rt::make::text("launcher")
                    } else {
                        rt::make::text("face")
                    }
                }
            },
        );
    } else {
    }
    if rt::make::truthy(&{
        let l13 = l2.clone();
        let l14 = rt::make::text("right");
        f.bin(rt::BinaryOp::StrictEq, &l13, &l14)?
    }) {
        return Ok({
            let l15 = l1.clone();
            s0_f2(f, &[l15])?
        });
    } else {
    }
    if rt::make::truthy(&{
        let l20 = {
            let l16 = l1.clone();
            let l17 = rt::make::text("notifications");
            f.bin(rt::BinaryOp::StrictEq, &l16, &l17)?
        };
        if rt::make::truthy(&l20) {
            {
                let l18 = l2.clone();
                let l19 = rt::make::text("down");
                f.bin(rt::BinaryOp::StrictEq, &l18, &l19)?
            }
        } else {
            l20
        }
    }) {
        return Ok(rt::make::text("face"));
    } else {
    }
    if rt::make::truthy(&{
        let l25 = {
            let l21 = l1.clone();
            let l22 = rt::make::text("settings");
            f.bin(rt::BinaryOp::StrictEq, &l21, &l22)?
        };
        if rt::make::truthy(&l25) {
            {
                let l23 = l2.clone();
                let l24 = rt::make::text("up");
                f.bin(rt::BinaryOp::StrictEq, &l23, &l24)?
            }
        } else {
            l25
        }
    }) {
        return Ok(rt::make::text("face"));
    } else {
    }
    return Ok(l1.clone());
    Ok(rt::Value::Undefined)
}

fn s0_f2(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(
        if rt::make::truthy(&{
            let l2 = l1.clone();
            let l3 = rt::make::text("notification");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            rt::make::text("notifications")
        } else {
            rt::make::text("face")
        },
    );
    Ok(rt::Value::Undefined)
}

fn s0_f3(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = args.get(2).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l4 = l2.clone();
        let l7 = {
            let l5 = l3.clone();
            let l6 = l1.clone();
            f.builtin(rt::Builtin::MathMin, &[l5, l6])?
        };
        f.builtin(rt::Builtin::MathMax, &[l4, l7])?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f4(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(
        if rt::make::truthy(&{
            let l2 = l1.clone();
            let l3 = rt::Value::Real(10.0_f64);
            f.bin(rt::BinaryOp::Lt, &l2, &l3)?
        }) {
            {
                let l4 = rt::make::text("0");
                let l5 = l1.clone();
                f.bin(rt::BinaryOp::Add, &l4, &l5)?
            }
        } else {
            {
                let l6 = rt::make::text("");
                let l7 = l1.clone();
                f.bin(rt::BinaryOp::Add, &l6, &l7)?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

fn s0_f5(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l7 = {
        let l6 = {
            let l4 = {
                let l2 = rt::Value::Real(0.0_f64);
                let l3 = l1.clone();
                f.builtin(rt::Builtin::MathMax, &[l2, l3])?
            };
            let l5 = rt::Value::Real(1000.0_f64);
            f.bin(rt::BinaryOp::Div, &l4, &l5)?
        };
        f.builtin(rt::Builtin::MathFloor, &[l6])?
    };
    let mut l11 = {
        let l10 = {
            let l8 = l7.clone();
            let l9 = rt::Value::Real(3600.0_f64);
            f.bin(rt::BinaryOp::Div, &l8, &l9)?
        };
        f.builtin(rt::Builtin::MathFloor, &[l10])?
    };
    let mut l17 = {
        let l16 = {
            let l14 = {
                let l12 = l7.clone();
                let l13 = rt::Value::Real(3600.0_f64);
                f.bin(rt::BinaryOp::Rem, &l12, &l13)?
            };
            let l15 = rt::Value::Real(60.0_f64);
            f.bin(rt::BinaryOp::Div, &l14, &l15)?
        };
        f.builtin(rt::Builtin::MathFloor, &[l16])?
    };
    return Ok({
        let l31 = {
            let l26 = if rt::make::truthy(&{
                let l18 = l11.clone();
                let l19 = rt::Value::Real(0.0_f64);
                f.bin(rt::BinaryOp::Gt, &l18, &l19)?
            }) {
                {
                    let l23 = {
                        let l20 = l11.clone();
                        let l21 = rt::make::text(":");
                        f.bin(rt::BinaryOp::Add, &l20, &l21)?
                    };
                    let l24 = {
                        let l22 = l17.clone();
                        s0_f4(f, &[l22])?
                    };
                    f.bin(rt::BinaryOp::Add, &l23, &l24)?
                }
            } else {
                {
                    let l25 = l17.clone();
                    s0_f4(f, &[l25])?
                }
            };
            let l27 = rt::make::text(":");
            f.bin(rt::BinaryOp::Add, &l26, &l27)?
        };
        let l32 = {
            let l30 = {
                let l28 = l7.clone();
                let l29 = rt::Value::Real(60.0_f64);
                f.bin(rt::BinaryOp::Rem, &l28, &l29)?
            };
            s0_f4(f, &[l30])?
        };
        f.bin(rt::BinaryOp::Add, &l31, &l32)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f6(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l7 = {
        let l6 = {
            let l4 = {
                let l2 = rt::Value::Real(0.0_f64);
                let l3 = l1.clone();
                f.builtin(rt::Builtin::MathMax, &[l2, l3])?
            };
            let l5 = rt::Value::Real(100.0_f64);
            f.bin(rt::BinaryOp::Div, &l4, &l5)?
        };
        f.builtin(rt::Builtin::MathFloor, &[l6])?
    };
    return Ok({
        let l15 = {
            let l11 = {
                let l10 = {
                    let l8 = l7.clone();
                    let l9 = rt::Value::Real(100.0_f64);
                    f.bin(rt::BinaryOp::Mul, &l8, &l9)?
                };
                s0_f5(f, &[l10])?
            };
            let l12 = rt::make::text(".");
            f.bin(rt::BinaryOp::Add, &l11, &l12)?
        };
        let l16 = {
            let l13 = l7.clone();
            let l14 = rt::Value::Real(10.0_f64);
            f.bin(rt::BinaryOp::Rem, &l13, &l14)?
        };
        f.bin(rt::BinaryOp::Add, &l15, &l16)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f7(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l6 = {
            let l3 = l1.clone();
            let l4 = rt::make::text(":");
            f.bin(rt::BinaryOp::Add, &l3, &l4)?
        };
        let l7 = {
            let l5 = l2.clone();
            s0_f4(f, &[l5])?
        };
        f.bin(rt::BinaryOp::Add, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f8(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l2 = l1.clone();
        s0_f4(f, &[l2])?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f9(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = args.get(1).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = rt::make::list([]);
    {
        let mut l7 = {
            let l5 = {
                let l4 = l1.clone();
                f.script().get(&l4, "length")?
            };
            let l6 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Sub, &l5, &l6)?
        };
        'l8: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l15 = {
                    let l10 = l7.clone();
                    let l11 = rt::Value::Real(0.0_f64);
                    f.bin(rt::BinaryOp::Ge, &l10, &l11)?
                };
                if rt::make::truthy(&l15) {
                    {
                        let l13 = {
                            let l12 = l3.clone();
                            f.script().get(&l12, "length")?
                        };
                        let l14 = l2.clone();
                        f.bin(rt::BinaryOp::Lt, &l13, &l14)?
                    }
                } else {
                    l15
                }
            }) {
                break 'l8;
            }
            'b9: {
                let _ = {
                    let l19 = {
                        let l18 = {
                            let l16 = l1.clone();
                            let l17 = l7.clone();
                            f.script().index(&l16, &l17)?
                        };
                        if rt::make::nullish(&l18) {
                            rt::Value::Real(0.0_f64)
                        } else {
                            l18
                        }
                    };
                    rt::make::push(&mut l3, l19)
                };
            }
            let _ = {
                let l20 = f.number(&l7)?;
                let l21 = l20 - 1.0;
                l7 = rt::Value::Real(l21);
                rt::Value::Real(l20)
            };
        }
    }
    return Ok(l3.clone());
    Ok(rt::Value::Undefined)
}

fn s0_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([
        rt::make::record([
            ("page", rt::make::text("health")),
            ("glyph", rt::make::text("heart")),
        ]),
        rt::make::record([
            ("page", rt::make::text("workout")),
            ("glyph", rt::make::text("run")),
        ]),
        rt::make::record([
            ("page", rt::make::text("timer")),
            ("glyph", rt::make::text("timer")),
        ]),
        rt::make::record([
            ("page", rt::make::text("stopwatch")),
            ("glyph", rt::make::text("stopwatch")),
        ]),
        rt::make::record([
            ("page", rt::make::text("music")),
            ("glyph", rt::make::text("music")),
        ]),
        rt::make::record([
            ("page", rt::make::text("settings")),
            ("glyph", rt::make::text("gear")),
        ]),
        rt::make::record([
            ("page", rt::make::text("notifications")),
            ("glyph", rt::make::text("bell")),
        ]),
    ]))
}
