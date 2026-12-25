use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        93, 170, 107, 132, 135, 58, 245, 231, 242, 91, 136, 165, 187, 89, 141, 73, 70, 64, 201,
        218, 106, 144, 141, 36, 54, 162, 246, 34, 129, 234, 125, 135,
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
