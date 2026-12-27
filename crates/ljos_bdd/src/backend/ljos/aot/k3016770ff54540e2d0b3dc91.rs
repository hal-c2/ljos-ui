use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        48, 22, 119, 15, 245, 69, 64, 226, 208, 179, 220, 145, 71, 255, 23, 137, 158, 120, 74, 203,
        15, 173, 136, 201, 157, 220, 210, 99, 221, 76, 157, 0,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Main:5:32
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "row")?
    });
    Ok(rt::Value::Undefined)
}

// Main:6:36
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l10 = {
            let l7 = {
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
                    f.get(&l4, "on")?
                };
                f.bin(rt::BinaryOp::Add, &l5, &l6)?
            };
            let l8 = rt::make::text(" ");
            f.bin(rt::BinaryOp::Add, &l7, &l8)?
        };
        let l11 = {
            let l9 = p0.clone();
            f.get(&l9, "named")?
        };
        f.bin(rt::BinaryOp::Add, &l10, &l11)?
    });
    Ok(rt::Value::Undefined)
}

// Main:7:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::Value::Real(3.0_f64);
        f.call(&l1, "write", &[l2], false)?
    };
    Ok(rt::Value::Undefined)
}
