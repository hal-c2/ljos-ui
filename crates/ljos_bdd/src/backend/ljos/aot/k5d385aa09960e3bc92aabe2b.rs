use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Longer",
    content: [
        93, 56, 90, 160, 153, 96, 227, 188, 146, 170, 190, 43, 128, 57, 94, 197, 157, 87, 214, 3,
        157, 239, 14, 216, 69, 107, 9, 159, 35, 95, 128, 255,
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
