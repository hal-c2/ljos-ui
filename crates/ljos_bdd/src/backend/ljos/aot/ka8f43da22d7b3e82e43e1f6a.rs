use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Longer",
    content: [
        168, 244, 61, 162, 45, 123, 62, 130, 228, 62, 31, 106, 193, 148, 192, 48, 163, 140, 166,
        235, 93, 219, 209, 106, 67, 64, 139, 83, 232, 29, 141, 10,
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
