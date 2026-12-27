use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        134, 174, 118, 108, 14, 111, 175, 254, 115, 66, 73, 148, 7, 202, 152, 236, 220, 102, 215,
        233, 74, 37, 38, 112, 140, 252, 137, 118, 8, 7, 62, 72,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "count",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Main:6:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 2.0_f64)));
}

// Main:8:11
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l3 = f.get(&l1, "count")?;
        let l2 = rt::Value::Real(1.0_f64);
        let l2 = f.bin(rt::BinaryOp::Add, &l3, &l2)?;
        f.put(&l1, "count", l2.clone())?;
        l2
    };
    if rt::make::truthy(&{
        let l5 = {
            let l4 = p0.clone();
            f.get(&l4, "twice")?
        };
        let l6 = rt::Value::Real(1.0_f64);
        f.bin(rt::BinaryOp::Gt, &l5, &l6)?
    }) {
        let _ = {
            let l11 = p0.clone();
            let l12 = {
                let l9 = rt::make::text("n ");
                let l10 = {
                    let l8 = rt::make::list([{
                        let l7 = p0.clone();
                        f.get(&l7, "twice")?
                    }]);
                    f.builtin(rt::Builtin::String, &[l8])?
                };
                f.bin(rt::BinaryOp::Add, &l9, &l10)?
            };
            f.put(&l11, "text", l12.clone())?;
            l12
        };
    } else {
        let _ = {
            let l14 = p0.clone();
            let l15 = rt::make::text("low");
            f.put(&l14, "text", l15.clone())?;
            l15
        };
    }
    Ok(rt::Value::Undefined)
}
