use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        206, 247, 254, 202, 150, 71, 56, 203, 81, 99, 231, 49, 93, 238, 124, 224, 242, 219, 5, 91,
        222, 247, 6, 195, 22, 183, 72, 55, 63, 228, 164, 22,
    ],
    context: "",
    texts: &[],
    props: &[
        rt::PropSite {
            name: "ticks",
            kind: rt::Kind::Number,
            write: false,
        },
        rt::PropSite {
            name: "ticks",
            kind: rt::Kind::Number,
            write: true,
        },
    ],
    signals: &[],
    methods: &[],
    exprs: &[Some(e0), Some(e1), Some(e2)],
    scripts: &[],
};

// Main:14:30
fn e0(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let o0 = f.object(0, 0)?;
    let p0 = f.prop(o0, 0)?;
    let p1 = f.prop(o0, 1)?;
    let _ = {
        let l1 = f.num(o0, p0)?;
        let l2 = l1 + 1.0;
        f.set(o0, p1, rt::Value::Real(l2))?;
        l1
    };
    return Ok(rt::Value::Undefined);
}

// Main:16:13
fn e1(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let p1 = f.param(1)?;
    let _ = {
        let l4 = p0.clone();
        let l5 = {
            let l2 = {
                let l1 = p0.clone();
                f.get(&l1, "order")?
            };
            let l3 = rt::make::text("a");
            f.bin(rt::BinaryOp::Add, &l2, &l3)?
        };
        f.put(&l4, "order", l5.clone())?;
        l5
    };
    let _ = {
        let l7 = p1.clone();
        f.call(&l7, "restart", &[], false)?
    };
    let _ = {
        let l11 = p0.clone();
        let l12 = {
            let l9 = {
                let l8 = p0.clone();
                f.get(&l8, "order")?
            };
            let l10 = rt::make::text("b");
            f.bin(rt::BinaryOp::Add, &l9, &l10)?
        };
        f.put(&l11, "order", l12.clone())?;
        l12
    };
    let _ = {
        let l14 = p0.clone();
        let l15 = f.now()?;
        f.put(&l14, "started", l15.clone())?;
        l15
    };
    Ok(rt::Value::Undefined)
}

// Main:22:13
fn e2(f: &rt::Frame<'_>) -> Result<rt::Value, rt::Stop> {
    let p0 = f.param(0)?;
    let _ = {
        let l4 = p0.clone();
        let l5 = {
            let l2 = f.now()?;
            let l3 = {
                let l1 = p0.clone();
                f.get(&l1, "started")?
            };
            f.bin(rt::BinaryOp::Sub, &l2, &l3)?
        };
        f.put(&l4, "took", l5.clone())?;
        l5
    };
    Ok(rt::Value::Undefined)
}
