use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        12, 253, 162, 134, 37, 182, 210, 127, 154, 145, 238, 161, 233, 5, 242, 157, 46, 139, 160,
        56, 221, 138, 113, 199, 100, 65, 144, 130, 213, 188, 125, 22,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "count",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[
        rt::MethodSite {
            name: "describe",
            expr: 2,
        },
        rt::MethodSite {
            name: "describe",
            expr: 4,
        },
    ],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3), Some(e4)],
    scripts: &[],
};

// Main:7:36
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    f.guard(o0, 0)?;
    return Ok(rt::Value::String({
        let mut l1 = f.num(o0, p0)?;
        'r1: {
            let _ = {
                let l2 = rt::js::bit_or(l1, 0.0_f64);
                l1 = l2;
                l2
            };
            break 'r1 if (l1 > 1.0_f64) {
                rt::js::concat(&rt::js::number_text(l1), &(rt::Atom::from(" items")))
            } else {
                rt::Atom::from("one item")
            };
            unreachable!()
        }
    }));
}

// Main:8:36
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let o1 = f.object(0, 1)?;
    let p0 = f.prop(o0, 0)?;
    f.guard(o1, 1)?;
    return Ok(rt::Value::String({
        let mut l1 = (f.num(o0, p0)? + 1.0_f64);
        'r1: {
            let _ = {
                let l2 = rt::js::bit_or(l1, 0.0_f64);
                l1 = l2;
                l2
            };
            break 'r1 rt::js::concat(&(rt::Atom::from("#")), &rt::js::number_text(l1));
            unreachable!()
        }
    }));
}

// Main:9:13
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
            let l8 = rt::Value::Real(1.0_f64);
            f.bin(rt::BinaryOp::Gt, &l7, &l8)?
        }) {
            {
                let l9 = l1.clone();
                let l10 = rt::make::text(" items");
                f.bin(rt::BinaryOp::Add, &l9, &l10)?
            }
        } else {
            rt::make::text("one item")
        },
    );
    Ok(rt::Value::Undefined)
}

// Main:12:13
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
        let l10 = p0.clone();
        let l11 = {
            let l8 = {
                let l7 = p0.clone();
                f.get(&l7, "count")?
            };
            let l9 = l1.clone();
            f.bin(rt::BinaryOp::Add, &l8, &l9)?
        };
        f.put(&l10, "count", l11.clone())?;
        l11
    };
    let _ = {
        let l15 = p0.clone();
        let l13 = f.number(&f.get(&l15, "bumps")?)?;
        let l14 = l13 + 1.0;
        f.put(&l15, "bumps", rt::Value::Real(l14))?;
        rt::Value::Real(l13)
    };
    Ok(rt::Value::Undefined)
}

// Main:18:17
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
    return Ok({
        let l7 = rt::make::text("#");
        let l8 = l1.clone();
        f.bin(rt::BinaryOp::Add, &l7, &l8)?
    });
    Ok(rt::Value::Undefined)
}
