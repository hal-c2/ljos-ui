use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        237, 111, 227, 219, 20, 53, 84, 81, 54, 141, 108, 118, 172, 199, 112, 82, 144, 238, 170,
        71, 143, 213, 151, 18, 58, 137, 156, 215, 161, 60, 134, 0,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "size",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Scenario:6:30
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l2 = {
            let l1 = p0.clone();
            f.peek(&l1, "items")?
        };
        f.get(&l2, "length")?
    });
    Ok(rt::Value::Undefined)
}

// Scenario:7:31
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::Real((f.num(o0, p0)? * 2.0_f64)));
}

// Scenario:8:11
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l1 = p0.clone();
        let l2 = rt::make::list([
            rt::Value::Real(1.0_f64),
            rt::Value::Real(2.0_f64),
            rt::Value::Real(3.0_f64),
            rt::Value::Real(4.0_f64),
        ]);
        f.put(&l1, "items", l2.clone())?;
        l2
    };
    Ok(rt::Value::Undefined)
}
