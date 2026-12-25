use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Title",
    content: [
        84, 220, 191, 112, 44, 61, 233, 11, 221, 192, 207, 246, 179, 65, 251, 231, 223, 221, 188,
        234, 94, 177, 73, 168, 236, 209, 84, 101, 153, 234, 131, 252,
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
