use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Box",
    content: [
        182, 139, 100, 2, 75, 81, 249, 221, 213, 25, 34, 114, 146, 233, 28, 46, 134, 15, 5, 0, 136,
        235, 247, 63, 208, 17, 50, 0, 225, 145, 150, 25,
    ],
    context: "",
    texts: &[],
    props: &[rt::PropSite {
        name: "n",
        kind: rt::Kind::Number,
        write: false,
    }],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Box:5:31
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    return Ok(
        if rt::make::truthy(&{
            let l1 = p0.clone();
            f.get(&l1, "extra")?
        }) {
            {
                let (l3, l5) = {
                    let l4 = {
                        let l2 = p0.clone();
                        f.peek(&l2, "extra")?
                    };
                    f.look(&l4, "deep")?
                };
                let l7 = rt::make::text("+");
                let l6 = f.call(&l3, "join", &[l7], true)?;
                f.still(l5)?;
                l6
            }
        } else {
            rt::make::text("")
        },
    );
    Ok(rt::Value::Undefined)
}

// Box:6:21
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    return Ok(rt::Value::String(rt::js::concat(
        &(rt::Atom::from("box")),
        &rt::js::number_text(f.num(o0, p0)?),
    )));
}
