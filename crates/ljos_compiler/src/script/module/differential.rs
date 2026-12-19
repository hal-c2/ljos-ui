//! The shared rule held to oxc on programs made from the pieces that have
//! told the two apart before: a class's heritage, `let`, `of`, `async`,
//! `await` and `yield` as names and as keywords, lines where a statement
//! ends and where it does not, a `/` that divides and one that starts a
//! regular expression, a string's line continuations, templates, arrow
//! functions' bodies, parameters, static blocks and brackets inside
//! brackets. Hand-found cases came one at a time; these come from a fixed
//! seed, so a run is the same run every time and a failure names the
//! programs that fail.
//!
//! One reading is left to oxc alone. In `async (p = await /x/) => p` it
//! reads the `(` again once the `=>` comes, and the `await` then takes the
//! `/` as a regular expression's; read once, front to back, the `/` came
//! before the `=>` and divides. A parameter's `await` is an error in every
//! async arrow function, so no program that runs is read otherwise; other
//! seeds than this one make such programs, rarely.

use super::has_module_syntax;
use super::tests::oxc_reads;

/// SplitMix64: small, and the same everywhere.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).unwrap_or(0)
    }

    /// True `n` times in `of`.
    fn odds(&mut self, n: usize, of: usize) -> bool {
        self.below(of) < n
    }

    fn pick<'s>(&mut self, items: &[&'s str]) -> &'s str {
        items[self.below(items.len())]
    }
}

/// What the function around a piece makes `await` and `yield`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Around {
    Top,
    Plain,
    Async,
    Generator,
    AsyncGenerator,
}

#[derive(Clone, Copy)]
struct Place {
    around: Around,
    /// Brackets deep, so that a program stays small.
    depth: u32,
    in_loop: bool,
}

impl Place {
    fn deeper(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }

    fn inside(self, around: Around) -> Self {
        Self {
            around,
            depth: self.depth + 1,
            in_loop: false,
        }
    }

    fn yields(self) -> bool {
        matches!(self.around, Around::Generator | Around::AsyncGenerator)
    }
}

const MAX_DEPTH: u32 = 3;

/// Names, the contextual words among them, as a script may use them.
const NAMES: &[&str] = &[
    "a", "b", "x", "let", "of", "async", "await", "yield", "static", "get", "set", "as", "from",
    "meta", "using",
];

/// Names a member may have: every word, keywords too.
const KEYS: &[&str] = &[
    "m",
    "await",
    "import",
    "export",
    "static",
    "get",
    "set",
    "async",
    "of",
    "let",
    "yield",
    "meta",
    "class",
    "function",
    "constructor",
];

const STRINGS: &[&str] = &[
    "'s'",
    "\"import.meta\"",
    "'await x'",
    "'export default 1'",
    "\"a\\\nimport.meta\"",
    "'a\\\r\nimport.meta'",
    "\"a\\\r\nawait x\"",
    "'\\''",
    "\"\\\\\"",
    "'/'",
    "'}'",
    "\"`\"",
];

const REGEXES: &[&str] = &[
    "/import.meta/g",
    "/await x/",
    "/[/]import.meta/",
    "/}/",
    "/{/",
    "/\\/import.meta/",
    "/export {}/",
    "/`/",
    "/'/",
    "/[\\]/]await x/",
];

const NUMBERS: &[&str] = &["1", ".5", "1e-7", "0x1f", "2n", "1_000"];

const SEPARATORS: &[&str] = &[
    "\n",
    ";\n",
    "; ",
    "\r\n",
    "\u{2028}",
    " /* c */\n",
    "\n// c\n",
    "\n\n",
    ";",
];

struct Maker {
    rng: Rng,
    out: String,
}

impl Maker {
    fn put(&mut self, text: &str) {
        self.out.push_str(text);
    }

    /// A space, now and then a line instead, where a line does not end a
    /// statement.
    fn gap(&mut self) {
        let gap = self.rng.pick(&[" ", " ", " ", "\n", " /* \n */ "]);
        self.put(gap);
    }

    fn name(&mut self) {
        let name = self.rng.pick(NAMES);
        self.put(name);
    }

    fn statements(&mut self, place: Place, most: usize) {
        let count = 1 + self.rng.below(most);
        for n in 0..count {
            if n > 0 {
                let separator = self.rng.pick(SEPARATORS);
                self.put(separator);
            }
            self.statement(place);
        }
    }

    fn body(&mut self, place: Place) {
        self.put("{ ");
        if self.rng.odds(4, 5) {
            self.statements(place, 3);
        }
        self.put(" }");
    }

    #[expect(clippy::too_many_lines, reason = "one arm per kind of statement")]
    fn statement(&mut self, place: Place) {
        let deep = place.depth >= MAX_DEPTH;
        match self.rng.below(if deep { 8 } else { 26 }) {
            0 | 1 => {
                let keyword = self.rng.pick(&["var", "let", "const"]);
                self.put(keyword);
                self.put(" ");
                self.name();
                if keyword == "const" || self.rng.odds(2, 3) {
                    self.put(" = ");
                    self.expression(place);
                }
                if self.rng.odds(1, 3) {
                    self.put(", ");
                    self.name();
                }
            }
            2 | 3 => self.expression(place),
            4 => {
                let regex = self.rng.pick(REGEXES);
                self.put(regex);
                self.put(".test(s)");
            }
            5 => {
                let statement = self.rng.pick(&[
                    "await work()",
                    "await x",
                    "await 1",
                    "await\nx",
                    "await (x)",
                    "await /x/g",
                    "await / x",
                    "x = import.meta.url",
                    "import('./m.js')",
                ]);
                self.put(statement);
            }
            6 if place.around == Around::Top => {
                let statement = self.rng.pick(&[
                    "export const e = 1",
                    "import d from './m.js'",
                    "export { a }",
                    "export default function () {}",
                ]);
                self.put(statement);
            }
            6 | 7 => match place.around {
                Around::Top => self.expression(place),
                _ => {
                    self.put("return");
                    match self.rng.below(3) {
                        0 => {}
                        1 => {
                            self.put(" ");
                            self.expression(place);
                        }
                        _ => {
                            let line = self.rng.pick(&["\n", "\r\n", "\u{2028}"]);
                            self.put(line);
                            self.statement(place);
                        }
                    }
                }
            },
            8 => {
                self.put("if (");
                self.expression(place.deeper());
                self.put(") ");
                self.statement(place.deeper());
                if self.rng.odds(1, 3) {
                    self.put("\nelse ");
                    self.statement(place.deeper());
                }
            }
            9 => self.body(place.deeper()),
            10 | 11 => self.function(place, true),
            12 | 13 => self.class(place, true),
            14 => {
                let head = self.rng.pick(&[
                    "for (const x of ",
                    "for (let of of ",
                    "for (x in ",
                    "for await (const x of ",
                    "while (",
                    "for (var of\nof ",
                ]);
                self.put(head);
                self.expression(place.deeper());
                self.put(") ");
                let inner = Place {
                    in_loop: true,
                    ..place.deeper()
                };
                self.statement(inner);
            }
            15 => {
                self.put("do ");
                let inner = Place {
                    in_loop: true,
                    ..place.deeper()
                };
                self.body(inner);
                self.put(" while (");
                self.expression(place.deeper());
                self.put(")");
            }
            16 if place.in_loop => {
                let keyword = self.rng.pick(&["break", "continue"]);
                self.put(keyword);
                let line = self.rng.pick(&["\n", " ", ";\n"]);
                self.put(line);
                let regex = self.rng.pick(REGEXES);
                self.put(regex);
                self.put(".test(s)");
            }
            16 => {
                self.put("l: for (;;) { break l");
                let line = self.rng.pick(&["\n", "\r\n", "; "]);
                self.put(line);
                let regex = self.rng.pick(REGEXES);
                self.put(regex);
                self.put(".test(s) }");
            }
            17 => {
                self.put("try ");
                self.body(place.deeper());
                self.put(" catch (e) ");
                self.body(place.deeper());
            }
            18 => {
                self.put("switch (");
                self.expression(place.deeper());
                self.put(") { case ");
                self.expression(place.deeper());
                self.put(": ");
                self.statement(place.deeper());
                self.put(" }");
            }
            19 if place.yields() => {
                self.put("yield");
                let line = self.rng.pick(&[" ", "\n", " /* c */ "]);
                self.put(line);
                self.expression(place);
            }
            19 => {
                // A declaration whose name no initializer follows, then a
                // statement on the next line.
                let keyword = self.rng.pick(&["var", "let"]);
                self.put(keyword);
                self.put(" ");
                self.name();
                let line = self.rng.pick(&["\n", "\r\n", "\u{2029}"]);
                self.put(line);
                self.statement(place);
            }
            20 => {
                self.name();
                self.put(": ");
                self.statement(place.deeper());
            }
            21 => {
                let word = self.rng.pick(&["++", "--"]);
                self.put(word);
                self.name();
            }
            _ => self.expression(place),
        }
    }

    fn parameters(&mut self, place: Place) {
        self.put("(");
        let count = self.rng.below(3);
        for n in 0..count {
            if n > 0 {
                self.put(", ");
            }
            match self.rng.below(6) {
                0 | 1 => self.name(),
                2 => {
                    self.put("p = ");
                    self.expression(place.deeper());
                }
                3 => {
                    self.put("{ p = ");
                    self.expression(place.deeper());
                    self.put(" }");
                }
                4 => {
                    self.put("{ [");
                    self.expression(place.deeper());
                    self.put("]: p }");
                }
                _ => {
                    self.put("...[p = ");
                    self.expression(place.deeper());
                    self.put("]");
                }
            }
        }
        self.put(")");
    }

    fn function(&mut self, place: Place, declaration: bool) {
        let around = match self.rng.below(4) {
            0 => Around::Plain,
            1 => Around::Async,
            2 => Around::Generator,
            _ => Around::AsyncGenerator,
        };
        if matches!(around, Around::Async | Around::AsyncGenerator) {
            self.put("async ");
        }
        self.put("function");
        if matches!(around, Around::Generator | Around::AsyncGenerator) {
            self.put("*");
        }
        if declaration || self.rng.odds(1, 2) {
            self.put(" f");
        }
        // A function's parameters are read where `await` and `yield` are
        // its own.
        self.parameters(place.inside(around));
        self.put(" ");
        self.body(place.inside(around));
    }

    fn class(&mut self, place: Place, declaration: bool) {
        self.put("class");
        if declaration || self.rng.odds(1, 2) {
            self.put(" C");
        }
        if self.rng.odds(2, 3) {
            self.put(" extends ");
            match self.rng.below(8) {
                0 => self.put("D"),
                1 => self.put("(class {})"),
                2 => self.put("class {}"),
                3 => self.put("function () {}"),
                4 => self.put("async function () {}"),
                5 if place.depth < MAX_DEPTH => self.class(place.deeper(), false),
                6 if place.depth < MAX_DEPTH => {
                    self.put("(");
                    self.expression(place.deeper());
                    self.put(")");
                }
                _ => {
                    self.put("f(");
                    self.expression(place.deeper());
                    self.put(")");
                }
            }
        }
        self.put(" {");
        let count = self.rng.below(3);
        for _ in 0..count {
            let separator = self.rng.pick(&[" ", "\n", "; ", "\r\n"]);
            self.put(separator);
            self.member(place, true);
        }
        self.put(" }");
    }

    fn member(&mut self, place: Place, class: bool) {
        let deeper = place.deeper();
        let key = self.rng.pick(KEYS);
        match self.rng.below(if class { 11 } else { 7 }) {
            0 => {
                self.put(key);
                self.parameters(place.inside(Around::Plain));
                self.put(" ");
                self.body(place.inside(Around::Plain));
            }
            1 => {
                self.put("async ");
                self.put(key);
                self.parameters(place.inside(Around::Async));
                self.put(" ");
                self.body(place.inside(Around::Async));
            }
            2 => {
                let star = self.rng.pick(&["*", "async *"]);
                self.put(star);
                self.put(key);
                let around = if star == "*" {
                    Around::Generator
                } else {
                    Around::AsyncGenerator
                };
                self.put("() ");
                self.body(place.inside(around));
            }
            3 => {
                self.put("[");
                self.expression(deeper);
                self.put("]() ");
                self.body(place.inside(Around::Plain));
            }
            4 => {
                let accessor = self.rng.pick(&["get ", "set "]);
                self.put(accessor);
                self.put(key);
                self.put(if accessor == "get " { "() " } else { "(v) " });
                self.body(place.inside(Around::Plain));
            }
            5 | 6 if !class => {
                self.put(key);
                self.put(": ");
                self.expression(deeper);
            }
            5 => {
                self.put("static ");
                self.body(Place {
                    around: Around::Plain,
                    ..place.inside(Around::Plain)
                });
            }
            6 => {
                self.put(key);
                self.put(" = ");
                self.expression(place.inside(Around::Plain));
            }
            7 => {
                self.put("static async ");
                self.put(key);
                self.put("() ");
                self.body(place.inside(Around::Async));
            }
            8 => {
                self.put("async\n ");
                self.put(key);
                self.put("() ");
                self.body(place.inside(Around::Plain));
            }
            9 => {
                self.put("#p = ");
                self.expression(place.inside(Around::Plain));
            }
            _ => {
                self.put("[");
                self.expression(deeper);
                self.put("] = ");
                self.expression(place.inside(Around::Plain));
            }
        }
    }

    fn arrow(&mut self, place: Place) {
        let around = if self.rng.odds(1, 2) {
            self.put("async ");
            Around::Async
        } else {
            Around::Plain
        };
        if self.rng.odds(1, 3) {
            self.name();
        } else {
            self.parameters(place.inside(around));
        }
        self.put(" => ");
        if self.rng.odds(1, 2) {
            self.body(place.inside(around));
        } else {
            self.expression(place.inside(around));
        }
    }

    fn atom(&mut self, place: Place) {
        match self.rng.below(12) {
            0..=2 => self.name(),
            3 => {
                let number = self.rng.pick(NUMBERS);
                self.put(number);
            }
            4 => {
                let string = self.rng.pick(STRINGS);
                self.put(string);
            }
            5 => {
                let regex = self.rng.pick(REGEXES);
                self.put(regex);
            }
            6 => self.put("import.meta.url"),
            7 => {
                let word = self.rng.pick(&["this", "true", "null", "import('./m.js')"]);
                self.put(word);
            }
            8 if place.depth < MAX_DEPTH => {
                self.put("`a");
                if self.rng.odds(1, 2) {
                    self.put("\\${import.meta}");
                }
                self.put("${");
                self.expression(place.deeper());
                self.put("}b`");
            }
            _ => self.name(),
        }
    }

    #[expect(clippy::too_many_lines, reason = "one arm per kind of expression")]
    fn expression(&mut self, place: Place) {
        if place.depth >= MAX_DEPTH {
            self.atom(place);
            return;
        }
        let deeper = place.deeper();
        match self.rng.below(22) {
            0..=3 => self.atom(place),
            4 => {
                self.put("await ");
                self.expression(deeper);
            }
            5 if place.yields() => {
                self.put("yield ");
                self.expression(deeper);
            }
            5 | 6 => {
                self.expression(deeper);
                let operator =
                    self.rng
                        .pick(&[" / ", " + ", " - ", " in ", " instanceof ", " ?? ", " < "]);
                self.put(operator);
                self.gap();
                self.expression(deeper);
            }
            7 => {
                self.name();
                self.gap();
                self.put("/ ");
                self.expression(deeper);
            }
            8 => {
                self.expression(deeper);
                self.put(" ? ");
                self.expression(deeper);
                self.put(" : ");
                self.expression(deeper);
            }
            9 => {
                self.put("(");
                self.expression(deeper);
                self.put(")");
            }
            10 => {
                self.put("[");
                self.expression(deeper);
                self.put(", ");
                self.expression(deeper);
                self.put("]");
            }
            11 => {
                self.put("{ ");
                let count = self.rng.below(3);
                for n in 0..count {
                    if n > 0 {
                        self.put(", ");
                    }
                    self.member(place, false);
                }
                self.put(" }");
            }
            12 => {
                self.name();
                self.put("(");
                self.expression(deeper);
                self.put(")");
            }
            13 => {
                self.expression(deeper);
                self.put(".");
                let key = self.rng.pick(KEYS);
                self.put(key);
            }
            14 => {
                let word = self.rng.pick(&["typeof ", "void ", "new ", "!", "-"]);
                self.put(word);
                self.expression(deeper);
            }
            15 => {
                self.name();
                self.put("++ / 2");
            }
            16 | 17 => self.arrow(place),
            18 => self.function(place, false),
            19 => self.class(place, false),
            20 => {
                self.name();
                self.gap();
                self.put("(");
                self.expression(deeper);
                self.put(")");
            }
            _ => {
                self.put("async");
                let after = self.rng.pick(&["(", "\n(", " ("]);
                self.put(after);
                self.expression(deeper);
                self.put(")");
                if self.rng.odds(1, 2) {
                    self.put(" => ");
                    self.expression(place.inside(Around::Async));
                }
            }
        }
    }
}

/// Programs made, and the most that may disagree in the report.
const PROGRAMS: usize = 40_000;
const SEED: u64 = 0x1497_0c0d_e5ca_9e11;

#[test]
fn the_shared_rule_reads_made_programs_as_oxc_does() {
    let mut maker = Maker {
        rng: Rng(SEED),
        out: String::new(),
    };
    let top = Place {
        around: Around::Top,
        depth: 0,
        in_loop: false,
    };
    let mut compared = 0;
    let mut modules = 0;
    let mut differ = Vec::new();
    for n in 0..PROGRAMS {
        maker.out.clear();
        maker.statements(top, 4);
        let program = maker.out.as_str();
        let Some(by_oxc) = oxc_reads(program) else {
            continue;
        };
        compared += 1;
        modules += usize::from(by_oxc);
        let reads = has_module_syntax(program);
        if reads != by_oxc {
            differ.push(format!(
                "#{n}: {program:?}: read as a module: {reads}, by oxc: {by_oxc}"
            ));
        }
    }
    // The pieces are held to oxc only if enough of them parse, and as both.
    assert!(
        compared > PROGRAMS / 5 && modules > compared / 10 && modules < compared * 9 / 10,
        "compared {compared} of {PROGRAMS}, {modules} of them modules"
    );
    let shown: Vec<_> = differ.iter().take(40).collect();
    assert!(
        differ.is_empty(),
        "{} of {compared} programs read otherwise than oxc reads them:\n{shown:#?}",
        differ.len()
    );
}
