use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        112, 6, 169, 136, 242, 135, 161, 44, 71, 6, 67, 150, 73, 109, 172, 212, 40, 99, 130, 186,
        230, 75, 56, 59, 222, 56, 7, 81, 26, 39, 140, 189,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // untyped parameter: later of a function
        Some(e2),
    ],
    scripts: &[],
};

// Scenario:5:34
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "first")?
    });
    Ok(rt::Value::Undefined)
}

// Scenario:15:9
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l2 = p0.clone();
        let l3 = {
            let l1 = p0.clone();
            f.get(&l1, "second")?
        };
        f.put(&l2, "shown", l3.clone())?;
        l3
    };
    Ok(rt::Value::Undefined)
}
