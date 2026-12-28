use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "WorkoutPage",
    content: [
        140, 12, 193, 255, 171, 237, 174, 75, 227, 220, 197, 240, 176, 88, 101, 95, 89, 234, 137,
        200, 19, 152, 243, 82, 34, 235, 153, 150, 112, 230, 6, 32,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "going",
        kind: rt::Kind::Bool,
        write: false,
    }],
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
    scripts: &["logic/watch.ts", "logic/health.ts"],
};

// WorkoutPage:12:35
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l9 = {
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "workout")?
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
                    f.get(&l6, "workout")?
                };
                let l8 = rt::make::text("paused");
                f.bin(rt::BinaryOp::StrictEq, &l7, &l8)?
            }
        }
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:15:16
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:16:12
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:17:15
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "workout")?
            };
            let l4 = rt::make::text("done");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l5 = rt::make::text("RUN COMPLETE");
                let l6 = rt::make::text("");
                let l7 = rt::make::text("RUN COMPLETE");
                let l8 = rt::make::text("");
                f.builtin(rt::Builtin::Message, &[l5, l6, l7, l8])?
            }
        } else {
            if rt::make::truthy(&{
                let l11 = {
                    let l10 = {
                        let l9 = p0.clone();
                        f.peek(&l9, "watch")?
                    };
                    f.get(&l10, "workout")?
                };
                let l12 = rt::make::text("paused");
                f.bin(rt::BinaryOp::StrictEq, &l11, &l12)?
            }) {
                {
                    let l13 = rt::make::text("PAUSED");
                    let l14 = rt::make::text("");
                    let l15 = rt::make::text("PAUSED");
                    let l16 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l13, l14, l15, l16])?
                }
            } else {
                {
                    let l17 = rt::make::text("OUTDOOR RUN");
                    let l18 = rt::make::text("");
                    let l19 = rt::make::text("OUTDOOR RUN");
                    let l20 = rt::make::text("");
                    f.builtin(rt::Builtin::Message, &[l17, l18, l19, l20])?
                }
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// WorkoutPage:22:27
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:24:18
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "workout")?
        };
        let l4 = rt::make::text("idle");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:29:20
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:30:19
fn e7(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:33:31
fn e8(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:36:31
fn e9(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:40:35
fn e10(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:44:24
fn e11(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:49:20
fn e12(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:50:19
fn e13(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:54:24
fn e14(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "startWorkout", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// WorkoutPage:60:23
fn e15(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "parent")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:61:18
fn e16(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l6 = {
            let l1 = p0.clone();
            f.get(&l1, "going")?
        };
        if rt::make::truthy(&l6) {
            l6
        } else {
            {
                let l4 = {
                    let l3 = {
                        let l2 = p0.clone();
                        f.peek(&l2, "watch")?
                    };
                    f.get(&l3, "workout")?
                };
                let l5 = rt::make::text("done");
                f.bin(rt::BinaryOp::StrictEq, &l4, &l5)?
            }
        }
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:64:39
fn e17(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:65:16
fn e18(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "round")?
        }) {
            rt::Value::Real(84.0_f64)
        } else {
            rt::Value::Real(66.0_f64)
        },
    );
    Ok(rt::Value::Undefined)
}

// WorkoutPage:66:19
fn e19(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l5 = {
            let l3 = {
                let l2 = {
                    let l1 = p1.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "workoutSeconds")?
            };
            let l4 = rt::Value::Real(1000.0_f64);
            f.bin(rt::BinaryOp::Mul, &l3, &l4)?
        };
        s0_f5(f, &[l5])?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:67:20
fn e20(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "watch")?
                };
                f.get(&l2, "workout")?
            };
            let l4 = rt::make::text("paused");
            f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
        }) {
            {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "theme")?
                };
                f.get(&l6, "amber")?
            }
        } else {
            {
                let l8 = {
                    let l7 = p0.clone();
                    f.peek(&l7, "theme")?
                };
                f.get(&l8, "text")?
            }
        },
    );
    Ok(rt::Value::Undefined)
}

// WorkoutPage:73:39
fn e21(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:74:26
fn e22(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bottom")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:80:27
fn e23(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:81:28
fn e24(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:89:28
fn e25(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:97:27
fn e26(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l6 = {
            let l1 = f.mark();
            let l4 = {
                let l3 = {
                    let l2 = p1.clone();
                    f.peek(&l2, "watch")?
                };
                f.hand(&l3, "workoutSeconds")?
            };
            let l5 = s1_f4(f, &[l4])?;
            f.handed_back(l1, l5)?
        };
        let l7 = rt::Value::Real(2.0_f64);
        f.call(&l6, "toFixed", &[l7], true)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:98:28
fn e27(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:106:28
fn e28(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:114:27
fn e29(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l6 = rt::make::text("");
        let l7 = {
            let l1 = f.mark();
            let l4 = {
                let l3 = {
                    let l2 = p1.clone();
                    f.peek(&l2, "watch")?
                };
                f.hand(&l3, "workoutSeconds")?
            };
            let l5 = s1_f5(f, &[l4])?;
            f.handed_back(l1, l5)?
        };
        f.bin(rt::BinaryOp::Add, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:115:28
fn e30(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:123:28
fn e31(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:132:35
fn e32(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:133:25
fn e33(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:134:31
fn e34(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:136:18
fn e35(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Bool(f.bool(o0, p0)?));
}

// WorkoutPage:138:22
fn e36(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "workout")?
        };
        let l4 = rt::make::text("paused");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:139:20
fn e37(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:140:19
fn e38(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "red")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:143:24
fn e39(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "endWorkout", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// WorkoutPage:146:22
fn e40(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "workout")?
        };
        let l4 = rt::make::text("running");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:147:20
fn e41(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:150:24
fn e42(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "pauseWorkout", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// WorkoutPage:153:22
fn e43(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "workout")?
        };
        let l4 = rt::make::text("paused");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:154:20
fn e44(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:155:19
fn e45(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:159:24
fn e46(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "resumeWorkout", &[], false)?;
        f.still(l3)?;
        l4
    };
    return Ok(rt::Value::Undefined);
    Ok(rt::Value::Undefined)
}

// WorkoutPage:163:35
fn e47(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:164:25
fn e48(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:165:31
fn e49(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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

// WorkoutPage:166:18
fn e50(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = {
            let l2 = {
                let l1 = p0.clone();
                f.peek(&l1, "watch")?
            };
            f.get(&l2, "workout")?
        };
        let l4 = rt::make::text("done");
        f.bin(rt::BinaryOp::StrictEq, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:167:16
fn e51(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "theme")?
    });
    Ok(rt::Value::Undefined)
}

// WorkoutPage:171:20
fn e52(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let (l1, l3) = {
            let l2 = p0.clone();
            f.look(&l2, "watch")?
        };
        let l4 = f.call(&l1, "closeWorkout", &[], false)?;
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
