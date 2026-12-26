use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        89, 248, 187, 76, 59, 196, 94, 128, 6, 53, 69, 120, 199, 107, 97, 14, 119, 116, 52, 172,
        136, 132, 5, 89, 46, 162, 121, 198, 48, 5, 132, 93,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // new
        Some(e2),
        Some(e3),
    ],
    scripts: &[],
};

// Main:8:36
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l4 = rt::make::text("is ");
        let l5 = {
            let l1 = p0.clone();
            let l3 = {
                let l2 = p0.clone();
                f.get(&l2, "red")?
            };
            f.call(&l1, "tint", &[l3], true)?
        };
        f.bin(rt::BinaryOp::Add, &l4, &l5)?
    });
    Ok(rt::Value::Undefined)
}

// Main:14:13
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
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
    let _ = {
        let l7 = p0.clone();
        let l5 = f.number(&f.get(&l7, "calls")?)?;
        let l6 = l5 + 1.0;
        f.put(&l7, "calls", rt::Value::Real(l6))?;
        rt::Value::Real(l5)
    };
    return Ok({
        let l8 = p0.clone();
        let l9 = l1.clone();
        f.call(&l8, "tint", &[l9], true)?
    });
    Ok(rt::Value::Undefined)
}

// Main:18:13
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l6 = p0.clone();
        let l7 = {
            let l4 = rt::make::text("is ");
            let l5 = {
                let l1 = p0.clone();
                let l3 = {
                    let l2 = p0.clone();
                    f.get(&l2, "red")?
                };
                f.call(&l1, "counted", &[l3], true)?
            };
            f.bin(rt::BinaryOp::Add, &l4, &l5)?
        };
        f.put(&l6, "said", l7.clone())?;
        l7
    };
    Ok(rt::Value::Undefined)
}
