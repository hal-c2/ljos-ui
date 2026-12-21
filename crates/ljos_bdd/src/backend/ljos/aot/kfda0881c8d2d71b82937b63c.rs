use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Title",
    content: [
        253, 160, 136, 28, 141, 45, 113, 184, 41, 55, 182, 60, 77, 37, 0, 94, 253, 61, 249, 168,
        144, 128, 120, 102, 16, 225, 13, 153, 216, 36, 168, 176,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Title:6:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "parent")?
        };
        f.get(&l2, "horizontalCenter")?
    });
    Ok(rt::Value::Undefined)
}

// Title:7:12
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "theme")?
        };
        f.get(&l2, "muted")?
    });
    Ok(rt::Value::Undefined)
}
