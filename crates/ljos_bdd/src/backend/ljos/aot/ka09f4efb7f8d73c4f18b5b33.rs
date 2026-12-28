use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        160, 159, 78, 251, 127, 141, 115, 196, 241, 139, 91, 51, 248, 110, 81, 252, 96, 192, 236,
        46, 85, 120, 222, 97, 183, 175, 34, 204, 59, 115, 242, 22,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "heard",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "heard",
            kind: rt::Kind::Number,
            write: true,
        },
    ],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Main:10:19
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let mut a0 = f.arg_num(0)?;
    let _ = {
        let l1 = (f.num(o0, p0)? + 1.0_f64);
        f.set(o0, p1, rt::Value::Real(l1))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// Main:12:11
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
    let _ = {
        let l4 = p0.clone();
        let l6 = {
            let l5 = p0.clone();
            f.get(&l5, "count")?
        };
        f.call(&l4, "told", &[l6], false)?
    };
    let _ = {
        let l12 = p0.clone();
        let l13 = {
            let l10 = rt::make::text("n ");
            let l11 = {
                let l9 = rt::make::list([
                    {
                        let l7 = p0.clone();
                        f.get(&l7, "count")?
                    },
                    {
                        let l8 = p0.clone();
                        f.get(&l8, "heard")?
                    },
                ]);
                f.builtin(rt::Builtin::String, &[l9])?
            };
            f.bin(rt::BinaryOp::Add, &l10, &l11)?
        };
        f.put(&l12, "text", l13.clone())?;
        l13
    };
    Ok(rt::Value::Undefined)
}
