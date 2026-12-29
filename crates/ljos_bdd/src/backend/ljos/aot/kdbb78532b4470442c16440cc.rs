use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Longer",
    content: [
        219, 183, 133, 50, 180, 71, 4, 66, 193, 100, 64, 204, 69, 148, 181, 47, 166, 40, 239, 124,
        233, 63, 188, 111, 134, 141, 14, 239, 46, 1, 26, 59,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Longer:5:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "p")?
    });
    Ok(rt::Value::Undefined)
}

// Longer:6:33
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "p")?
    });
    Ok(rt::Value::Undefined)
}
