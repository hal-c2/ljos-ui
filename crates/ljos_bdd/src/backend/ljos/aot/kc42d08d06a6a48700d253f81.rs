use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        196, 45, 8, 208, 106, 106, 72, 112, 13, 37, 63, 129, 44, 187, 213, 235, 194, 137, 127, 3,
        108, 34, 120, 171, 236, 25, 194, 67, 151, 196, 178, 166,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "heard",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "heard",
            kind: rt::Kind::Number,
            write: true,
        },
    ],
    signals: &[],
    methods: &[],
    exprs: &[
        Some(e0),
        None, // literal: a regular expression
        Some(e2),
    ],
    scripts: &[],
};

// Main:8:19
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let _ = {
        let l1 = (f.num(o0, p0)? + 1.0_f64);
        f.set(o0, p1, rt::Value::Real(l1))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// Main:13:42
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok({
        let l3 = rt::make::text("said ");
        let l4 = {
            let l2 = rt::make::list([{
                let l1 = p0.clone();
                f.call(&l1, "tell", &[], true)?
            }]);
            f.builtin(rt::Builtin::String, &[l2])?
        };
        f.bin(rt::BinaryOp::Add, &l3, &l4)?
    });
    Ok(rt::Value::Undefined)
}
