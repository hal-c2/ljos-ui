use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        201, 212, 62, 61, 243, 209, 89, 41, 117, 27, 50, 239, 173, 194, 67, 92, 168, 209, 108, 144,
        105, 137, 234, 206, 156, 2, 140, 147, 139, 22, 134, 39,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0)],
    scripts: &[],
};

// Main:6:11
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l1 = p0.clone();
        f.call(&l1, "hold", &[], false)?
    };
    let mut l3 = {
        let l2 = p0.clone();
        f.call(&l2, "lengths", &[], true)?
    };
    let _ = {
        let l4 = p0.clone();
        f.call(&l4, "grow", &[], false)?
    };
    let _ = {
        let l28 = p0.clone();
        let l29 = {
            let l26 = {
                let l22 = {
                    let l20 = {
                        let l16 = {
                            let l14 = {
                                let l10 = {
                                    let l8 = {
                                        let l5 = l3.clone();
                                        let l6 = rt::make::text(", ");
                                        f.bin(rt::BinaryOp::Add, &l5, &l6)?
                                    };
                                    let l9 = {
                                        let l7 = p0.clone();
                                        f.call(&l7, "lengths", &[], true)?
                                    };
                                    f.bin(rt::BinaryOp::Add, &l8, &l9)?
                                };
                                let l11 = rt::make::text(", ");
                                f.bin(rt::BinaryOp::Add, &l10, &l11)?
                            };
                            let l15 = {
                                let l13 = {
                                    let l12 = p0.clone();
                                    f.peek(&l12, "own")?
                                };
                                f.get(&l13, "length")?
                            };
                            f.bin(rt::BinaryOp::Add, &l14, &l15)?
                        };
                        let l17 = rt::make::text(" ");
                        f.bin(rt::BinaryOp::Add, &l16, &l17)?
                    };
                    let l21 = {
                        let l19 = {
                            let l18 = p0.clone();
                            f.peek(&l18, "ownById")?
                        };
                        f.get(&l19, "length")?
                    };
                    f.bin(rt::BinaryOp::Add, &l20, &l21)?
                };
                let l23 = rt::make::text(" ");
                f.bin(rt::BinaryOp::Add, &l22, &l23)?
            };
            let l27 = {
                let l25 = {
                    let l24 = p1.clone();
                    f.peek(&l24, "p")?
                };
                f.get(&l25, "length")?
            };
            f.bin(rt::BinaryOp::Add, &l26, &l27)?
        };
        f.put(&l28, "got", l29.clone())?;
        l29
    };
    Ok(rt::Value::Undefined)
}
