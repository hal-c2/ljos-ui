use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Bound",
    content: [
        128, 190, 43, 27, 23, 41, 169, 112, 179, 178, 176, 225, 64, 46, 12, 118, 126, 234, 140,
        184, 26, 182, 186, 148, 236, 173, 161, 239, 160, 225, 122, 160,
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
        None, // literal: a regular expression
        None, // untyped parameter: name of a function
    ],
    scripts: &[],
};

// Bound:7:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "rows")?
    });
    Ok(rt::Value::Undefined)
}

// Bound:8:30
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l3 = {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "rows")?
                };
                f.get(&l2, "length")?
            };
            let l4 = rt::Value::Real(0.0_f64);
            f.bin(rt::BinaryOp::Gt, &l3, &l4)?
        }) {
            {
                let l5 = p0.clone();
                f.get(&l5, "rows")?
            }
        } else {
            rt::Value::Null
        },
    );
    Ok(rt::Value::Undefined)
}

// Bound:9:31
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "bound")?
    });
    Ok(rt::Value::Undefined)
}
