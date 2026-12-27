use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Copies",
    content: [
        238, 164, 78, 249, 141, 117, 66, 152, 188, 165, 143, 189, 123, 116, 67, 117, 16, 254, 94,
        110, 151, 24, 37, 122, 109, 81, 164, 55, 15, 254, 11, 195,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        Some(e1),
        None, // literal: a regular expression
        None, // untyped parameter: name of a function
    ],
    scripts: &[],
};

// Copies:6:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "rows")?
    });
    Ok(rt::Value::Undefined)
}

// Copies:10:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l8 = p0.clone();
        let l9 = {
            let l1 = p0.clone();
            let l7 = {
                let (l2, l4) = {
                    let l3 = p0.clone();
                    f.look(&l3, "rows")?
                };
                let l6 = rt::Value::Real(0.0_f64);
                let l5 = f.index(&l2, &l6)?;
                f.still(l4)?;
                l5
            };
            f.call(&l1, "text", &[l7], true)?
        };
        f.put(&l8, "seen", l9.clone())?;
        l9
    };
    let _ = {
        let l12 = p0.clone();
        let l13 = {
            let l11 = p0.clone();
            f.get(&l11, "rows")?
        };
        f.put(&l12, "assigned", l13.clone())?;
        l13
    };
    Ok(rt::Value::Undefined)
}
