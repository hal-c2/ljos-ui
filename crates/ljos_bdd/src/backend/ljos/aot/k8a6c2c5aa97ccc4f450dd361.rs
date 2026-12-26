use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "StopwatchPage",
    content: [
        138, 108, 44, 90, 169, 124, 204, 79, 69, 13, 211, 97, 217, 147, 44, 176, 206, 195, 211,
        179, 130, 204, 174, 144, 249, 116, 21, 94, 112, 69, 27, 211,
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
    ],
    scripts: &["logic/watch.ts"],
};

// StopwatchPage:12:16
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:13:12
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(50.0_f64)
        } else {
            rt::Value::Real(24.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:19:35
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// StopwatchPage:20:12
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(104.0_f64)
        } else {
            rt::Value::Real(90.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:21:15
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l4 = {
            let l3 = {
                let l2 = p1.clone();
                f.peek(&l2, "watch")?
            };
            f.hand(&l3, "stopwatchMs")?
        };
        let l5 = s0_f6(f, &[l4])?;
        f.handed_back(l1, l5)?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:22:16
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "stopwatchRunning")?
        }) {
            {
                let l4 = {
                    let l3 = p0.clone();
                    f.peek(&l3, "theme")?
                };
                f.get(&l4, "text")?
            }
        } else {
            {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "theme")?
                };
                f.get(&l6, "muted")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:29:35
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

// StopwatchPage:30:22
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:35:20
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l4 = {
            let l3 = {
                let l2 = p1.clone();
                f.peek(&l2, "watch")?
            };
            f.hand(&l3, "lapTimes")?
        };
        let l5 = rt::Value::Real(3.0_f64);
        let l6 = s0_f9(f, &[l4, l5])?;
        f.handed_back(l1, l6)?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:40:23
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l1 = rt::make::text("Lap {0}   {1}");
        let l2 = rt::make::text("");
        let l3 = rt::make::text("Lap {0}   {1}");
        let l4 = rt::make::text("0,1");
        let l10 = {
            let l8 = {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "watch")?
                };
                f.get(&l6, "laps")?
            };
            let l9 = {
                let l7 = p1.clone();
                f.get(&l7, "index")?
            };
            f.bin(rt::BinaryOp::Sub, &l8, &l9)?
        };
        let l15 = {
            let l11 = f.mark();
            let l13 = {
                let l12 = p1.clone();
                f.hand(&l12, "modelData")?
            };
            let l14 = s0_f6(f, &[l13])?;
            f.handed_back(l11, l14)?
        };
        f.builtin(rt::Builtin::Message, &[l1, l2, l3, l4, l10, l15])?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:41:24
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "index")?
            };
            let l3 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::StrictEq, &l2, &l3)?
        }) {
            {
                let l5 = {
                    let l4 = p1.clone();
                    f.peek(&l4, "theme")?
                };
                f.get(&l5, "cyan")?
            }
        } else {
            {
                let l7 = {
                    let l6 = p1.clone();
                    f.peek(&l6, "theme")?
                };
                f.get(&l7, "muted")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:49:35
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// StopwatchPage:50:25
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// StopwatchPage:51:31
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(44.0_f64)
        } else {
            rt::Value::Real(30.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:54:20
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:55:20
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "stopwatchRunning")?
        }) {
            rt::make::text("flag")
        } else {
            rt::make::text("close")
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:56:20
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "stopwatchRunning")?
        }) {
            {
                let l3 = rt::make::text("Lap");
                let l4 = rt::make::text("");
                let l5 = rt::make::text("Lap");
                let l6 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l3, l4, l5, l6])?
            }
        } else {
            {
                let l7 = rt::make::text("Reset");
                let l8 = rt::make::text("");
                let l9 = rt::make::text("Reset");
                let l10 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l7, l8, l9, l10])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:57:24
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = if rt::make::truthy(&{
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "stopwatchRunning")?
    }) {
        {
            let (l3, l5) = {
                let l4 = p0.clone();
                f.look(&l4, "watch")?
            };
            let l6 = f.call(&l3, "lap", &[], false)?;
            f.still(l5)?;
            l6
        }
    } else {
        {
            let (l7, l9) = {
                let l8 = p0.clone();
                f.look(&l8, "watch")?
            };
            let l10 = f.call(&l7, "resetStopwatch", &[], false)?;
            f.still(l9)?;
            l10
        }
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// StopwatchPage:60:20
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// StopwatchPage:61:19
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "stopwatchRunning")?
        }) {
            {
                let l4 = {
                    let l3 = p0.clone();
                    f.peek(&l3, "theme")?
                };
                f.get(&l4, "red")?
            }
        } else {
            {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "theme")?
                };
                f.get(&l6, "green")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:62:20
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "stopwatchRunning")?
        }) {
            rt::make::text("pause")
        } else {
            rt::make::text("play")
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:63:19
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "stopwatchRunning")?
        }) {
            {
                let l3 = rt::make::text("Stop stopwatch");
                let l4 = rt::make::text("");
                let l5 = rt::make::text("Stop stopwatch");
                let l6 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l3, l4, l5, l6])?
            }
        } else {
            {
                let l7 = rt::make::text("Start stopwatch");
                let l8 = rt::make::text("");
                let l9 = rt::make::text("Start stopwatch");
                let l10 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l7, l8, l9, l10])?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// StopwatchPage:65:24
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = if rt::make::truthy(&{
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "watch")?
        };
        f.get(&l2, "stopwatchRunning")?
    }) {
        {
            let (l3, l5) = {
                let l4 = p0.clone();
                f.look(&l4, "watch")?
            };
            let l6 = f.call(&l3, "stopStopwatch", &[], false)?;
            f.still(l5)?;
            l6
        }
    } else {
        {
            let (l7, l9) = {
                let l8 = p0.clone();
                f.look(&l8, "watch")?
            };
            let l10 = f.call(&l7, "startStopwatch", &[], false)?;
            f.still(l9)?;
            l10
        }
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
