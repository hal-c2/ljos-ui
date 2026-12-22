use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        5, 71, 145, 208, 33, 49, 45, 249, 223, 6, 47, 201, 147, 108, 36, 17, 57, 176, 119, 164,
        134, 49, 202, 1, 30, 95, 97, 120, 79, 244, 225, 96,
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
