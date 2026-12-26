use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        236, 54, 151, 3, 109, 159, 37, 149, 89, 29, 59, 114, 49, 100, 59, 84, 11, 28, 27, 159, 101,
        24, 223, 42, 225, 215, 11, 196, 186, 199, 65, 219,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "count",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "changes",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "changes",
            kind: rt::Kind::Number,
            write: true,
        },
    ],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Main:7:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 2.0_f64)));
}

// Main:10:27
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 1)?;
    let p1 = f.prop(o0, 2)?;
    let _ = {
        let l1 = (f.num(o0, p0)? + 1.0_f64);
        f.set(o0, p1, rt::Value::Real(l1))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// Main:12:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = f.get(&l1, "count")?;
        let l2 = rt::Value::Real(1.0_f64);
        let l2 = f.bin(rt::BinaryOp::Add, &l3, &l2)?;
        f.put(&l1, "count", l2.clone())?;
        l2
    };
    let _ = {
        let l9 = p0.clone();
        let l10 = {
            let l7 = rt::make::text("n ");
            let l8 = {
                let l6 = rt::make::list([
                    {
                        let l4 = p0.clone();
                        f.get(&l4, "count")?
                    },
                    {
                        let l5 = p0.clone();
                        f.get(&l5, "twice")?
                    },
                ]);
                f.builtin(rt::Builtin::String, &[l6])?
            };
            f.bin(rt::BinaryOp::Add, &l7, &l8)?
        };
        f.put(&l9, "text", l10.clone())?;
        l10
    };
    Ok(rt::Value::Undefined)
}
