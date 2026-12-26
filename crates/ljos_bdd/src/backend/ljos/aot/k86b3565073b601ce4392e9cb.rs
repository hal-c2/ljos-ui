use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Lists",
    content: [
        134, 179, 86, 80, 115, 182, 1, 206, 67, 146, 233, 203, 40, 243, 217, 56, 197, 255, 181, 10,
        130, 209, 250, 153, 141, 244, 190, 187, 158, 211, 131, 107,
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
        None, // method call: .push()
        Some(e4),
    ],
    scripts: &[],
};

// Lists:5:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "p")?
    });
    Ok(rt::Value::Undefined)
}

// Lists:6:30
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "p")?
    });
    Ok(rt::Value::Undefined)
}

// Lists:9:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l2 = p0.clone();
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "p")?
        };
        f.put(&l2, "kept", l3.clone())?;
        l3
    };
    let _ = {
        let l6 = p0.clone();
        let l7 = rt::make::record([("of", {
            let l5 = p1.clone();
            f.get(&l5, "p")?
        })]);
        f.put(&l6, "inside", l7.clone())?;
        l7
    };
    Ok(rt::Value::Undefined)
}

// Lists:11:11
fn e4(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l12 = rt::make::list([
            {
                let l2 = {
                    let l1 = p0.clone();
                    f.peek(&l1, "p")?
                };
                f.get(&l2, "length")?
            },
            {
                let l4 = {
                    let l3 = p0.clone();
                    f.peek(&l3, "bound")?
                };
                f.get(&l4, "length")?
            },
            {
                let l6 = {
                    let l5 = p0.clone();
                    f.peek(&l5, "byId")?
                };
                f.get(&l6, "length")?
            },
            {
                let l8 = {
                    let l7 = p0.clone();
                    f.peek(&l7, "kept")?
                };
                f.get(&l8, "length")?
            },
            {
                let l11 = {
                    let l10 = {
                        let l9 = p0.clone();
                        f.peek(&l9, "inside")?
                    };
                    f.peek(&l10, "of")?
                };
                f.get(&l11, "length")?
            },
        ]);
        let l13 = rt::make::text(" ");
        f.call(&l12, "join", &[l13], true)?
    });
    Ok(rt::Value::Undefined)
}
