use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        76, 184, 140, 174, 40, 162, 202, 128, 164, 222, 233, 246, 36, 250, 29, 164, 109, 176, 234,
        184, 11, 121, 44, 16, 53, 36, 249, 116, 225, 210, 109, 48,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2), Some(e3)],
    scripts: &[],
};

// Main:5:34
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "shown")?
    });
    Ok(rt::Value::Undefined)
}

// Main:6:33
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l5 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "said")?
            };
            let l3 = rt::make::text(", ");
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        };
        let l6 = {
            let l4 = p0.clone();
            f.get(&l4, "calls")?
        };
        f.bin(rt::BinaryOp::Add, &l5, &l6)?
    });
    Ok(rt::Value::Undefined)
}

// Main:7:34
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "p")?
    });
    Ok(rt::Value::Undefined)
}

// Main:8:11
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "say", &[], false)?
    };
    Ok(rt::Value::Undefined)
}
