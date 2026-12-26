use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        85, 27, 126, 31, 58, 230, 75, 18, 159, 197, 251, 246, 100, 64, 234, 109, 9, 27, 88, 140,
        78, 162, 157, 70, 69, 183, 215, 152, 15, 165, 202, 95,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // element access
        Some(e2),
        None, // member of a type: ListView.Nowhere
    ],
    scripts: &[],
};

// Scenario:9:32
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    return Ok({
        let l2 = p0.clone();
        let l3 = {
            let l1 = p1.clone();
            f.get(&l1, "key")?
        };
        f.index(&l2, &l3)?
    });
    Ok(rt::Value::Undefined)
}

// Scenario:12:30
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    return Ok(rt::Value::Real((4.0_f64 + 1.0_f64)));
}
