use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Given",
    content: [
        10, 249, 17, 94, 77, 92, 88, 8, 199, 68, 204, 247, 178, 211, 219, 58, 242, 115, 214, 215,
        131, 34, 133, 65, 207, 215, 90, 137, 231, 94, 109, 95,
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
