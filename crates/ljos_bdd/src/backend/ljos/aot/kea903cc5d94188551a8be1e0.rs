use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        234, 144, 60, 197, 217, 65, 136, 85, 26, 139, 225, 224, 173, 31, 0, 131, 126, 197, 8, 6,
        102, 105, 196, 20, 115, 187, 190, 122, 36, 167, 31, 193,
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
