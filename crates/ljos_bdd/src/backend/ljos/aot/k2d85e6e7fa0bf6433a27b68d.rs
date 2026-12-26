use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Watch",
    content: [
        45, 133, 230, 231, 250, 11, 246, 67, 58, 39, 182, 141, 232, 138, 119, 12, 220, 205, 177,
        181, 11, 90, 38, 156, 140, 184, 88, 126, 180, 125, 142, 218,
    ],
    context: "",
    texts: &[],
    props: &[],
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
    ],
    scripts: &[
        "logic/watch.ts",
        "logic/health.ts",
        "logic/media.ts",
        "logic/notes.ts",
    ],
};

// Watch:21:34
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "clock")?
        };
        f.get(&l2, "hours")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:22:36
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "clock")?
        };
        f.get(&l2, "minutes")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:23:36
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "clock")?
        };
        f.get(&l2, "seconds")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:24:36
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "clock")?
        };
        f.get(&l2, "weekday")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:25:32
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "clock")?
        };
        f.get(&l2, "day")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:26:34
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "clock")?
        };
        f.get(&l2, "month")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:41:5
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.put(&l2, "page", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::Value::Real(0.0_f64);
        f.put(&l5, "choice", l6.clone())?;
        l6
    };
    let _ = {
        let l8 = p0.clone();
        f.call(&l8, "refresh", &[], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:47:5
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let mut l2 = f.argv(1);
    let _ = {
        let l4 = {
            let l3 = l1.clone();
            f.builtin(rt::Builtin::Number, &[l3])?
        };
        l1 = l4.clone();
        l4
    };
    let _ = {
        let l7 = {
            let l6 = l2.clone();
            f.builtin(rt::Builtin::Number, &[l6])?
        };
        l2 = l7.clone();
        l7
    };
    let _ = {
        let l9 = p0.clone();
        f.call(&l9, "touch", &[], false)?
    };
    let mut l17 = {
        let l10 = f.mark();
        let l12 = {
            let l11 = p0.clone();
            f.hand(&l11, "page")?
        };
        let l15 = {
            let l13 = l1.clone();
            let l14 = l2.clone();
            s0_f0(f, &[l13, l14])?
        };
        let l16 = s0_f1(f, &[l12, l15])?;
        f.handed_back(l10, l16)?
    };
    if rt::make::truthy(&{
        let l19 = l17.clone();
        let l20 = {
            let l18 = p0.clone();
            f.get(&l18, "page")?
        };
        f.bin(rt::BinaryOp::StrictNe, &l19, &l20)?
    }) {
        let _ = {
            let l21 = p0.clone();
            let l22 = l17.clone();
            f.call(&l21, "show", &[l22], false)?
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Watch:55:5
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l7 = {
            let l3 = f.mark();
            let l5 = {
                let l4 = p0.clone();
                f.hand(&l4, "page")?
            };
            let l6 = s0_f2(f, &[l5])?;
            f.handed_back(l3, l6)?
        };
        f.call(&l2, "show", &[l7], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:61:5
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = rt::make::text("face");
        f.call(&l2, "show", &[l3], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:66:5
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = {
            let l6 = {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "face")?
                };
                let l4 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Add, &l3, &l4)?
            };
            let l7 = {
                let l5 = p0.clone();
                f.get(&l5, "faces")?
            };
            f.bin(rt::BinaryOp::Rem, &l6, &l7)?
        };
        f.put(&l8, "face", l9.clone())?;
        l9
    };
    Ok(rt::Value::Undefined)
}

// Watch:71:5
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    if rt::make::truthy(&{
        let l1 = p0.clone();
        f.get(&l1, "ambient")?
    }) {
        let _ = {
            let l2 = p0.clone();
            let l3 = rt::Value::Bool(false);
            f.put(&l2, "ambient", l3.clone())?;
            l3
        };
        let _ = {
            let l5 = p0.clone();
            f.call(&l5, "refresh", &[], false)?
        };
    } else {
    }
    let _ = {
        let l6 = p0.clone();
        f.call(&l6, "touched", &[], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:79:5
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Bool(true);
        f.put(&l1, "ambient", l2.clone())?;
        l2
    };
    if rt::make::truthy(&{
        let l5 = {
            let l4 = p0.clone();
            f.get(&l4, "page")?
        };
        let l6 = rt::make::text("notification");
        f.bin(rt::BinaryOp::StrictEq, &l5, &l6)?
    }) {
        let _ = {
            let l7 = p0.clone();
            let l8 = rt::make::text("notifications");
            f.put(&l7, "page", l8.clone())?;
            l8
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Watch:87:5
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
        f.call(&l7, "touch", &[], false)?
    };
    let _ = {
        'a8: {
            let mut l10 = {
                let l9 = p0.clone();
                f.get(&l9, "page")?
            };
            if rt::make::truthy(&{
                let l11 = l10.clone();
                let l12 = rt::make::text("launcher");
                f.bin(rt::BinaryOp::StrictEq, &l11, &l12)?
            }) {
                break 'a8 ({
                    let l22 = p0.clone();
                    let l23 = {
                        let l16 = {
                            let l14 = {
                                let l13 = p0.clone();
                                f.get(&l13, "choice")?
                            };
                            let l15 = l1.clone();
                            f.bin(rt::BinaryOp::Add, &l14, &l15)?
                        };
                        let l17 = rt::Value::Real(0.0_f64);
                        let l21 = {
                            let l19 = {
                                let l18 = s0_c0(f)?;
                                f.get(&l18, "length")?
                            };
                            let l20 = rt::Value::Real(1.0_f64);
                            f.bin(rt::BinaryOp::Sub, &l19, &l20)?
                        };
                        s0_f3(f, &[l16, l17, l21])?
                    };
                    f.put(&l22, "choice", l23.clone())?;
                    l23
                });
            } else {
            }
            if rt::make::truthy(&{
                let l25 = l10.clone();
                let l26 = rt::make::text("notifications");
                f.bin(rt::BinaryOp::StrictEq, &l25, &l26)?
            }) {
                break 'a8 ({
                    let l38 = p0.clone();
                    let l39 = {
                        let l30 = {
                            let l28 = {
                                let l27 = p0.clone();
                                f.get(&l27, "choice")?
                            };
                            let l29 = l1.clone();
                            f.bin(rt::BinaryOp::Add, &l28, &l29)?
                        };
                        let l31 = rt::Value::Real(0.0_f64);
                        let l37 = {
                            let l32 = rt::Value::Real(0.0_f64);
                            let l36 = {
                                let l34 = {
                                    let l33 = p0.clone();
                                    f.get(&l33, "unread")?
                                };
                                let l35 = rt::Value::Real(1.0_f64);
                                f.bin(rt::BinaryOp::Sub, &l34, &l35)?
                            };
                            f.builtin(rt::Builtin::MathMax, &[l32, l36])?
                        };
                        s0_f3(f, &[l30, l31, l37])?
                    };
                    f.put(&l38, "choice", l39.clone())?;
                    l39
                });
            } else {
            }
            if rt::make::truthy(&{
                let l46 = {
                    let l41 = l10.clone();
                    let l42 = rt::make::text("timer");
                    f.bin(rt::BinaryOp::StrictEq, &l41, &l42)?
                };
                if rt::make::truthy(&l46) {
                    {
                        let l44 = {
                            let l43 = p0.clone();
                            f.get(&l43, "timerState")?
                        };
                        let l45 = rt::make::text("set");
                        f.bin(rt::BinaryOp::StrictEq, &l44, &l45)?
                    }
                } else {
                    l46
                }
            }) {
                break 'a8 ({
                    let l53 = p0.clone();
                    let l54 = {
                        let l50 = {
                            let l48 = {
                                let l47 = p0.clone();
                                f.get(&l47, "timerMinutes")?
                            };
                            let l49 = l1.clone();
                            f.bin(rt::BinaryOp::Add, &l48, &l49)?
                        };
                        let l51 = rt::Value::Real(1.0_f64);
                        let l52 = rt::Value::Real(60.0_f64);
                        s0_f3(f, &[l50, l51, l52])?
                    };
                    f.put(&l53, "timerMinutes", l54.clone())?;
                    l54
                });
            } else {
            }
            if rt::make::truthy(&{
                let l56 = l10.clone();
                let l57 = rt::make::text("music");
                f.bin(rt::BinaryOp::StrictEq, &l56, &l57)?
            }) {
                break 'a8 ({
                    let l64 = p0.clone();
                    let l65 = {
                        let l61 = {
                            let l59 = {
                                let l58 = p0.clone();
                                f.get(&l58, "volume")?
                            };
                            let l60 = l1.clone();
                            f.bin(rt::BinaryOp::Sub, &l59, &l60)?
                        };
                        let l62 = rt::Value::Real(0.0_f64);
                        let l63 = rt::Value::Real(10.0_f64);
                        s0_f3(f, &[l61, l62, l63])?
                    };
                    f.put(&l64, "volume", l65.clone())?;
                    l65
                });
            } else {
            }
            break 'a8 (rt::Value::Undefined);
            rt::Value::Undefined
        }
    };
    Ok(rt::Value::Undefined)
}

// Watch:100:5
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let mut l5 = {
        let l3 = s0_c0(f)?;
        let l4 = {
            let l2 = p0.clone();
            f.get(&l2, "choice")?
        };
        f.index(&l3, &l4)?
    };
    let mut l12 = {
        let (l6, l8) = {
            let l7 = p0.clone();
            f.look(&l7, "inbox")?
        };
        let l11 = {
            let l9 = p0.clone();
            f.get(&l9, "choice")?
        };
        let l10 = f.index(&l6, &l11)?;
        f.still(l8)?;
        l10
    };
    let mut l13 = rt::Value::Undefined;
    let mut l14 = rt::Value::Undefined;
    let _ = {
        'a15: {
            let mut l17 = {
                let l16 = p0.clone();
                f.get(&l16, "page")?
            };
            if rt::make::truthy(&{
                let l33 = {
                    let l18 = l17.clone();
                    let l19 = rt::make::text("launcher");
                    f.bin(rt::BinaryOp::StrictEq, &l18, &l19)?
                };
                if rt::make::truthy(&l33) {
                    {
                        let l32 = {
                            let l28 = {
                                let l25 = {
                                    let l21 = {
                                        let l20 = l5.clone();
                                        f.unary(rt::UnaryOp::Typeof, &l20)?
                                    };
                                    let l22 = rt::make::text("object");
                                    f.bin(rt::BinaryOp::StrictEq, &l21, &l22)?
                                };
                                if rt::make::truthy(&l25) {
                                    {
                                        let l23 = l5.clone();
                                        let l24 = rt::Value::Null;
                                        f.bin(rt::BinaryOp::StrictNe, &l23, &l24)?
                                    }
                                } else {
                                    l25
                                }
                            };
                            if rt::make::truthy(&l28) {
                                {
                                    let l26 = rt::make::text("page");
                                    let l27 = l5.clone();
                                    rt::Value::Bool(f.has(&l27, &l26)?)
                                }
                            } else {
                                l28
                            }
                        };
                        if rt::make::truthy(&l32) {
                            {
                                let _ = {
                                    let l30 = {
                                        let l29 = l5.clone();
                                        f.get(&l29, "page")?
                                    };
                                    l13 = l30.clone();
                                    l30
                                };
                                rt::Value::Bool(true)
                            }
                        } else {
                            l32
                        }
                    }
                } else {
                    l33
                }
            }) {
                break 'a15 ({
                    let l34 = p0.clone();
                    let l35 = l13.clone();
                    f.call(&l34, "show", &[l35], true)?
                });
            } else {
            }
            if rt::make::truthy(&{
                let l55 = {
                    let l36 = l17.clone();
                    let l37 = rt::make::text("notifications");
                    f.bin(rt::BinaryOp::StrictEq, &l36, &l37)?
                };
                if rt::make::truthy(&l55) {
                    {
                        let l54 = {
                            let l39 = {
                                let l38 = p0.clone();
                                f.get(&l38, "unread")?
                            };
                            let l40 = rt::Value::Real(0.0_f64);
                            f.bin(rt::BinaryOp::Gt, &l39, &l40)?
                        };
                        if rt::make::truthy(&l54) {
                            {
                                let l53 = {
                                    let l49 = {
                                        let l46 = {
                                            let l42 = {
                                                let l41 = l12.clone();
                                                f.unary(rt::UnaryOp::Typeof, &l41)?
                                            };
                                            let l43 = rt::make::text("object");
                                            f.bin(rt::BinaryOp::StrictEq, &l42, &l43)?
                                        };
                                        if rt::make::truthy(&l46) {
                                            {
                                                let l44 = l12.clone();
                                                let l45 = rt::Value::Null;
                                                f.bin(rt::BinaryOp::StrictNe, &l44, &l45)?
                                            }
                                        } else {
                                            l46
                                        }
                                    };
                                    if rt::make::truthy(&l49) {
                                        {
                                            let l47 = rt::make::text("id");
                                            let l48 = l12.clone();
                                            rt::Value::Bool(f.has(&l48, &l47)?)
                                        }
                                    } else {
                                        l49
                                    }
                                };
                                if rt::make::truthy(&l53) {
                                    {
                                        let _ = {
                                            let l51 = {
                                                let l50 = l12.clone();
                                                f.get(&l50, "id")?
                                            };
                                            l14 = l51.clone();
                                            l51
                                        };
                                        rt::Value::Bool(true)
                                    }
                                } else {
                                    l53
                                }
                            }
                        } else {
                            l54
                        }
                    }
                } else {
                    l55
                }
            }) {
                break 'a15 ({
                    let l56 = p0.clone();
                    let l57 = l14.clone();
                    f.call(&l56, "open", &[l57], true)?
                });
            } else {
            }
            break 'a15 (rt::Value::Undefined);
            rt::Value::Undefined
        }
    };
    Ok(rt::Value::Undefined)
}

// Watch:115:47
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l3 = {
            let l2 = p1.clone();
            f.hand(&l2, "gone")?
        };
        let l4 = s3_f0(f, &[l3])?;
        f.handed_back(l1, l4)?
    });
    Ok(rt::Value::Undefined)
}

// Watch:116:35
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "inbox")?
        };
        f.get(&l2, "length")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:117:40
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l3 = {
            let l2 = p1.clone();
            f.hand(&l2, "opened")?
        };
        let l4 = s3_f1(f, &[l3])?;
        f.handed_back(l1, l4)?
    });
    Ok(rt::Value::Undefined)
}

// Watch:119:5
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
        f.call(&l7, "touch", &[], false)?
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = l1.clone();
        f.put(&l8, "opened", l9.clone())?;
        l9
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = rt::make::text("notification");
        f.put(&l11, "page", l12.clone())?;
        l12
    };
    Ok(rt::Value::Undefined)
}

// Watch:125:5
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
        f.call(&l7, "touch", &[], false)?
    };
    let _ = {
        let l13 = p0.clone();
        let l14 = {
            let (l8, l10) = {
                let l9 = p0.clone();
                f.look(&l9, "gone")?
            };
            let l12 = rt::make::list([l1.clone()]);
            let l11 = f.call(&l8, "concat", &[l12], true)?;
            f.still(l10)?;
            l11
        };
        f.put(&l13, "gone", l14.clone())?;
        l14
    };
    let _ = {
        let l16 = p0.clone();
        let l17 = rt::make::text("notifications");
        f.call(&l16, "show", &[l17], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:131:5
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = 'l2: {
            let l10 = s3_c0(f)?;
            let mut l4 = rt::make::list([]);
            for (l5, l6) in f.items(&l10)?.into_iter().enumerate() {
                f.tick()?;
                let mut l8 = l6.clone();
                let l7 = {
                    let l9 = l8.clone();
                    f.get(&l9, "id")?
                };
                rt::make::push(&mut l4, l7);
            }
            l4
        };
        f.put(&l11, "gone", l12.clone())?;
        l12
    };
    Ok(rt::Value::Undefined)
}

// Watch:136:5
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    return Ok(
        if rt::make::truthy(&{
            let l2 = l1.clone();
            let l3 = rt::make::text("message");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l4 = rt::make::text("Are we still on for tonight?");
                let l5 = rt::make::text("");
                let l6 = rt::make::text("Are we still on for tonight?");
                let l7 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l4, l5, l6, l7])?
            }
        } else {
            if rt::make::truthy(&{
                let l8 = l1.clone();
                let l9 = rt::make::text("calendar");
                f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
            }) {
                {
                    let l10 = rt::make::text("Design review at 10:00");
                    let l11 = rt::make::text("");
                    let l12 = rt::make::text("Design review at 10:00");
                    let l13 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l10, l11, l12, l13])?
                }
            } else {
                if rt::make::truthy(&{
                    let l14 = l1.clone();
                    let l15 = rt::make::text("coach");
                    f.bin(rt::BinaryOp::StrictEq, &l14, &l15)?
                }) {
                    {
                        let l16 = rt::make::text("You are 2,100 steps from your goal");
                        let l17 = rt::make::text("");
                        let l18 = rt::make::text("You are 2,100 steps from your goal");
                        let l19 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l16, l17, l18, l19])?
                    }
                } else {
                    {
                        let l20 = rt::make::text("Battery at 20 %");
                        let l21 = rt::make::text("");
                        let l22 = rt::make::text("Battery at 20 %");
                        let l23 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l20, l21, l22, l23])?
                    }
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:143:5
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    return Ok(
        if rt::make::truthy(&{
            let l2 = l1.clone();
            let l3 = rt::make::text("message");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l4 = rt::make::text(
                    "The rooftop place opens at eight. Bring the jacket, it gets cold up there.",
                );
                let l5 = rt::make::text("");
                let l6 = rt::make::text(
                    "The rooftop place opens at eight. Bring the jacket, it gets cold up there.",
                );
                let l7 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l4, l5, l6, l7])?
            }
        } else {
            if rt::make::truthy(&{
                let l8 = l1.clone();
                let l9 = rt::make::text("calendar");
                f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
            }) {
                {
                    let l10 = rt::make::text(
                        "Room Hekla, with the hardware team. The prototype boards came in this morning.",
                    );
                    let l11 = rt::make::text("");
                    let l12 = rt::make::text(
                        "Room Hekla, with the hardware team. The prototype boards came in this morning.",
                    );
                    let l13 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l10, l11, l12, l13])?
                }
            } else {
                if rt::make::truthy(&{
                    let l14 = l1.clone();
                    let l15 = rt::make::text("coach");
                    f.bin(rt::BinaryOp::StrictEq, &l14, &l15)?
                }) {
                    {
                        let l16 = rt::make::text(
                            "A ten-minute walk after lunch would close your move ring.",
                        );
                        let l17 = rt::make::text("");
                        let l18 = rt::make::text(
                            "A ten-minute walk after lunch would close your move ring.",
                        );
                        let l19 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l16, l17, l18, l19])?
                    }
                } else {
                    {
                        let l20 = rt::make::text(
                            "Always on stays on. Glow turns off below 10 % to save power.",
                        );
                        let l21 = rt::make::text("");
                        let l22 = rt::make::text(
                            "Always on stays on. Glow turns off below 10 % to save power.",
                        );
                        let l23 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l20, l21, l22, l23])?
                    }
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:150:5
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
    return Ok(
        if rt::make::truthy(&{
            let l7 = l1.clone();
            let l8 = rt::Value::Real(60.0_f64);
            f.bin(rt::BinaryOp::Lt, &l7, &l8)?
        }) {
            {
                let l9 = rt::make::text("{minutes} min ago");
                let l10 = rt::make::text("");
                let l11 = rt::make::text("{minutes} min ago");
                let l12 = rt::make::text("minutes");
                let l13 = l1.clone();
                f.builtin(rt::Builtin::Message, &[l9, l10, l11, l12, l13])?
            }
        } else {
            {
                let l14 = rt::make::text("1 h ago");
                let l15 = rt::make::text("");
                let l16 = rt::make::text("1 h ago");
                let l17 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l14, l15, l16, l17])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:158:34
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::Value::Real(40.0_f64);
        s1_f6(f, &[l1])?
    });
    Ok(rt::Value::Undefined)
}

// Watch:164:39
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l7 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "workout")?
            };
            let l3 = rt::make::text("running");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        };
        if rt::make::truthy(&l7) {
            l7
        } else {
            {
                let l5 = {
                    let l4 = p0.clone();
                    f.get(&l4, "workout")?
                };
                let l6 = rt::make::text("paused");
                f.bin(rt::BinaryOp::StrictEq, &l5, &l6)?
            }
        }
    });
    Ok(rt::Value::Undefined)
}

// Watch:165:43
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l3 = {
            let l2 = p1.clone();
            f.hand(&l2, "steps")?
        };
        let l9 = {
            let l7 = {
                let l4 = p1.clone();
                f.get(&l4, "exerciseBanked")?
            };
            let l8 = if rt::make::truthy(&{
                let l5 = p1.clone();
                f.get(&l5, "inWorkout")?
            }) {
                {
                    let l6 = p1.clone();
                    f.get(&l6, "workoutSeconds")?
                }
            } else {
                rt::Value::Real(0.0_f64)
            };
            f.bin(rt::BinaryOp::Add, &l7, &l8)?
        };
        let l10 = s1_f3(f, &[l3, l9])?;
        f.handed_back(l1, l10)?
    });
    Ok(rt::Value::Undefined)
}

// Watch:168:5
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = f.now()?;
        f.call(&l1, "keepWorkout", &[l2], false)?
    };
    let _ = {
        let l6 = p0.clone();
        let l7 = {
            let l4 = {
                let l3 = p0.clone();
                f.get(&l3, "samples")?
            };
            let l5 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Add, &l4, &l5)?
        };
        f.put(&l6, "samples", l7.clone())?;
        l7
    };
    let _ = {
        let l19 = p0.clone();
        let l20 = {
            let l9 = f.mark();
            let l11 = {
                let l10 = p0.clone();
                f.hand(&l10, "samples")?
            };
            let l15 = {
                let l13 = {
                    let l12 = p0.clone();
                    f.get(&l12, "workout")?
                };
                let l14 = rt::make::text("running");
                f.bin(rt::BinaryOp::StrictEq, &l13, &l14)?
            };
            let l17 = {
                let l16 = p0.clone();
                f.hand(&l16, "workoutSeconds")?
            };
            let l18 = s1_f0(f, &[l11, l15, l17])?;
            f.handed_back(l9, l18)?
        };
        f.put(&l19, "bpm", l20.clone())?;
        l20
    };
    let _ = {
        let l30 = p0.clone();
        let l31 = {
            let l22 = f.mark();
            let l24 = {
                let l23 = p0.clone();
                f.hand(&l23, "history")?
            };
            let l26 = {
                let l25 = p0.clone();
                f.hand(&l25, "bpm")?
            };
            let l28 = {
                let l27 = p0.clone();
                f.hand(&l27, "historyKeep")?
            };
            let l29 = s1_f1(f, &[l24, l26, l28])?;
            f.handed_back(l22, l29)?
        };
        f.put(&l30, "history", l31.clone())?;
        l31
    };
    if rt::make::truthy(&{
        let l34 = {
            let l33 = p0.clone();
            f.get(&l33, "workout")?
        };
        let l35 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l34, &l35)?
    }) {
        let _ = {
            let l39 = p0.clone();
            let l40 = {
                let l37 = {
                    let l36 = p0.clone();
                    f.get(&l36, "steps")?
                };
                let l38 = rt::Value::Real(3.0_f64);
                f.bin(rt::BinaryOp::Add, &l37, &l38)?
            };
            f.put(&l39, "steps", l40.clone())?;
            l40
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}

// Watch:187:5
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = rt::Value::Real(0.0_f64);
        f.put(&l2, "workoutBanked", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = f.now()?;
        f.put(&l5, "workoutFrom", l6.clone())?;
        l6
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = rt::make::text("running");
        f.put(&l8, "workout", l9.clone())?;
        l9
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = rt::Value::Real(0.0_f64);
        f.put(&l11, "workoutSeconds", l12.clone())?;
        l12
    };
    Ok(rt::Value::Undefined)
}

// Watch:195:5
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = {
            let l6 = {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "workoutBanked")?
                };
                let l4 = f.now()?;
                f.bin(rt::BinaryOp::Add, &l3, &l4)?
            };
            let l7 = {
                let l5 = p0.clone();
                f.get(&l5, "workoutFrom")?
            };
            f.bin(rt::BinaryOp::Sub, &l6, &l7)?
        };
        f.put(&l8, "workoutBanked", l9.clone())?;
        l9
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = rt::make::text("paused");
        f.put(&l11, "workout", l12.clone())?;
        l12
    };
    let _ = {
        let l14 = p0.clone();
        f.call(&l14, "refresh", &[], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:202:5
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = f.now()?;
        f.put(&l2, "workoutFrom", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::make::text("running");
        f.put(&l5, "workout", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}

// Watch:208:5
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    if rt::make::truthy(&{
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "workout")?
        };
        let l4 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    }) {
        let _ = {
            let l5 = p0.clone();
            f.call(&l5, "pauseWorkout", &[], false)?
        };
    } else {
    }
    if rt::make::truthy(&{
        let l6 = p0.clone();
        f.get(&l6, "inWorkout")?
    }) {
        let _ = {
            let l11 = p0.clone();
            let l12 = {
                let l9 = {
                    let l7 = p0.clone();
                    f.get(&l7, "exerciseBanked")?
                };
                let l10 = {
                    let l8 = p0.clone();
                    f.get(&l8, "workoutSeconds")?
                };
                f.bin(rt::BinaryOp::Add, &l9, &l10)?
            };
            f.put(&l11, "exerciseBanked", l12.clone())?;
            l12
        };
    } else {
    }
    let _ = {
        let l14 = p0.clone();
        let l15 = rt::make::text("done");
        f.put(&l14, "workout", l15.clone())?;
        l15
    };
    Ok(rt::Value::Undefined)
}

// Watch:219:5
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = rt::make::text("idle");
        f.put(&l2, "workout", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::Value::Real(0.0_f64);
        f.put(&l5, "workoutSeconds", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}

// Watch:233:38
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "timerState")?
        };
        let l3 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// Watch:234:38
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "timerState")?
            };
            let l3 = rt::make::text("running");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l4 = p0.clone();
                f.get(&l4, "timerEnds")?
            }
        } else {
            rt::Value::Real(0.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:236:5
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let mut l9 = if rt::make::truthy(&{
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "timerState")?
        };
        let l4 = rt::make::text("paused");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    }) {
        {
            let l5 = p0.clone();
            f.get(&l5, "timerLeft")?
        }
    } else {
        {
            let l7 = {
                let l6 = p0.clone();
                f.get(&l6, "timerMinutes")?
            };
            let l8 = rt::Value::Real(60000.0_f64);
            f.bin(rt::BinaryOp::Mul, &l7, &l8)?
        }
    };
    let _ = {
        let l12 = p0.clone();
        let l13 = {
            let l10 = f.now()?;
            let l11 = l9.clone();
            f.bin(rt::BinaryOp::Add, &l10, &l11)?
        };
        f.put(&l12, "timerEnds", l13.clone())?;
        l13
    };
    let _ = {
        let l15 = p0.clone();
        let l16 = l9.clone();
        f.put(&l15, "timerLeft", l16.clone())?;
        l16
    };
    let _ = {
        let l18 = p0.clone();
        let l19 = rt::make::text("running");
        f.put(&l18, "timerState", l19.clone())?;
        l19
    };
    Ok(rt::Value::Undefined)
}

// Watch:244:5
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let mut l5 = {
        let l3 = {
            let l2 = p0.clone();
            f.get(&l2, "timerEnds")?
        };
        let l4 = f.now()?;
        f.bin(rt::BinaryOp::Sub, &l3, &l4)?
    };
    if rt::make::truthy(&{
        let l6 = l5.clone();
        let l7 = rt::Value::Real(0.0_f64);
        f.bin(rt::BinaryOp::Le, &l6, &l7)?
    }) {
        let _ = {
            let l8 = p0.clone();
            f.call(&l8, "ring", &[], false)?
        };
        return Ok(rt::Value::Undefined);
    } else {
    }
    let _ = {
        let l9 = p0.clone();
        let l10 = l5.clone();
        f.put(&l9, "timerLeft", l10.clone())?;
        l10
    };
    let _ = {
        let l12 = p0.clone();
        let l13 = rt::make::text("paused");
        f.put(&l12, "timerState", l13.clone())?;
        l13
    };
    Ok(rt::Value::Undefined)
}

// Watch:257:5
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = rt::make::text("set");
        f.put(&l2, "timerState", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::Value::Real(0.0_f64);
        f.put(&l5, "timerLeft", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}

// Watch:263:5
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(0.0_f64);
        f.put(&l1, "timerLeft", l2.clone())?;
        l2
    };
    let _ = {
        let l4 = p0.clone();
        let l5 = rt::make::text("ringing");
        f.put(&l4, "timerState", l5.clone())?;
        l5
    };
    let _ = {
        let l7 = p0.clone();
        f.call(&l7, "touch", &[], false)?
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = rt::make::text("timer");
        f.put(&l8, "page", l9.clone())?;
        l9
    };
    Ok(rt::Value::Undefined)
}

// Watch:276:33
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "lapTimes")?
        };
        f.get(&l2, "length")?
    });
    Ok(rt::Value::Undefined)
}

// Watch:278:5
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = f.now()?;
        f.put(&l2, "stopwatchFrom", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::Value::Bool(true);
        f.put(&l5, "stopwatchRunning", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}

// Watch:284:5
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = {
            let l6 = {
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "stopwatchBanked")?
                };
                let l4 = f.now()?;
                f.bin(rt::BinaryOp::Add, &l3, &l4)?
            };
            let l7 = {
                let l5 = p0.clone();
                f.get(&l5, "stopwatchFrom")?
            };
            f.bin(rt::BinaryOp::Sub, &l6, &l7)?
        };
        f.put(&l8, "stopwatchBanked", l9.clone())?;
        l9
    };
    let _ = {
        let l12 = p0.clone();
        let l13 = {
            let l11 = p0.clone();
            f.get(&l11, "stopwatchBanked")?
        };
        f.put(&l12, "stopwatchMs", l13.clone())?;
        l13
    };
    let _ = {
        let l15 = p0.clone();
        let l16 = rt::Value::Bool(false);
        f.put(&l15, "stopwatchRunning", l16.clone())?;
        l16
    };
    Ok(rt::Value::Undefined)
}

// Watch:291:5
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        f.call(&l2, "refresh", &[], false)?
    };
    let _ = {
        let l9 = p0.clone();
        let l10 = {
            let (l3, l5) = {
                let l4 = p0.clone();
                f.look(&l4, "lapTimes")?
            };
            let l8 = rt::make::list([{
                let l7 = p0.clone();
                f.get(&l7, "stopwatchMs")?
            }]);
            let l6 = f.call(&l3, "concat", &[l8], true)?;
            f.still(l5)?;
            l6
        };
        f.put(&l9, "lapTimes", l10.clone())?;
        l10
    };
    Ok(rt::Value::Undefined)
}

// Watch:297:5
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = rt::Value::Bool(false);
        f.put(&l2, "stopwatchRunning", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::Value::Real(0.0_f64);
        f.put(&l5, "stopwatchBanked", l6.clone())?;
        l6
    };
    let _ = {
        let l8 = p0.clone();
        let l9 = rt::Value::Real(0.0_f64);
        f.put(&l8, "stopwatchMs", l9.clone())?;
        l9
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = rt::make::list([]);
        f.put(&l11, "lapTimes", l12.clone())?;
        l12
    };
    Ok(rt::Value::Undefined)
}

// Watch:314:47
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l3 = {
            let l2 = p1.clone();
            f.hand(&l2, "track")?
        };
        let l4 = s2_f0(f, &[l3])?;
        f.handed_back(l1, l4)?
    });
    Ok(rt::Value::Undefined)
}

// Watch:316:5
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let _ = {
        let l2 = p0.clone();
        let l3 = f.now()?;
        f.put(&l2, "playFrom", l3.clone())?;
        l3
    };
    let _ = {
        let l5 = p0.clone();
        let l6 = rt::Value::Bool(true);
        f.put(&l5, "playing", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}

// Watch:322:5
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "touch", &[], false)?
    };
    let mut l2 = f.now()?;
    let _ = {
        let l3 = p0.clone();
        let l4 = l2.clone();
        f.call(&l3, "keepMusic", &[l4], false)?
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = {
            let l9 = {
                let l6 = {
                    let l5 = p0.clone();
                    f.get(&l5, "playBanked")?
                };
                let l7 = l2.clone();
                f.bin(rt::BinaryOp::Add, &l6, &l7)?
            };
            let l10 = {
                let l8 = p0.clone();
                f.get(&l8, "playFrom")?
            };
            f.bin(rt::BinaryOp::Sub, &l9, &l10)?
        };
        f.put(&l11, "playBanked", l12.clone())?;
        l12
    };
    let _ = {
        let l14 = p0.clone();
        let l15 = rt::Value::Bool(false);
        f.put(&l14, "playing", l15.clone())?;
        l15
    };
    let _ = {
        let l17 = p0.clone();
        let l18 = l2.clone();
        f.call(&l17, "keepMusic", &[l18], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:333:5
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
        f.call(&l7, "touch", &[], false)?
    };
    let _ = {
        let l17 = p0.clone();
        let l18 = {
            let l15 = {
                let l12 = {
                    let l9 = {
                        let l8 = p0.clone();
                        f.get(&l8, "track")?
                    };
                    let l10 = l1.clone();
                    f.bin(rt::BinaryOp::Add, &l9, &l10)?
                };
                let l13 = {
                    let l11 = s2_c0(f)?;
                    f.get(&l11, "length")?
                };
                f.bin(rt::BinaryOp::Add, &l12, &l13)?
            };
            let l16 = {
                let l14 = s2_c0(f)?;
                f.get(&l14, "length")?
            };
            f.bin(rt::BinaryOp::Rem, &l15, &l16)?
        };
        f.put(&l17, "track", l18.clone())?;
        l18
    };
    let _ = {
        let l20 = p0.clone();
        let l21 = rt::Value::Real(0.0_f64);
        f.put(&l20, "playBanked", l21.clone())?;
        l21
    };
    let _ = {
        let l23 = p0.clone();
        let l24 = f.now()?;
        f.put(&l23, "playFrom", l24.clone())?;
        l24
    };
    let _ = {
        let l26 = p0.clone();
        let l27 = rt::Value::Real(0.0_f64);
        f.put(&l26, "position", l27.clone())?;
        l27
    };
    Ok(rt::Value::Undefined)
}

// Watch:352:5
fn e48(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.now()?;
    let _ = {
        let l2 = p0.clone();
        let l3 = l1.clone();
        f.call(&l2, "keepWorkout", &[l3], false)?
    };
    if rt::make::truthy(&{
        let l4 = p0.clone();
        f.get(&l4, "stopwatchRunning")?
    }) {
        let _ = {
            let l11 = p0.clone();
            let l12 = {
                let l9 = {
                    let l6 = {
                        let l5 = p0.clone();
                        f.get(&l5, "stopwatchBanked")?
                    };
                    let l7 = l1.clone();
                    f.bin(rt::BinaryOp::Add, &l6, &l7)?
                };
                let l10 = {
                    let l8 = p0.clone();
                    f.get(&l8, "stopwatchFrom")?
                };
                f.bin(rt::BinaryOp::Sub, &l9, &l10)?
            };
            f.put(&l11, "stopwatchMs", l12.clone())?;
            l12
        };
    } else {
    }
    if rt::make::truthy(&{
        let l15 = {
            let l14 = p0.clone();
            f.get(&l14, "timerState")?
        };
        let l16 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l15, &l16)?
    }) {
        let _ = {
            let l22 = p0.clone();
            let l23 = {
                let l17 = rt::Value::Real(0.0_f64);
                let l21 = {
                    let l19 = {
                        let l18 = p0.clone();
                        f.get(&l18, "timerEnds")?
                    };
                    let l20 = l1.clone();
                    f.bin(rt::BinaryOp::Sub, &l19, &l20)?
                };
                f.builtin(rt::Builtin::MathMax, &[l17, l21])?
            };
            f.put(&l22, "timerLeft", l23.clone())?;
            l23
        };
    } else {
    }
    let _ = {
        let l25 = p0.clone();
        let l26 = l1.clone();
        f.call(&l25, "keepMusic", &[l26], false)?
    };
    Ok(rt::Value::Undefined)
}

// Watch:364:5
fn e49(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l3 = {
            let l2 = l1.clone();
            f.builtin(rt::Builtin::Number, &[l2])?
        };
        l1 = l3.clone();
        l3
    };
    if rt::make::truthy(&{
        let l6 = {
            let l5 = p0.clone();
            f.get(&l5, "workout")?
        };
        let l7 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l6, &l7)?
    }) {
        let _ = {
            let l17 = p0.clone();
            let l18 = {
                let l16 = {
                    let l14 = {
                        let l12 = {
                            let l9 = {
                                let l8 = p0.clone();
                                f.get(&l8, "workoutBanked")?
                            };
                            let l10 = l1.clone();
                            f.bin(rt::BinaryOp::Add, &l9, &l10)?
                        };
                        let l13 = {
                            let l11 = p0.clone();
                            f.get(&l11, "workoutFrom")?
                        };
                        f.bin(rt::BinaryOp::Sub, &l12, &l13)?
                    };
                    let l15 = rt::Value::Real(1000.0_f64);
                    f.bin(rt::BinaryOp::Div, &l14, &l15)?
                };
                f.builtin(rt::Builtin::MathFloor, &[l16])?
            };
            f.put(&l17, "workoutSeconds", l18.clone())?;
            l18
        };
    } else {
        let _ = {
            let l24 = p0.clone();
            let l25 = {
                let l23 = {
                    let l21 = {
                        let l20 = p0.clone();
                        f.get(&l20, "workoutBanked")?
                    };
                    let l22 = rt::Value::Real(1000.0_f64);
                    f.bin(rt::BinaryOp::Div, &l21, &l22)?
                };
                f.builtin(rt::Builtin::MathFloor, &[l23])?
            };
            f.put(&l24, "workoutSeconds", l25.clone())?;
            l25
        };
    }
    Ok(rt::Value::Undefined)
}

// Watch:372:5
fn e50(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = f.argv(0);
    let _ = {
        let l3 = {
            let l2 = l1.clone();
            f.builtin(rt::Builtin::Number, &[l2])?
        };
        l1 = l3.clone();
        l3
    };
    if rt::make::truthy(&{
        let l5 = p0.clone();
        f.get(&l5, "playing")?
    }) {
        let mut l14 = {
            let l12 = {
                let l10 = {
                    let l7 = {
                        let l6 = p0.clone();
                        f.get(&l6, "playBanked")?
                    };
                    let l8 = l1.clone();
                    f.bin(rt::BinaryOp::Add, &l7, &l8)?
                };
                let l11 = {
                    let l9 = p0.clone();
                    f.get(&l9, "playFrom")?
                };
                f.bin(rt::BinaryOp::Sub, &l10, &l11)?
            };
            let l13 = rt::Value::Real(1000.0_f64);
            f.bin(rt::BinaryOp::Div, &l12, &l13)?
        };
        {
            'l15: loop {
                f.tick()?;
                if !rt::make::truthy(&{
                    let l19 = l14.clone();
                    let l20 = {
                        let l18 = {
                            let l17 = p0.clone();
                            f.peek(&l17, "nowPlaying")?
                        };
                        f.get(&l18, "seconds")?
                    };
                    f.bin(rt::BinaryOp::Ge, &l19, &l20)?
                }) {
                    break 'l15;
                }
                'b16: {
                    let _ = {
                        let l25 = {
                            let l23 = l14.clone();
                            let l24 = {
                                let l22 = {
                                    let l21 = p0.clone();
                                    f.peek(&l21, "nowPlaying")?
                                };
                                f.get(&l22, "seconds")?
                            };
                            f.bin(rt::BinaryOp::Sub, &l23, &l24)?
                        };
                        l14 = l25.clone();
                        l25
                    };
                    let _ = {
                        let l33 = p0.clone();
                        let l34 = {
                            let l31 = {
                                let l28 = {
                                    let l27 = p0.clone();
                                    f.get(&l27, "track")?
                                };
                                let l29 = rt::Value::Real(1.0_f64);
                                f.bin(rt::BinaryOp::Add, &l28, &l29)?
                            };
                            let l32 = {
                                let l30 = s2_c0(f)?;
                                f.get(&l30, "length")?
                            };
                            f.bin(rt::BinaryOp::Rem, &l31, &l32)?
                        };
                        f.put(&l33, "track", l34.clone())?;
                        l34
                    };
                    let _ = {
                        let l36 = p0.clone();
                        let l37 = rt::Value::Real(0.0_f64);
                        f.put(&l36, "playBanked", l37.clone())?;
                        l37
                    };
                    let _ = {
                        let l43 = p0.clone();
                        let l44 = {
                            let l41 = l1.clone();
                            let l42 = {
                                let l39 = l14.clone();
                                let l40 = rt::Value::Real(1000.0_f64);
                                f.bin(rt::BinaryOp::Mul, &l39, &l40)?
                            };
                            f.bin(rt::BinaryOp::Sub, &l41, &l42)?
                        };
                        f.put(&l43, "playFrom", l44.clone())?;
                        l44
                    };
                }
            }
        }
        let _ = {
            let l46 = p0.clone();
            let l47 = l14.clone();
            f.put(&l46, "position", l47.clone())?;
            l47
        };
    } else {
        let _ = {
            let l52 = p0.clone();
            let l53 = {
                let l50 = {
                    let l49 = p0.clone();
                    f.get(&l49, "playBanked")?
                };
                let l51 = rt::Value::Real(1000.0_f64);
                f.bin(rt::BinaryOp::Div, &l50, &l51)?
            };
            f.put(&l52, "position", l53.clone())?;
            l53
        };
    }
    Ok(rt::Value::Undefined)
}

// Watch:388:37
fn e51(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l33 = rt::Value::Bool(!rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ambient")?
        }));
        if rt::make::truthy(&l33) {
            {
                let l32 = {
                    let l26 = {
                        let l20 = {
                            let l12 = {
                                let l3 = {
                                    let l2 = p0.clone();
                                    f.get(&l2, "page")?
                                };
                                let l4 = rt::make::text("face");
                                f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
                            };
                            if rt::make::truthy(&l12) {
                                l12
                            } else {
                                {
                                    let l11 = {
                                        let l6 = {
                                            let l5 = p0.clone();
                                            f.get(&l5, "page")?
                                        };
                                        let l7 = rt::make::text("workout");
                                        f.bin(rt::BinaryOp::StrictEq, &l6, &l7)?
                                    };
                                    if rt::make::truthy(&l11) {
                                        {
                                            let l9 = {
                                                let l8 = p0.clone();
                                                f.get(&l8, "workout")?
                                            };
                                            let l10 = rt::make::text("running");
                                            f.bin(rt::BinaryOp::StrictEq, &l9, &l10)?
                                        }
                                    } else {
                                        l11
                                    }
                                }
                            }
                        };
                        if rt::make::truthy(&l20) {
                            l20
                        } else {
                            {
                                let l19 = {
                                    let l14 = {
                                        let l13 = p0.clone();
                                        f.get(&l13, "page")?
                                    };
                                    let l15 = rt::make::text("timer");
                                    f.bin(rt::BinaryOp::StrictEq, &l14, &l15)?
                                };
                                if rt::make::truthy(&l19) {
                                    {
                                        let l17 = {
                                            let l16 = p0.clone();
                                            f.get(&l16, "timerState")?
                                        };
                                        let l18 = rt::make::text("running");
                                        f.bin(rt::BinaryOp::StrictEq, &l17, &l18)?
                                    }
                                } else {
                                    l19
                                }
                            }
                        }
                    };
                    if rt::make::truthy(&l26) {
                        l26
                    } else {
                        {
                            let l25 = {
                                let l22 = {
                                    let l21 = p0.clone();
                                    f.get(&l21, "page")?
                                };
                                let l23 = rt::make::text("stopwatch");
                                f.bin(rt::BinaryOp::StrictEq, &l22, &l23)?
                            };
                            if rt::make::truthy(&l25) {
                                {
                                    let l24 = p0.clone();
                                    f.get(&l24, "stopwatchRunning")?
                                }
                            } else {
                                l25
                            }
                        }
                    }
                };
                if rt::make::truthy(&l32) {
                    l32
                } else {
                    {
                        let l31 = {
                            let l28 = {
                                let l27 = p0.clone();
                                f.get(&l27, "page")?
                            };
                            let l29 = rt::make::text("music");
                            f.bin(rt::BinaryOp::StrictEq, &l28, &l29)?
                        };
                        if rt::make::truthy(&l31) {
                            {
                                let l30 = p0.clone();
                                f.get(&l30, "playing")?
                            }
                        } else {
                            l31
                        }
                    }
                }
            }
        } else {
            l33
        }
    });
    Ok(rt::Value::Undefined)
}

// Watch:394:38
fn e52(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "page")?
            };
            let l3 = rt::make::text("stopwatch");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            rt::Value::Real(100.0_f64)
        } else {
            rt::Value::Real(1000.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:395:38
fn e53(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l13 = rt::Value::Bool(!rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "ambient")?
        }));
        if rt::make::truthy(&l13) {
            {
                let l12 = {
                    let l3 = {
                        let l2 = p0.clone();
                        f.get(&l2, "page")?
                    };
                    let l4 = rt::make::text("health");
                    f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
                };
                if rt::make::truthy(&l12) {
                    l12
                } else {
                    {
                        let l11 = {
                            let l6 = {
                                let l5 = p0.clone();
                                f.get(&l5, "page")?
                            };
                            let l7 = rt::make::text("workout");
                            f.bin(rt::BinaryOp::StrictEq, &l6, &l7)?
                        };
                        if rt::make::truthy(&l11) {
                            {
                                let l9 = {
                                    let l8 = p0.clone();
                                    f.get(&l8, "workout")?
                                };
                                let l10 = rt::make::text("running");
                                f.bin(rt::BinaryOp::StrictEq, &l9, &l10)?
                            }
                        } else {
                            l11
                        }
                    }
                }
            }
        } else {
            l13
        }
    });
    Ok(rt::Value::Undefined)
}

// Watch:400:5
fn e54(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let mut l1 = f.argv(0);
    return Ok(
        if rt::make::truthy(&{
            let l2 = l1.clone();
            let l3 = rt::make::text("health");
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l4 = rt::make::text("Heart");
                let l5 = rt::make::text("");
                let l6 = rt::make::text("Heart");
                let l7 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l4, l5, l6, l7])?
            }
        } else {
            if rt::make::truthy(&{
                let l8 = l1.clone();
                let l9 = rt::make::text("workout");
                f.bin(rt::BinaryOp::StrictEq, &l8, &l9)?
            }) {
                {
                    let l10 = rt::make::text("Workout");
                    let l11 = rt::make::text("");
                    let l12 = rt::make::text("Workout");
                    let l13 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l10, l11, l12, l13])?
                }
            } else {
                if rt::make::truthy(&{
                    let l14 = l1.clone();
                    let l15 = rt::make::text("timer");
                    f.bin(rt::BinaryOp::StrictEq, &l14, &l15)?
                }) {
                    {
                        let l16 = rt::make::text("Timer");
                        let l17 = rt::make::text("");
                        let l18 = rt::make::text("Timer");
                        let l19 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l16, l17, l18, l19])?
                    }
                } else {
                    if rt::make::truthy(&{
                        let l20 = l1.clone();
                        let l21 = rt::make::text("stopwatch");
                        f.bin(rt::BinaryOp::StrictEq, &l20, &l21)?
                    }) {
                        {
                            let l22 = rt::make::text("Stopwatch");
                            let l23 = rt::make::text("");
                            let l24 = rt::make::text("Stopwatch");
                            let l25 = rt::make::text("");
                            f.builtin(rt::Builtin::Message, &[l22, l23, l24, l25])?
                        }
                    } else {
                        if rt::make::truthy(&{
                            let l26 = l1.clone();
                            let l27 = rt::make::text("music");
                            f.bin(rt::BinaryOp::StrictEq, &l26, &l27)?
                        }) {
                            {
                                let l28 = rt::make::text("Music");
                                let l29 = rt::make::text("");
                                let l30 = rt::make::text("Music");
                                let l31 = rt::make::text("");
                                f.builtin(rt::Builtin::Message, &[l28, l29, l30, l31])?
                            }
                        } else {
                            if rt::make::truthy(&{
                                let l32 = l1.clone();
                                let l33 = rt::make::text("settings");
                                f.bin(rt::BinaryOp::StrictEq, &l32, &l33)?
                            }) {
                                {
                                    let l34 = rt::make::text("Settings");
                                    let l35 = rt::make::text("");
                                    let l36 = rt::make::text("Settings");
                                    let l37 = rt::make::text("");
                                    f.builtin(rt::Builtin::Message, &[l34, l35, l36, l37])?
                                }
                            } else {
                                if rt::make::truthy(&{
                                    let l38 = l1.clone();
                                    let l39 = rt::make::text("notifications");
                                    f.bin(rt::BinaryOp::StrictEq, &l38, &l39)?
                                }) {
                                    {
                                        let l40 = rt::make::text("Notifications");
                                        let l41 = rt::make::text("");
                                        let l42 = rt::make::text("Notifications");
                                        let l43 = rt::make::text("");
                                        f.builtin(rt::Builtin::Message, &[l40, l41, l42, l43])?
                                    }
                                } else {
                                    if rt::make::truthy(&{
                                        let l44 = l1.clone();
                                        let l45 = rt::make::text("notification");
                                        f.bin(rt::BinaryOp::StrictEq, &l44, &l45)?
                                    }) {
                                        {
                                            let l46 = rt::make::text("Message");
                                            let l47 = rt::make::text("");
                                            let l48 = rt::make::text("Message");
                                            let l49 = rt::make::text("");
                                            f.builtin(rt::Builtin::Message, &[l46, l47, l48, l49])?
                                        }
                                    } else {
                                        if rt::make::truthy(&{
                                            let l50 = l1.clone();
                                            let l51 = rt::make::text("launcher");
                                            f.bin(rt::BinaryOp::StrictEq, &l50, &l51)?
                                        }) {
                                            {
                                                let l52 = rt::make::text("Apps");
                                                let l53 = rt::make::text("");
                                                let l54 = rt::make::text("Apps");
                                                let l55 = rt::make::text("");
                                                f.builtin(
                                                    rt::Builtin::Message,
                                                    &[l52, l53, l54, l55],
                                                )?
                                            }
                                        } else {
                                            {
                                                let l56 = rt::make::text("Face");
                                                let l57 = rt::make::text("");
                                                let l58 = rt::make::text("Face");
                                                let l59 = rt::make::text("");
                                                f.builtin(
                                                    rt::Builtin::Message,
                                                    &[l56, l57, l58, l59],
                                                )?
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:413:5
fn e55(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
    return Ok(
        if rt::make::truthy(&{
            let l7 = l1.clone();
            let l8 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
        }) {
            {
                let l9 = rt::make::text("SUN");
                let l10 = rt::make::text("");
                let l11 = rt::make::text("SUN");
                let l12 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l9, l10, l11, l12])?
            }
        } else {
            if rt::make::truthy(&{
                let l13 = l1.clone();
                let l14 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l13, &l14)?
            }) {
                {
                    let l15 = rt::make::text("MON");
                    let l16 = rt::make::text("");
                    let l17 = rt::make::text("MON");
                    let l18 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l15, l16, l17, l18])?
                }
            } else {
                if rt::make::truthy(&{
                    let l19 = l1.clone();
                    let l20 = rt::Value::Real(2.0_f64);
                    f.bin(rt::BinaryOp::StrictEq, &l19, &l20)?
                }) {
                    {
                        let l21 = rt::make::text("TUE");
                        let l22 = rt::make::text("");
                        let l23 = rt::make::text("TUE");
                        let l24 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l21, l22, l23, l24])?
                    }
                } else {
                    if rt::make::truthy(&{
                        let l25 = l1.clone();
                        let l26 = rt::Value::Real(3.0_f64);
                        f.bin(rt::BinaryOp::StrictEq, &l25, &l26)?
                    }) {
                        {
                            let l27 = rt::make::text("WED");
                            let l28 = rt::make::text("");
                            let l29 = rt::make::text("WED");
                            let l30 = rt::make::text("");
                            f.builtin(rt::Builtin::Message, &[l27, l28, l29, l30])?
                        }
                    } else {
                        if rt::make::truthy(&{
                            let l31 = l1.clone();
                            let l32 = rt::Value::Real(4.0_f64);
                            f.bin(rt::BinaryOp::StrictEq, &l31, &l32)?
                        }) {
                            {
                                let l33 = rt::make::text("THU");
                                let l34 = rt::make::text("");
                                let l35 = rt::make::text("THU");
                                let l36 = rt::make::text("");
                                f.builtin(rt::Builtin::Message, &[l33, l34, l35, l36])?
                            }
                        } else {
                            if rt::make::truthy(&{
                                let l37 = l1.clone();
                                let l38 = rt::Value::Real(5.0_f64);
                                f.bin(rt::BinaryOp::StrictEq, &l37, &l38)?
                            }) {
                                {
                                    let l39 = rt::make::text("FRI");
                                    let l40 = rt::make::text("");
                                    let l41 = rt::make::text("FRI");
                                    let l42 = rt::make::text("");
                                    f.builtin(rt::Builtin::Message, &[l39, l40, l41, l42])?
                                }
                            } else {
                                {
                                    let l43 = rt::make::text("SAT");
                                    let l44 = rt::make::text("");
                                    let l45 = rt::make::text("SAT");
                                    let l46 = rt::make::text("");
                                    f.builtin(rt::Builtin::Message, &[l43, l44, l45, l46])?
                                }
                            }
                        }
                    }
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// Watch:418:5
fn e56(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
    return Ok(
        if rt::make::truthy(&{
            let l7 = l1.clone();
            let l8 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
        }) {
            {
                let l9 = rt::make::text("JAN");
                let l10 = rt::make::text("");
                let l11 = rt::make::text("JAN");
                let l12 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l9, l10, l11, l12])?
            }
        } else {
            if rt::make::truthy(&{
                let l13 = l1.clone();
                let l14 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::StrictEq, &l13, &l14)?
            }) {
                {
                    let l15 = rt::make::text("FEB");
                    let l16 = rt::make::text("");
                    let l17 = rt::make::text("FEB");
                    let l18 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l15, l16, l17, l18])?
                }
            } else {
                if rt::make::truthy(&{
                    let l19 = l1.clone();
                    let l20 = rt::Value::Real(2.0_f64);
                    f.bin(rt::BinaryOp::StrictEq, &l19, &l20)?
                }) {
                    {
                        let l21 = rt::make::text("MAR");
                        let l22 = rt::make::text("");
                        let l23 = rt::make::text("MAR");
                        let l24 = rt::make::text("");
                        f.builtin(rt::Builtin::Message, &[l21, l22, l23, l24])?
                    }
                } else {
                    if rt::make::truthy(&{
                        let l25 = l1.clone();
                        let l26 = rt::Value::Real(3.0_f64);
                        f.bin(rt::BinaryOp::StrictEq, &l25, &l26)?
                    }) {
                        {
                            let l27 = rt::make::text("APR");
                            let l28 = rt::make::text("");
                            let l29 = rt::make::text("APR");
                            let l30 = rt::make::text("");
                            f.builtin(rt::Builtin::Message, &[l27, l28, l29, l30])?
                        }
                    } else {
                        if rt::make::truthy(&{
                            let l31 = l1.clone();
                            let l32 = rt::Value::Real(4.0_f64);
                            f.bin(rt::BinaryOp::StrictEq, &l31, &l32)?
                        }) {
                            {
                                let l33 = rt::make::text("MAY");
                                let l34 = rt::make::text("");
                                let l35 = rt::make::text("MAY");
                                let l36 = rt::make::text("");
                                f.builtin(rt::Builtin::Message, &[l33, l34, l35, l36])?
                            }
                        } else {
                            if rt::make::truthy(&{
                                let l37 = l1.clone();
                                let l38 = rt::Value::Real(5.0_f64);
                                f.bin(rt::BinaryOp::StrictEq, &l37, &l38)?
                            }) {
                                {
                                    let l39 = rt::make::text("JUN");
                                    let l40 = rt::make::text("");
                                    let l41 = rt::make::text("JUN");
                                    let l42 = rt::make::text("");
                                    f.builtin(rt::Builtin::Message, &[l39, l40, l41, l42])?
                                }
                            } else {
                                if rt::make::truthy(&{
                                    let l43 = l1.clone();
                                    let l44 = rt::Value::Real(6.0_f64);
                                    f.bin(rt::BinaryOp::StrictEq, &l43, &l44)?
                                }) {
                                    {
                                        let l45 = rt::make::text("JUL");
                                        let l46 = rt::make::text("");
                                        let l47 = rt::make::text("JUL");
                                        let l48 = rt::make::text("");
                                        f.builtin(rt::Builtin::Message, &[l45, l46, l47, l48])?
                                    }
                                } else {
                                    if rt::make::truthy(&{
                                        let l49 = l1.clone();
                                        let l50 = rt::Value::Real(7.0_f64);
                                        f.bin(rt::BinaryOp::StrictEq, &l49, &l50)?
                                    }) {
                                        {
                                            let l51 = rt::make::text("AUG");
                                            let l52 = rt::make::text("");
                                            let l53 = rt::make::text("AUG");
                                            let l54 = rt::make::text("");
                                            f.builtin(rt::Builtin::Message, &[l51, l52, l53, l54])?
                                        }
                                    } else {
                                        if rt::make::truthy(&{
                                            let l55 = l1.clone();
                                            let l56 = rt::Value::Real(8.0_f64);
                                            f.bin(rt::BinaryOp::StrictEq, &l55, &l56)?
                                        }) {
                                            {
                                                let l57 = rt::make::text("SEP");
                                                let l58 = rt::make::text("");
                                                let l59 = rt::make::text("SEP");
                                                let l60 = rt::make::text("");
                                                f.builtin(
                                                    rt::Builtin::Message,
                                                    &[l57, l58, l59, l60],
                                                )?
                                            }
                                        } else {
                                            if rt::make::truthy(&{
                                                let l61 = l1.clone();
                                                let l62 = rt::Value::Real(9.0_f64);
                                                f.bin(rt::BinaryOp::StrictEq, &l61, &l62)?
                                            }) {
                                                {
                                                    let l63 = rt::make::text("OCT");
                                                    let l64 = rt::make::text("");
                                                    let l65 = rt::make::text("OCT");
                                                    let l66 = rt::make::text("");
                                                    f.builtin(
                                                        rt::Builtin::Message,
                                                        &[l63, l64, l65, l66],
                                                    )?
                                                }
                                            } else {
                                                if rt::make::truthy(&{
                                                    let l67 = l1.clone();
                                                    let l68 = rt::Value::Real(10.0_f64);
                                                    f.bin(rt::BinaryOp::StrictEq, &l67, &l68)?
                                                }) {
                                                    {
                                                        let l69 = rt::make::text("NOV");
                                                        let l70 = rt::make::text("");
                                                        let l71 = rt::make::text("NOV");
                                                        let l72 = rt::make::text("");
                                                        f.builtin(
                                                            rt::Builtin::Message,
                                                            &[l69, l70, l71, l72],
                                                        )?
                                                    }
                                                } else {
                                                    {
                                                        let l73 = rt::make::text("DEC");
                                                        let l74 = rt::make::text("");
                                                        let l75 = rt::make::text("DEC");
                                                        let l76 = rt::make::text("");
                                                        f.builtin(
                                                            rt::Builtin::Message,
                                                            &[l73, l74, l75, l76],
                                                        )?
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    );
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

fn s1_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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

fn s1_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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

fn s1_f2(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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

fn s1_f3(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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

fn s1_f4(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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

fn s1_f5(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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

fn s1_f6(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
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
                        s1_f0(f, &[l10, l11, l12])?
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

fn s2_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l3 = {
        let l2 = s2_c0(f)?;
        f.script().get(&l2, "length")?
    };
    return Ok({
        let l12 = {
            let l10 = s2_c0(f)?;
            let l11 = {
                let l8 = {
                    let l6 = {
                        let l4 = l1.clone();
                        let l5 = l3.clone();
                        f.bin(rt::BinaryOp::Rem, &l4, &l5)?
                    };
                    let l7 = l3.clone();
                    f.bin(rt::BinaryOp::Add, &l6, &l7)?
                };
                let l9 = l3.clone();
                f.bin(rt::BinaryOp::Rem, &l8, &l9)?
            };
            f.script().index(&l10, &l11)?
        };
        if rt::make::nullish(&l12) {
            s2_c1(f)?
        } else {
            l12
        }
    });
    Ok(rt::Value::Undefined)
}

fn s2_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([
        rt::make::record([
            ("title", rt::make::text("Glass Rain")),
            ("artist", rt::make::text("Kōri Static")),
            ("seconds", rt::Value::Real(214.0_f64)),
        ]),
        rt::make::record([
            ("title", rt::make::text("Night Shift Halo")),
            ("artist", rt::make::text("Vanta Loop")),
            ("seconds", rt::Value::Real(187.0_f64)),
        ]),
        rt::make::record([
            ("title", rt::make::text("Signal Under Ice")),
            ("artist", rt::make::text("Nordlys Grid")),
            ("seconds", rt::Value::Real(243.0_f64)),
        ]),
        rt::make::record([
            ("title", rt::make::text("Chrome Lullaby")),
            ("artist", rt::make::text("Hex & Ember")),
            ("seconds", rt::Value::Real(201.0_f64)),
        ]),
    ]))
}

fn s2_c1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::record([
        ("title", rt::make::text("Glass Rain")),
        ("artist", rt::make::text("Kōri Static")),
        ("seconds", rt::Value::Real(214.0_f64)),
    ]))
}

fn s3_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = rt::make::list([]);
    'l3: for l5 in f.items(&s3_c0(f)?)? {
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

fn s3_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l13 = 'l2: {
        let l12 = s3_c0(f)?;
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
            s3_c1(f)?
        } else {
            l16
        }
    });
    Ok(rt::Value::Undefined)
}

fn s3_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

fn s3_c1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::record([
        ("id", rt::Value::Real(0.0_f64)),
        ("kind", rt::make::text("message")),
        ("from", rt::make::text("")),
        ("glyph", rt::make::text("")),
        ("minutesAgo", rt::Value::Real(0.0_f64)),
    ]))
}
