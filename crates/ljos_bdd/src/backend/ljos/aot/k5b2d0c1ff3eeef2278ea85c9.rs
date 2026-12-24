use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Longer",
    content: [
        91, 45, 12, 31, 243, 238, 239, 34, 120, 234, 133, 201, 195, 143, 186, 92, 130, 5, 30, 11,
        8, 211, 16, 145, 101, 39, 26, 211, 160, 228, 122, 213,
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
