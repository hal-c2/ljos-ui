use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Title",
    content: [
        40, 242, 99, 184, 84, 160, 234, 214, 52, 239, 48, 156, 164, 127, 87, 36, 15, 110, 237, 81,
        193, 245, 6, 147, 71, 118, 21, 214, 49, 81, 185, 58,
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
