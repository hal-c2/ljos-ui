use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Main",
    content: [
        252, 250, 82, 107, 45, 160, 34, 138, 75, 89, 146, 186, 144, 207, 208, 124, 241, 148, 175,
        26, 161, 196, 61, 58, 72, 57, 207, 104, 244, 91, 237, 125,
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
