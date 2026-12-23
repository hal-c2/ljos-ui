use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Level",
    content: [
        197, 127, 162, 173, 179, 153, 180, 129, 184, 73, 64, 236, 60, 156, 199, 131, 210, 32, 184,
        133, 113, 90, 8, 217, 51, 154, 137, 75, 84, 130, 48, 60,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "depth",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Level:4:19
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::String(if (f.num(o0, p0)? > 0.0_f64) {
        rt::Atom::from("Level.qml")
    } else {
        rt::Atom::from("Combo.qml")
    }));
}

// Level:5:21
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    if rt::make::truthy(&{
        let l2 = {
            let l1 = p0.clone();
            f.get(&l1, "depth")?
        };
        let l3 = rt::Value::Real(0.0_f64);
        f.bin(rt::BinaryOp::Gt, &l2, &l3)?
    }) {
        let _ = {
            let l8 = {
                let l4 = p0.clone();
                f.get(&l4, "item")?
            };
            let l9 = {
                let l6 = {
                    let l5 = p0.clone();
                    f.get(&l5, "depth")?
                };
                let l7 = rt::Value::Real(1.0_f64);
                f.bin(rt::BinaryOp::Sub, &l6, &l7)?
            };
            f.put(&l8, "depth", l9.clone())?;
            l9
        };
    } else {
    }
    Ok(rt::Value::Undefined)
}
