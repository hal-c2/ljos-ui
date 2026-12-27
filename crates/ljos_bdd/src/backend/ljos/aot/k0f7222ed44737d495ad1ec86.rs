use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        15, 114, 34, 237, 68, 115, 125, 73, 90, 209, 236, 134, 211, 200, 115, 68, 193, 89, 192, 0,
        245, 107, 251, 121, 83, 248, 70, 239, 78, 17, 85, 182,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // method call: .setSource()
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
