use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Box",
    content: [
        116, 121, 120, 123, 31, 7, 123, 192, 40, 108, 89, 213, 232, 124, 238, 209, 122, 154, 151,
        205, 59, 39, 217, 47, 128, 193, 48, 127, 126, 165, 230, 57,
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
