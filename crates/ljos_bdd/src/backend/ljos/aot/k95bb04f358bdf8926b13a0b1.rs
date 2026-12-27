use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        149, 187, 4, 243, 88, 189, 248, 146, 107, 19, 160, 177, 163, 5, 107, 175, 142, 21, 86, 213,
        208, 136, 23, 237, 180, 194, 89, 88, 242, 237, 152, 122,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:7:46
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    {
        let mut l1 = rt::Value::Real(0.0_f64);
        'l2: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l5 = l1.clone();
                let l6 = {
                    let l4 = p0.clone();
                    f.get(&l4, "count")?
                };
                f.bin(rt::BinaryOp::Lt, &l5, &l6)?
            }) {
                break 'l2;
            }
            'b3: {
                let mut l9 = {
                    let l7 = p0.clone();
                    let l8 = l1.clone();
                    f.call(&l7, "itemAt", &[l8], true)?
                };
                if rt::make::truthy(&{
                    let l12 = l9.clone();
                    if rt::make::truthy(&l12) {
                        {
                            let l11 = {
                                let l10 = l9.clone();
                                f.get(&l10, "hasIcon")?
                            };
                            if rt::make::nullish(&l11) {
                                rt::Value::Bool(false)
                            } else {
                                l11
                            }
                        }
                    } else {
                        l12
                    }
                }) {
                    return Ok(rt::Value::Bool(true));
                } else {
                }
            }
            let _ = {
                let l13 = f.number(&l1)?;
                let l14 = l13 + 1.0;
                l1 = rt::Value::Real(l14);
                rt::Value::Real(l14)
            };
        }
    }
    return Ok(rt::Value::Bool(false));
    Ok(rt::Value::Undefined)
}
