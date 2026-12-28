use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        55, 100, 120, 70, 241, 191, 139, 18, 42, 175, 3, 24, 3, 141, 93, 152, 253, 217, 42, 169,
        192, 5, 141, 52, 134, 176, 57, 249, 84, 91, 249, 18,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:6:13
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let mut l1 = rt::Value::Real(0.0_f64);
    {
        'l2: loop {
            f.tick()?;
            if !rt::make::truthy(&{
                let l4 = l1.clone();
                let l5 = rt::Value::Real(0.0_f64);
                f.bin(rt::BinaryOp::Ge, &l4, &l5)?
            }) {
                break 'l2;
            }
            'b3: {
                let _ = {
                    let l8 = {
                        let l6 = l1.clone();
                        let l7 = rt::Value::Real(1.0_f64);
                        f.bin(rt::BinaryOp::Add, &l6, &l7)?
                    };
                    l1 = l8.clone();
                    l8
                };
            }
        }
    }
    let _ = {
        let l10 = p0.clone();
        let l11 = l1.clone();
        f.put(&l10, "count", l11.clone())?;
        l11
    };
    Ok(rt::Value::Undefined)
}
