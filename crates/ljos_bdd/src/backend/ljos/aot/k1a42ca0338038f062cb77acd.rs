use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        26, 66, 202, 3, 56, 3, 143, 6, 44, 183, 122, 205, 195, 53, 104, 105, 192, 21, 246, 6, 17,
        203, 221, 230, 108, 252, 222, 238, 9, 111, 57, 150,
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
