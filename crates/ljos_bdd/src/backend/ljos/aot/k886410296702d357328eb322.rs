use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        136, 100, 16, 41, 103, 2, 211, 87, 50, 142, 179, 34, 191, 117, 151, 95, 230, 159, 119, 138,
        40, 111, 68, 72, 40, 41, 248, 79, 46, 166, 65, 167,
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
