use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        83, 95, 213, 133, 243, 23, 167, 83, 94, 36, 200, 186, 98, 22, 253, 222, 91, 160, 155, 101,
        16, 162, 199, 145, 108, 139, 229, 40, 225, 230, 146, 192,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3), Some(e4), Some(e5)],
    scripts: &["pulse.ts"],
};

// Main:7:36
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l1 = f.mark();
        let l3 = {
            let l2 = p1.clone();
            f.hand(&l2, "bpm")?
        };
        let l4 = s0_f1(f, &[l3])?;
        f.handed_back(l1, l4)?
    });
    Ok(rt::Value::Undefined)
}

// Main:8:35
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l5 = {
            let l1 = f.mark();
            let l3 = {
                let l2 = p1.clone();
                f.hand(&l2, "bpm")?
            };
            let l4 = s0_f3(f, &[l3])?;
            f.handed_back(l1, l4)?
        };
        f.get(&l5, "zone")?
    });
    Ok(rt::Value::Undefined)
}

// Main:9:36
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p1 = f.param(1)?;
    return Ok({
        let l5 = {
            let l1 = f.mark();
            let l3 = {
                let l2 = p1.clone();
                f.hand(&l2, "bpm")?
            };
            let l4 = s0_f3(f, &[l3])?;
            f.handed_back(l1, l4)?
        };
        f.get(&l5, "bpm")?
    });
    Ok(rt::Value::Undefined)
}

// Main:10:32
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::make::list([
            rt::Value::Real(1.0_f64),
            rt::Value::Real(2.0_f64),
            rt::Value::Real(3.0_f64),
        ]);
        s0_f2(f, &[l1])?
    });
    Ok(rt::Value::Undefined)
}

// Main:11:33
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = rt::make::list([]);
        s0_f4(f, &[l1])?
    });
    Ok(rt::Value::Undefined)
}

// Main:12:35
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok({
        let l1 = s0_c0(f)?;
        f.get(&l1, "length")?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f0(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(
        if rt::make::truthy(&{
            let l5 = l1.clone();
            let l6 = {
                let l4 = {
                    let l2 = s0_c0(f)?;
                    let l3 = rt::Value::Real(1.0_f64);
                    f.script().index(&l2, &l3)?
                };
                if rt::make::nullish(&l4) {
                    rt::Value::Real(150.0_f64)
                } else {
                    l4
                }
            };
            f.bin(rt::BinaryOp::Lt, &l5, &l6)?
        }) {
            rt::make::text("easy")
        } else {
            rt::make::text("hard")
        },
    );
    Ok(rt::Value::Undefined)
}

fn s0_f1(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l6 = {
            let l4 = {
                let l2 = l1.clone();
                let l3 = rt::Value::Real(1.0_f64);
                f.script().call(&l2, "toFixed", &[l3], true)?
            };
            let l5 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l4, &l5)?
        };
        let l7 = s0_c1(f)?;
        f.bin(rt::BinaryOp::Add, &l6, &l7)?
    });
    Ok(rt::Value::Undefined)
}

fn s0_f2(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    let mut l2 = rt::Value::Real(0.0_f64);
    'l3: for l5 in f.items(&l1.clone())? {
        f.tick()?;
        let mut l6 = l5;
        'b4: {
            let _ = {
                let l8 = l2.clone();
                let l7 = l6.clone();
                let l7 = f.bin(rt::BinaryOp::Add, &l8, &l7)?;
                l2 = l7.clone();
                l7
            };
        }
    }
    return Ok(l2.clone());
    Ok(rt::Value::Undefined)
}

fn s0_f3(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok(rt::make::record([
        ("bpm", {
            let l2 = l1.clone();
            f.builtin(rt::Builtin::MathRound, &[l2])?
        }),
        ("zone", {
            let l3 = l1.clone();
            s0_f0(f, &[l3])?
        }),
    ]));
    Ok(rt::Value::Undefined)
}

fn s0_f4(f: &rt::Frame<'_>, args: &[rt::Value]) -> Result<rt::Value, rt::Stop> {
    let mut l1 = args.get(0).cloned().unwrap_or(rt::Value::Undefined);
    return Ok({
        let l5 = {
            let l2 = l1.clone();
            let l3 = rt::Value::Real(0.0_f64);
            f.script().index(&l2, &l3)?
        };
        if rt::make::nullish(&l5) {
            {
                let l4 = rt::Value::Real(1.0_f64);
                f.unary(rt::UnaryOp::Neg, &l4)?
            }
        } else {
            l5
        }
    });
    Ok(rt::Value::Undefined)
}

fn s0_c0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    f.shared()?;
    Ok(rt::make::list([
        rt::Value::Real(60.0_f64),
        rt::Value::Real(150.0_f64),
    ]))
}

fn s0_c1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    Ok(rt::make::text("bpm"))
}
