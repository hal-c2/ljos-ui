use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "TimerPage",
    content: [
        156, 196, 147, 199, 86, 127, 33, 62, 12, 197, 121, 60, 99, 254, 151, 20, 177, 142, 137,
        233, 204, 236, 207, 62, 239, 117, 213, 49, 129, 128, 139, 234,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "remaining",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "ringing",
            kind: rt::Kind::Bool,
            write: false,
        },
        rt::PropSite {
            name: "total",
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
    ],
    scripts: &["logic/watch.ts"],
};

// TimerPage:12:35
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "timerMinutes")?
        };
        let l4 = rt::Value::Real(60000.0_f64);
        f.bin(rt::BinaryOp::Mul, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:13:39
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("set");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l5 = p0.clone();
                f.get(&l5, "total")?
            }
        } else {
            {
                let l7 = {
                    let l6 = p0.clone();
                    f.peek(&l6, "watch")?
                };
                f.get(&l7, "timerLeft")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:14:37
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "timerState")?
        };
        let l4 = rt::make::text("ringing");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:16:40
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real(rt::js::floor(
        (rt::js::max(0.0_f64, f.num(o0, p0)?) / 1000.0_f64),
    )));
}

// TimerPage:19:27
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:20:16
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            {
                let l6 = {
                    let l3 = {
                        let l2 = p0.clone();
                        f.get(&l2, "width")?
                    };
                    let l5 = {
                        let l4 = p0.clone();
                        f.get(&l4, "height")?
                    };
                    f.builtin(rt::Builtin::MathMin, &[l3, l5])?
                };
                let l7 = rt::Value::Real(16.0_f64);
                f.bin(rt::BinaryOp::Sub, &l6, &l7)?
            }
        } else {
            {
                let l11 = {
                    let l9 = {
                        let l8 = p0.clone();
                        f.get(&l8, "width")?
                    };
                    let l10 = rt::Value::Real(30.0_f64);
                    f.bin(rt::BinaryOp::Sub, &l9, &l10)?
                };
                let l15 = {
                    let l13 = {
                        let l12 = p0.clone();
                        f.get(&l12, "height")?
                    };
                    let l14 = rt::Value::Real(230.0_f64);
                    f.bin(rt::BinaryOp::Sub, &l13, &l14)?
                };
                f.builtin(rt::Builtin::MathMin, &[l11, l15])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:21:17
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "width")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:22:16
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:24:15
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ringing")?
        }) {
            {
                let l3 = {
                    let l2 = p0.clone();
                    f.peek(&l2, "theme")?
                };
                f.get(&l3, "amber")?
            }
        } else {
            {
                let l5 = {
                    let l4 = p0.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "cyan")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:25:16
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    let p1 = f.prop(o0, 0)?;
    let p2 = f.prop(o0, 2)?;
    return Ok(rt::Value::Real(if f.bool(o0, p0)? {
        1.0_f64
    } else {
        (f.num(o0, p1)? / rt::js::max(1.0_f64, f.num(o0, p2)?))
    }));
}

// TimerPage:26:14
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l6 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("running");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        };
        if rt::make::truthy(&l6) {
            l6
        } else {
            {
                let l5 = p0.clone();
                f.get(&l5, "ringing")?
            }
        }
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:30:16
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:31:12
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(70.0_f64)
        } else {
            rt::Value::Real(50.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:32:15
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ringing")?
        }) {
            {
                let l2 = rt::make::text("TIME'S UP");
                let l3 = rt::make::text("");
                let l4 = rt::make::text("TIME'S UP");
                let l5 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l2, l3, l4, l5])?
            }
        } else {
            {
                let l6 = rt::make::text("TIMER");
                let l7 = rt::make::text("");
                let l8 = rt::make::text("TIMER");
                let l9 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l6, l7, l8, l9])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:37:35
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// TimerPage:38:33
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// TimerPage:43:22
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "timerState")?
        };
        let l4 = rt::make::text("set");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:44:20
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:47:24
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
        let l4 = f.call(&l1, "turnCrown", &[l6], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// TimerPage:51:19
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ringing")?
        }) {
            rt::make::text("00:00")
        } else {
            {
                let l2 = f.mark();
                let l4 = {
                    let l3 = p0.clone();
                    f.hand(&l3, "remaining")?
                };
                let l5 = s0_f5(f, &[l4])?;
                f.handed_back(l2, l5)?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:52:20
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ringing")?
        }) {
            {
                let l3 = {
                    let l2 = p0.clone();
                    f.peek(&l2, "theme")?
                };
                f.get(&l3, "amber")?
            }
        } else {
            {
                let l5 = {
                    let l4 = p0.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "text")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:53:24
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("set");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            rt::Value::Real(58.0_f64)
        } else {
            rt::Value::Real(66.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:57:30
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ringing")?
        }) {
            {
                let l2 = rt::make::text("Time's up");
                let l3 = rt::make::text("");
                let l4 = rt::make::text("Time's up");
                let l5 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l2, l3, l4, l5])?
            }
        } else {
            if rt::make::truthy(&{
                let l8 = {
                    let l7 = {
                        let l6 = p0.clone();
                        f.peek(&l6, "watch")?
                    };
                    f.get(&l7, "timerState")?
                };
                let l9 = rt::make::text("set");
                f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
            }) {
                {
                    let l10 = rt::make::text("{0} minutes");
                    let l11 = rt::make::text("");
                    let l12 = rt::make::text("{0} minutes");
                    let l13 = rt::make::text("0");
                    let l16 = {
                        let l15 = {
                            let l14 = p0.clone();
                            f.peek(&l14, "watch")?
                        };
                        f.get(&l15, "timerMinutes")?
                    };
                    f.builtin(rt::Builtin::Message, &[l10, l11, l12, l13, l16])?
                }
            } else {
                if rt::make::truthy(&{
                    let l19 = {
                        let l18 = {
                            let l17 = p0.clone();
                            f.peek(&l17, "watch")?
                        };
                        f.get(&l18, "timerState")?
                    };
                    let l20 = rt::make::text("paused");
                    f.bin(rt::BinaryOp::StrictEq, &l19, &l20)?
                }) {
                    {
                        let l21 = rt::make::text("{0} minutes {1} seconds left, paused");
                        let l22 = rt::make::text("");
                        let l23 = rt::make::text("{0} minutes {1} seconds left, paused");
                        let l24 = rt::make::text("0,1");
                        let l29 = {
                            let l28 = {
                                let l26 = {
                                    let l25 = p0.clone();
                                    f.get(&l25, "leftSeconds")?
                                };
                                let l27 = rt::Value::Real(60.0_f64);
                                f.bin(rt::BinaryOp::Div, &l26, &l27)?
                            };
                            f.builtin(rt::Builtin::MathFloor, &[l28])?
                        };
                        let l33 = {
                            let l31 = {
                                let l30 = p0.clone();
                                f.get(&l30, "leftSeconds")?
                            };
                            let l32 = rt::Value::Real(60.0_f64);
                            f.bin(rt::BinaryOp::Rem, &l31, &l32)?
                        };
                        f.builtin(rt::Builtin::Message, &[l21, l22, l23, l24, l29, l33])?
                    }
                } else {
                    {
                        let l34 = rt::make::text("{0} minutes {1} seconds left");
                        let l35 = rt::make::text("");
                        let l36 = rt::make::text("{0} minutes {1} seconds left");
                        let l37 = rt::make::text("0,1");
                        let l42 = {
                            let l41 = {
                                let l39 = {
                                    let l38 = p0.clone();
                                    f.get(&l38, "leftSeconds")?
                                };
                                let l40 = rt::Value::Real(60.0_f64);
                                f.bin(rt::BinaryOp::Div, &l39, &l40)?
                            };
                            f.builtin(rt::Builtin::MathFloor, &[l41])?
                        };
                        let l46 = {
                            let l44 = {
                                let l43 = p0.clone();
                                f.get(&l43, "leftSeconds")?
                            };
                            let l45 = rt::Value::Real(60.0_f64);
                            f.bin(rt::BinaryOp::Rem, &l44, &l45)?
                        };
                        f.builtin(rt::Builtin::Message, &[l34, l35, l36, l37, l42, l46])?
                    }
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:65:22
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "timerState")?
        };
        let l4 = rt::make::text("set");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:66:20
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:69:24
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l5 = rt::Value::Real(1.0_f64);
        let l4 = f.call(&l1, "turnCrown", &[l5], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// TimerPage:73:35
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// TimerPage:74:22
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:76:18
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "timerState")?
        };
        let l4 = rt::make::text("set");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:78:16
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// TimerPage:83:35
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// TimerPage:84:25
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// TimerPage:85:31
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(54.0_f64)
        } else {
            rt::Value::Real(40.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:88:22
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("running");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        };
        if rt::make::truthy(&l9) {
            l9
        } else {
            {
                let l7 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.peek(&l5, "watch")?
                    };
                    f.get(&l6, "timerState")?
                };
                let l8 = rt::make::text("paused");
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }
        }
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:89:20
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:92:24
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "cancelTimer", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// TimerPage:95:22
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("set");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        };
        if rt::make::truthy(&l9) {
            l9
        } else {
            {
                let l7 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.peek(&l5, "watch")?
                    };
                    f.get(&l6, "timerState")?
                };
                let l8 = rt::make::text("paused");
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }
        }
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:96:20
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:98:20
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("set");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l5 = rt::make::text("Start");
                let l6 = rt::make::text("");
                let l7 = rt::make::text("Start");
                let l8 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l5, l6, l7, l8])?
            }
        } else {
            {
                let l9 = rt::make::text("Resume");
                let l10 = rt::make::text("");
                let l11 = rt::make::text("Resume");
                let l12 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l9, l10, l11, l12])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:99:19
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "timerState")?
            };
            let l4 = rt::make::text("set");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l5 = rt::make::text("Start timer");
                let l6 = rt::make::text("");
                let l7 = rt::make::text("Start timer");
                let l8 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l5, l6, l7, l8])?
            }
        } else {
            {
                let l9 = rt::make::text("Resume timer");
                let l10 = rt::make::text("");
                let l11 = rt::make::text("Resume timer");
                let l12 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l9, l10, l11, l12])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// TimerPage:101:24
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "startTimer", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// TimerPage:104:22
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "timerState")?
        };
        let l4 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:105:20
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:108:24
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "pauseTimer", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// TimerPage:111:22
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// TimerPage:112:20
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:113:19
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "amber")?
    });
    Ok(rt::Value::Undefined)
}

// TimerPage:117:24
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "cancelTimer", &[], false)?;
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
