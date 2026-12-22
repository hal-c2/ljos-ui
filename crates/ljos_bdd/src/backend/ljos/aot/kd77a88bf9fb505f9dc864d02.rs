use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        215, 122, 136, 191, 159, 181, 5, 249, 220, 134, 77, 2, 78, 68, 2, 160, 119, 230, 51, 94,
        160, 223, 53, 183, 138, 155, 77, 193, 61, 170, 151, 127,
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
