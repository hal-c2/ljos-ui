use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        143, 100, 88, 229, 164, 209, 91, 190, 253, 197, 32, 52, 48, 56, 127, 206, 28, 220, 253,
        234, 164, 248, 237, 211, 107, 82, 53, 81, 217, 227, 58, 120,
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
