use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Given",
    content: [
        75, 212, 54, 57, 96, 36, 6, 45, 211, 112, 211, 199, 1, 139, 175, 250, 12, 126, 254, 138,
        88, 120, 7, 200, 125, 30, 72, 10, 111, 230, 164, 18,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Given:6:29
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.call(&l1, "give", &[], true)?
    });
    Ok(rt::Value::Undefined)
}

// Given:7:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l1 = p0.clone();
        f.get(&l1, "rows")?
    });
    Ok(rt::Value::Undefined)
}
