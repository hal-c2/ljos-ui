use ljos_engine::aot as rt;

pub static FILE: rt::File = rt::File {
    name: "Scenario",
    content: [
        103, 56, 196, 16, 240, 165, 28, 251, 146, 110, 2, 254, 182, 162, 5, 34, 38, 242, 59, 243,
        171, 193, 128, 177, 197, 195, 205, 42, 174, 8, 56, 4,
    ],
    context: "",
    texts: &[],
    props: &[],
    signals: &[],
    methods: &[],
    exprs: &[
        None, // type: QtObject property first
        None, // object literal
        None, // type: QtObject property shown
    ],
};
