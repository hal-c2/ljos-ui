use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Given",
    content: [
        132, 199, 104, 182, 168, 194, 2, 18, 211, 239, 39, 139, 135, 153, 24, 35, 97, 104, 227,
        104, 124, 186, 159, 233, 230, 71, 247, 1, 103, 108, 209, 169,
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
