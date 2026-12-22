use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        240, 44, 15, 97, 132, 65, 25, 177, 76, 91, 247, 23, 157, 135, 42, 153, 18, 0, 187, 144,
        207, 143, 57, 211, 137, 142, 191, 188, 140, 40, 68, 166,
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
