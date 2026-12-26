use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Longer",
    content: [
        98, 161, 229, 161, 51, 23, 83, 18, 82, 158, 80, 7, 170, 108, 146, 93, 28, 69, 209, 241, 97,
        99, 80, 136, 160, 32, 23, 109, 37, 25, 52, 119,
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
