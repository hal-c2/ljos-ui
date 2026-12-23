/**
 * Tree-sitter grammar for Ljós's own dialect (`.ljos`): QML's structure with
 * typed TypeScript expressions, plus the syntax docs/DIALECT.md adds to
 * TypeScript: the pipe `|>` with the topic `%` (§4.17.1), `match`/`when`/
 * `is` (§4.18) and `using` (§4.22). Written from that document and the
 * repository's own .qml samples; no other grammar was read or copied.
 *
 * The grammar is for highlighting and structure in editors, so it accepts
 * a little more than the checker does (a pipe body that never reads `%`
 * parses; `ljos check` is what rejects it).
 */

// §4.17.1 gives the pipe assignment's precedence: `r = n |> f(%)` assigns
// the pipe, as assignment is right-associative and the pipe left.
const PREC = {
  assign: 2,
  pipe: 2,
  arrow: 2,
  ternary: 3,
  nullish: 4,
  or: 5,
  and: 6,
  bit_or: 7,
  bit_xor: 8,
  bit_and: 9,
  equal: 10,
  rel: 11,
  shift: 12,
  add: 13,
  mul: 14,
  exp: 15,
  unary: 16,
  postfix: 17,
  call: 18,
  member: 19,
  new: 20,
};

const sep1 = (rule, sep) => seq(rule, repeat(seq(sep, rule)));
const commaSep = (rule) => optional(commaSep1(rule));
const commaSep1 = (rule) => seq(sep1(rule, ','), optional(','));

module.exports = grammar({
  name: 'ljos',

  extras: ($) => [/\s/, $.comment],

  word: ($) => $.identifier,

  conflicts: ($) => [
    // `Type {` against an expression that starts the same way.
    // `{` after `:` or `=>` is a block or an object literal.
    [$.block, $.object],
    // `(a)` is a parenthesised expression or the parameters of an arrow.
    [$._expression, $.parameter],
    [$.type_identifier, $._expression],
    // `a < b` against `new A<T>(x)`.
    [$.type_name, $._expression],
    [$.return_statement],
    [$._name, $._expression],
    [$._name, $.property_declaration],
    [$.import_statement],
    [$.object_pattern_binding, $.type_name, $._expression],
    [$.object_type_member, $._expression],
    [$.object_type, $.block, $.object],
    [$.object_pattern_binding, $.object_type, $.object],
    [$.tuple_type, $.array],
    [$.parameter, $.type_name, $._expression],
    [$.object_type, $.object],
    [$.object_pattern_binding, $.type_name],
    [$.literal_type, $._expression],
    [$.function_declaration, $.function_expression],
    [$.array, $.computed_key],
    [$.union_type],
    [$.pattern_name],
    [$.type_name],
    [$.array_pattern_binding],
    [$.object_pattern_binding, $.shorthand_property],
    [$.object_pattern_binding, $.object],
    [$.object_pattern_binding, $.object_type],
    [$._expression, $.object],
    [$._expression, $.method_definition],
    [$._expression, $.shorthand_property],
    [$.parameter, $.type_name],
    [$.type_name, $.array_pattern_binding],
    [$.tuple_type, $.array_pattern_binding],
    [$.array_pattern_binding, $.array],
    [$.type_name, $.array_pattern_binding, $._expression],
    [$.tuple_type, $.array_pattern_binding, $.array],
  ],

  rules: {
    source_file: ($) => repeat($._top_level),

    _top_level: ($) =>
      choice(
        $.pragma_statement,
        $.import_statement,
        $.object_declaration,
        $.component_declaration,
        $.enum_declaration,
        $.function_declaration,
        ';',
      ),

    comment: (_) =>
      token(
        choice(seq('//', /[^\r\n]*/), seq('/*', /[^*]*\*+([^/*][^*]*\*+)*/, '/')),
      ),

    // ── QML structure ────────────────────────────────────────────────

    pragma_statement: ($) =>
      seq(
        'pragma',
        field('name', $.identifier),
        optional(seq(':', $._pragma_value, repeat(seq(',', $._pragma_value)))),
      ),
    _pragma_value: ($) => choice($.identifier, $.string, $.number, $.true, $.false),

    import_statement: ($) =>
      seq(
        'import',
        field('source', choice($.string, $.qualified_identifier)),
        optional(field('version', $.number)),
        optional(seq('as', field('alias', $.identifier))),
        
      ),

    // Words the dialect reads only in one place stay usable as names
    // elsewhere: `property: "x"`, `property bool on: true`.
    _name: ($) =>
      choice(
        $.identifier,
        alias(
          choice('property', 'on', 'signal', 'component', 'enum', 'readonly', 'required', 'as', 'of'),
          $.identifier,
        ),
      ),

    qualified_identifier: ($) => sep1($._name, '.'),

    object_declaration: ($) =>
      seq(
        field('type', $.qualified_identifier),
        optional(seq('on', field('target', $.qualified_identifier))),
        field('body', $.object_body),
      ),

    object_body: ($) => seq('{', repeat($._member), '}'),

    _member: ($) =>
      choice(
        $.property_declaration,
        $.signal_declaration,
        $.function_declaration,
        $.component_declaration,
        $.enum_declaration,
        $.property_binding,
        $.object_declaration,
        ';',
      ),

    property_declaration: ($) =>
      seq(
        repeat(choice('default', 'readonly', 'required')),
        'property',
        field('type', $._type),
        field('name', $._name),
        optional(seq(':', field('value', $._binding_value))),
        
      ),

    property_binding: ($) =>
      seq(
        field('name', $.qualified_identifier),
        ':',
        field('value', $._binding_value),
        
      ),

    _binding_value: ($) => choice($.object_declaration, $.block, $._expression),

    signal_declaration: ($) =>
      seq(
        'signal',
        field('name', $.identifier),
        optional(field('parameters', $.formal_parameters)),
        
      ),

    component_declaration: ($) =>
      seq(
        'component',
        field('name', $.identifier),
        ':',
        field('value', $.object_declaration),
      ),

    enum_declaration: ($) =>
      seq(
        'enum',
        field('name', $.identifier),
        '{',
        commaSep(seq($.identifier, optional(seq('=', $._expression)))),
        '}',
      ),

    function_declaration: ($) =>
      seq(
        optional('async'),
        'function',
        optional('*'),
        field('name', $.identifier),
        field('parameters', $.formal_parameters),
        optional(field('return_type', $.type_annotation)),
        field('body', $.block),
      ),

    formal_parameters: ($) => seq('(', commaSep($.parameter), ')'),

    parameter: ($) =>
      choice(
        seq(
          optional('...'),
          field('name', $.identifier),
          optional('?'),
          optional($.type_annotation),
          optional(seq('=', field('default', $._expression))),
        ),
        // `function first([a]: number[])`, `({ x }: Point)`.
        seq(
          field('name', choice($.object_pattern_binding, $.array_pattern_binding)),
          optional($.type_annotation),
          optional(seq('=', field('default', $._expression))),
        ),
        // QML's own form, `signal picked(string node)`.
        seq(field('type', $._type), field('name', $.identifier)),
      ),

    object_pattern_binding: ($) =>
      seq('{', commaSep(seq($.identifier, optional(seq(':', $.identifier)))), '}'),

    type_annotation: ($) => seq(':', choice($._type, $.type_predicate)),
    // `v is number[]` and `asserts v is T`, typed as TypeScript does.
    type_predicate: ($) => seq(optional('asserts'), $.identifier, 'is', $._type),

    // ── Types (the TypeScript subset scripts use) ────────────────────

    _type: ($) =>
      choice(
        $.type_name,
        $.generic_type,
        $.literal_type,
        $.array_type,
        $.tuple_type,
        $.object_type,
        $.function_type,
        $.union_type,
        $.intersection_type,
        $.typeof_type,
        $.keyof_type,
        $.parenthesized_type,
        $.readonly_type,
      ),

    type_identifier: ($) => $.identifier,
    type_name: ($) => sep1($.identifier, '.'),
    generic_type: ($) => prec(1, seq($.type_name, $.type_arguments)),
    type_arguments: ($) => seq('<', commaSep1($._type), '>'),
    literal_type: ($) =>
      choice($.string, $.number, $.true, $.false, $.null, $.undefined),
    array_type: ($) => prec(PREC.postfix, seq($._type, '[', ']')),
    tuple_type: ($) => seq('[', commaSep($._type), ']'),
    object_type: ($) =>
      seq('{', repeat(seq($.object_type_member, optional(choice(';', ',')))), '}'),
    object_type_member: ($) =>
      seq(
        optional('readonly'),
        field('name', choice($.identifier, $.string)),
        optional('?'),
        ':',
        $._type,
      ),
    function_type: ($) =>
      prec.right(seq($.formal_parameters, '=>', field('return_type', $._type))),
    union_type: ($) => prec.left(1, seq(optional('|'), $._type, '|', $._type)),
    intersection_type: ($) => prec.left(2, seq($._type, '&', $._type)),
    typeof_type: ($) => seq('typeof', $.type_name),
    keyof_type: ($) => prec(PREC.unary, seq('keyof', $._type)),
    parenthesized_type: ($) => seq('(', $._type, ')'),
    // `readonly number[]`, `readonly [string, number]`.
    readonly_type: ($) => prec(PREC.unary, seq('readonly', $._type)),

    // ── Statements ───────────────────────────────────────────────────

    block: ($) => seq('{', repeat($._statement), '}'),

    _statement: ($) =>
      choice(
        $.block,
        $.lexical_declaration,
        $.function_declaration,
        $.if_statement,
        $.for_statement,
        $.for_of_statement,
        $.while_statement,
        $.return_statement,
        $.throw_statement,
        $.try_statement,
        $.switch_statement,
        $.break_statement,
        $.continue_statement,
        $.expression_statement,
        ';',
      ),

    lexical_declaration: ($) =>
      seq(
        choice('const', 'let', 'var', 'using', seq('await', 'using')),
        sep1($.variable_declarator, ','),
        
      ),
    variable_declarator: ($) =>
      seq(
        field('name', choice($.identifier, $.object_pattern_binding, $.array_pattern_binding)),
        optional($.type_annotation),
        optional(seq('=', field('value', $._expression))),
      ),
    array_pattern_binding: ($) => seq('[', commaSep(optional($.identifier)), ']'),

    expression_statement: ($) => $._expressions,
    _expressions: ($) => choice($._expression, $.sequence_expression),
    sequence_expression: ($) =>
      prec.right(seq($._expression, ',', choice($.sequence_expression, $._expression))),

    if_statement: ($) =>
      prec.right(
        seq(
          'if',
          field('condition', $.parenthesized_expression),
          field('consequence', $._statement),
          optional(seq('else', field('alternative', $._statement))),
        ),
      ),
    for_statement: ($) =>
      seq(
        'for',
        '(',
        optional(choice($.lexical_declaration, $._expressions)),
        ';',
        optional($._expressions),
        ';',
        optional($._expressions),
        ')',
        $._statement,
      ),
    for_of_statement: ($) =>
      seq(
        'for',
        optional('await'),
        '(',
        // §4.22: `for (using file of files)`.
        choice('const', 'let', 'var', 'using', seq('await', 'using')),
        field('left', choice($.identifier, $.object_pattern_binding, $.array_pattern_binding)),
        choice('of', 'in'),
        field('right', $._expression),
        ')',
        $._statement,
      ),
    while_statement: ($) =>
      seq('while', field('condition', $.parenthesized_expression), $._statement),
    return_statement: ($) => seq('return', optional($._expressions)),
    throw_statement: ($) => seq('throw', $._expressions),
    break_statement: ($) => 'break',
    continue_statement: ($) => 'continue',
    try_statement: ($) =>
      seq(
        'try',
        $.block,
        optional(seq('catch', optional(seq('(', $.identifier, optional($.type_annotation), ')')), $.block)),
        optional(seq('finally', $.block)),
      ),
    switch_statement: ($) =>
      seq(
        'switch',
        $.parenthesized_expression,
        '{',
        repeat(
          choice(
            seq('case', $._expressions, ':', repeat($._statement)),
            seq('default', ':', repeat($._statement)),
          ),
        ),
        '}',
      ),

    // ── Expressions ──────────────────────────────────────────────────

    _expression: ($) =>
      choice(
        $.identifier,
        $.topic,
        $.number,
        $.string,
        $.template_string,
        $.tagged_template,
        $.true,
        $.false,
        $.null,
        $.undefined,
        $.this,
        $.array,
        $.object,
        $.parenthesized_expression,
        $.function_expression,
        $.arrow_function,
        $.member_expression,
        $.subscript_expression,
        $.call_expression,
        $.new_expression,
        $.unary_expression,
        $.update_expression,
        $.await_expression,
        $.binary_expression,
        $.pipe_expression,
        $.is_expression,
        $.as_expression,
        $.non_null_expression,
        $.assignment_expression,
        $.ternary_expression,
        $.match_expression,
        $.spread_element,
        $.yield_expression,
      ),

    // `%` is the pipe's topic where an operand is expected and the
    // remainder operator where an operator is.
    topic: (_) => '%',
    true: (_) => 'true',
    false: (_) => 'false',
    null: (_) => 'null',
    undefined: (_) => 'undefined',
    this: (_) => 'this',

    number: (_) => {
      const digits = /[0-9][0-9_]*/;
      const hex = /0[xX][0-9a-fA-F][0-9a-fA-F_]*/;
      const bin = /0[bB][01][01_]*/;
      const exponent = /[eE][+-]?[0-9][0-9_]*/;
      return token(
        choice(
          hex,
          bin,
          seq(digits, optional(seq('.', optional(digits))), optional(exponent)),
          seq('.', digits, optional(exponent)),
        ),
      );
    },

    // A fragment is immediate, and above a comment, so `"// heading"` is a
    // string and not a comment that swallows the closing quote.
    string: ($) =>
      choice(
        seq(
          '"',
          repeat(choice(alias(token.immediate(prec(1, /[^"\\\r\n]+/)), $.string_fragment), $.escape_sequence)),
          '"',
        ),
        seq(
          "'",
          repeat(choice(alias(token.immediate(prec(1, /[^'\\\r\n]+/)), $.string_fragment), $.escape_sequence)),
          "'",
        ),
      ),
    escape_sequence: (_) => token.immediate(seq('\\', /(.|\r?\n)/)),

    template_string: ($) =>
      seq(
        '`',
        repeat(
          choice(
            // As in a string; a lone `$` has no precedence, so `${` is
            // the longer token and starts a substitution.
            alias(token.immediate(prec(1, /[^`\\$]+/)), $.string_fragment),
            alias(token.immediate('$'), $.string_fragment),
            $.escape_sequence,
            $.template_substitution,
          ),
        ),
        '`',
      ),
    template_substitution: ($) => seq('${', $._expressions, '}'),
    // t`Just now`, plural(...) is an ordinary call.
    tagged_template: ($) =>
      prec(PREC.call, seq(field('tag', $._expression), field('template', $.template_string))),

    array: ($) => seq('[', commaSep($._expression), ']'),

    object: ($) =>
      seq(
        '{',
        commaSep(
          choice(
            $.pair,
            $.spread_element,
            $.shorthand_property,
            $.method_definition,
          ),
        ),
        '}',
      ),
    pair: ($) =>
      seq(
        field('key', choice($.identifier, $.string, $.number, $.computed_key)),
        ':',
        field('value', $._expression),
      ),
    computed_key: ($) => seq('[', $._expression, ']'),
    shorthand_property: ($) => $.identifier,
    method_definition: ($) =>
      seq(
        optional('async'),
        field('name', choice($.identifier, $.computed_key)),
        $.formal_parameters,
        optional($.type_annotation),
        $.block,
      ),
    spread_element: ($) => prec.right(seq('...', $._expression)),

    parenthesized_expression: ($) => seq('(', $._expressions, ')'),

    function_expression: ($) =>
      seq(
        optional('async'),
        'function',
        optional('*'),
        optional(field('name', $.identifier)),
        $.formal_parameters,
        optional($.type_annotation),
        $.block,
      ),

    // Right-associative, so a body takes a pipe at the same precedence whole.
    arrow_function: ($) =>
      prec.right(
        PREC.arrow,
        seq(
          optional('async'),
          choice(
            field('parameter', $.identifier),
            seq($.formal_parameters, optional($.type_annotation)),
          ),
          '=>',
          field('body', choice($._expression, $.block)),
        ),
      ),

    member_expression: ($) =>
      prec(
        PREC.member,
        seq(
          field('object', $._expression),
          choice('.', '?.'),
          field('property', $._name),
        ),
      ),
    subscript_expression: ($) =>
      prec.right(
        PREC.member,
        seq(
          field('object', $._expression),
          optional('?.'),
          '[',
          field('index', $._expressions),
          ']',
        ),
      ),
    call_expression: ($) =>
      prec(
        PREC.call,
        seq(
          field('function', $._expression),
          optional('?.'),
          field('arguments', $.arguments),
        ),
      ),
    arguments: ($) => seq('(', commaSep($._expression), ')'),
    new_expression: ($) =>
      prec.right(
        PREC.new,
        seq(
          'new',
          field('constructor', $._expression),
          optional($.type_arguments),
          optional(field('arguments', $.arguments)),
        ),
      ),

    unary_expression: ($) =>
      prec.left(
        PREC.unary,
        seq(
          field('operator', choice('!', '~', '-', '+', 'typeof', 'void', 'delete')),
          field('argument', $._expression),
        ),
      ),
    update_expression: ($) =>
      prec.left(
        PREC.postfix,
        choice(
          seq(field('argument', $._expression), field('operator', choice('++', '--'))),
          seq(field('operator', choice('++', '--')), field('argument', $._expression)),
        ),
      ),
    yield_expression: ($) =>
      prec.right(PREC.assign, seq('yield', optional('*'), optional($._expression))),
    await_expression: ($) => prec.left(PREC.unary, seq('await', $._expression)),
    non_null_expression: ($) => prec(PREC.postfix, seq($._expression, '!')),
    as_expression: ($) =>
      prec.left(PREC.rel, seq($._expression, choice('as', 'satisfies'), $._type)),

    binary_expression: ($) =>
      choice(
        ...[
          ['??', PREC.nullish],
          ['||', PREC.or],
          ['&&', PREC.and],
          ['|', PREC.bit_or],
          ['^', PREC.bit_xor],
          ['&', PREC.bit_and],
          ['==', PREC.equal],
          ['!=', PREC.equal],
          ['===', PREC.equal],
          ['!==', PREC.equal],
          ['<', PREC.rel],
          ['<=', PREC.rel],
          ['>', PREC.rel],
          ['>=', PREC.rel],
          ['instanceof', PREC.rel],
          ['in', PREC.rel],
          ['<<', PREC.shift],
          ['>>', PREC.shift],
          ['>>>', PREC.shift],
          ['+', PREC.add],
          ['-', PREC.add],
          ['*', PREC.mul],
          ['/', PREC.mul],
          ['%', PREC.mul],
        ].map(([op, p]) =>
          prec.left(
            p,
            seq(field('left', $._expression), field('operator', op), field('right', $._expression)),
          ),
        ),
        prec.right(
          PREC.exp,
          seq(field('left', $._expression), field('operator', '**'), field('right', $._expression)),
        ),
      ),

    // §4.17.1: the head, then a body that reads the topic `%`.
    pipe_expression: ($) =>
      prec.left(
        PREC.pipe,
        seq(field('head', $._expression), '|>', field('body', $._expression)),
      ),

    // §4.18: `x is pattern` is the same test as a boolean.
    is_expression: ($) =>
      prec.left(PREC.rel, seq(field('value', $._expression), 'is', field('pattern', $._pattern))),

    assignment_expression: ($) =>
      prec.right(
        PREC.assign,
        seq(
          field('left', $._expression),
          field(
            'operator',
            choice('=', '+=', '-=', '*=', '/=', '%=', '**=', '<<=', '>>=', '&=', '|=', '^=', '&&=', '||=', '??='),
          ),
          field('right', $._expression),
        ),
      ),

    ternary_expression: ($) =>
      prec.right(
        PREC.ternary,
        seq(
          field('condition', $._expression),
          '?',
          field('consequence', $._expression),
          ':',
          field('alternative', $._expression),
        ),
      ),

    // ── match and patterns (§4.18) ───────────────────────────────────

    match_expression: ($) =>
      seq(
        'match',
        field('subject', $.parenthesized_expression),
        '{',
        repeat($.match_arm),
        '}',
      ),
    match_arm: ($) =>
      choice(
        seq('when', field('pattern', $._pattern), ':', field('value', $._expression), optional(';')),
        seq($.default_label, ':', field('value', $._expression), optional(';')),
      ),
    default_label: (_) => 'default',

    _pattern: ($) => choice($.or_pattern, $._and_pattern),
    or_pattern: ($) => prec.left(1, seq($._pattern, 'or', $._and_pattern)),
    _and_pattern: ($) => choice($.and_pattern, $._not_pattern),
    and_pattern: ($) => prec.left(2, seq($._and_pattern, 'and', $._not_pattern)),
    _not_pattern: ($) => choice($.not_pattern, $._primary_pattern),
    not_pattern: ($) => seq('not', $._not_pattern),

    _primary_pattern: ($) =>
      choice(
        $.number,
        $.negative_number,
        $.positive_number,
        $.string,
        $.template_string,
        $.regex,
        $.true,
        $.false,
        $.null,
        $.undefined,
        $.binding_pattern,
        $.guard_pattern,
        $.array_pattern,
        $.object_pattern,
        $.extractor_pattern,
        $.pattern_name,
        $.parenthesized_pattern,
      ),
    negative_number: ($) => seq('-', $.number),
    // §4.18: `+0` is not `0`, which matches `-0` too.
    positive_number: ($) => seq('+', $.number),
    regex: (_) =>
      token(seq('/', /([^/\\\n\[]|\\.|\[([^\]\\\n]|\\.)*\])+/, '/', /[a-z]*/)),
    binding_pattern: ($) => seq(choice('let', 'const'), field('name', $.identifier)),
    guard_pattern: ($) => seq('if', $.parenthesized_expression),
    array_pattern: ($) => seq('[', commaSep(choice($._pattern, $.rest_pattern)), ']'),
    rest_pattern: ($) => seq('...', optional($.binding_pattern)),
    object_pattern: ($) =>
      seq('{', commaSep(choice($.object_pattern_pair, $.binding_pattern, $.object_pattern_key, $.rest_pattern)), '}'),
    object_pattern_pair: ($) =>
      seq(field('key', choice($.identifier, $.string, $.computed_key)), ':', $._pattern),
    object_pattern_key: ($) => $.identifier,
    // `choices.current`, `choices[index]`. A computed index is a node of
    // its own, so its names are read as the expressions they are, not as
    // segments of the reference.
    pattern_name: ($) =>
      seq($.identifier, repeat(choice(seq('.', $.identifier), $.pattern_index))),
    pattern_index: ($) => seq('[', $._expressions, ']'),
    extractor_pattern: ($) =>
      prec(1, seq($.pattern_name, '(', commaSep(choice($._pattern, $.rest_pattern)), ')')),
    parenthesized_pattern: ($) => seq('(', $._pattern, ')'),

    identifier: (_) => /[\p{L}_$][\p{L}\p{N}_$]*/,
  },
});
