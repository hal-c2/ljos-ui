use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        22, 64, 145, 207, 71, 120, 183, 14, 151, 89, 143, 169, 124, 107, 14, 224, 225, 31, 212, 22,
        217, 226, 13, 159, 161, 165, 249, 46, 157, 55, 210, 221,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        Some(e1),
        Some(e2),
        Some(e3),
        Some(e4),
        Some(e5),
        Some(e6),
    ],
    scripts: &[],
};

// Main:5:30
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l10 = {
            let l7 = {
                let l5 = {
                    let l2 = {
                        let l1 = p0.clone();
                        f.get(&l1, "twice")?
                    };
                    let l3 = rt::make::text(" ");
                    f.bin(rt::BinaryOp::Add, &l2, &l3)?
                };
                let l6 = {
                    let l4 = p0.clone();
                    f.get(&l4, "byId")?
                };
                f.bin(rt::BinaryOp::Add, &l5, &l6)?
            };
            let l8 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l7, &l8)?
        };
        let l11 = {
            let l9 = p0.clone();
            f.get(&l9, "summed")?
        };
        f.bin(rt::BinaryOp::Add, &l10, &l11)?
    });
    Ok(rt::Value::Undefined)
}

// Main:6:34
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l5 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "p")?
            };
            let l3 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        };
        let l6 = {
            let l4 = p0.clone();
            f.get(&l4, "thrice")?
        };
        f.bin(rt::BinaryOp::Add, &l5, &l6)?
    });
    Ok(rt::Value::Undefined)
}

// Main:7:30
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "row")?
    });
    Ok(rt::Value::Undefined)
}

// Main:8:9
fn e3(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(3.0_f64);
        f.call(&l1, "write", &[l2], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:9:9
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "raise", &[], false)?
    };
    Ok(rt::Value::Undefined)
}

// Main:10:9
fn e5(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(7.0_f64);
        f.put(&l1, "asked", l2.clone())?;
        l2
    };
    Ok(rt::Value::Undefined)
}

// Main:11:9
fn e6(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(6.0_f64);
        f.put(&l1, "p", l2.clone())?;
        l2
    };
    Ok(rt::Value::Undefined)
}
