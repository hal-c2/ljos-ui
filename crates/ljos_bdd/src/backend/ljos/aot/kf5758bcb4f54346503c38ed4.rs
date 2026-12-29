use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Box",
    content: [
        245, 117, 139, 203, 79, 84, 52, 101, 3, 195, 142, 212, 213, 237, 112, 112, 198, 250, 157,
        155, 90, 16, 233, 33, 209, 98, 192, 27, 60, 58, 74, 68,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1)],
    scripts: &[],
};

// Box:12:9
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l16 = p0.clone();
        let l17 = {
            let l14 = rt::make::list([
                {
                    let l1 = p0.clone();
                    f.get(&l1, "at")?
                },
                {
                    let l2 = p0.clone();
                    f.get(&l2, "area")?
                },
                {
                    let l3 = p0.clone();
                    f.get(&l3, "r")?
                },
                {
                    let l4 = p0.clone();
                    f.get(&l4, "v")?
                },
                {
                    let l5 = p0.clone();
                    f.get(&l5, "q")?
                },
                {
                    let l6 = p0.clone();
                    f.get(&l6, "c")?
                },
                {
                    let l13 = rt::make::list([
                        {
                            let l8 = {
                                let l7 = p0.clone();
                                f.peek(&l7, "f")?
                            };
                            f.get(&l8, "family")?
                        },
                        {
                            let l10 = {
                                let l9 = p0.clone();
                                f.peek(&l9, "f")?
                            };
                            f.get(&l10, "pixelSize")?
                        },
                        {
                            let l12 = {
                                let l11 = p0.clone();
                                f.peek(&l11, "f")?
                            };
                            f.get(&l12, "weight")?
                        },
                    ]);
                    f.call(&l13, "join", &[], true)?
                },
            ]);
            let l15 = rt::make::text(" ");
            f.call(&l14, "join", &[l15], true)?
        };
        f.put(&l16, "seen", l17.clone())?;
        l17
    };
    Ok(rt::Value::Undefined)
}

// Box:13:9
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l5 = p0.clone();
        let l6 = {
            let l3 = rt::make::list([
                {
                    let l1 = p0.clone();
                    f.get(&l1, "at")?
                },
                {
                    let l2 = p0.clone();
                    f.get(&l2, "area")?
                },
            ]);
            let l4 = rt::make::text(" ");
            f.call(&l3, "join", &[l4], true)?
        };
        f.put(&l5, "seen", l6.clone())?;
        l6
    };
    Ok(rt::Value::Undefined)
}
