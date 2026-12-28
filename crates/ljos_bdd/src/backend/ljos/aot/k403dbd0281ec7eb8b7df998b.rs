use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        64, 61, 189, 2, 129, 236, 126, 184, 183, 223, 153, 139, 163, 194, 18, 219, 73, 134, 125,
        191, 113, 30, 65, 67, 223, 240, 36, 1, 163, 217, 203, 66,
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

// Main:9:19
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

// Main:10:11
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(1.0_f64);
        f.call(&l1, "told", &[l2], false)?
    };
    let _ = {
        let l6 = p0.clone();
        let l7 = {
            let l4 = rt::make::text("ink ");
            let l5 = {
                let l3 = p0.clone();
                f.get(&l3, "ink")?
            };
            f.bin(rt::BinaryOp::Add, &l4, &l5)?
        };
        f.put(&l6, "text", l7.clone())?;
        l7
    };
    Ok(rt::Value::Undefined)
}
