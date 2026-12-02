; Highlights for Ljós's own dialect (.ljos).
;
; When several patterns capture one node, the last one wins (tree-sitter's
; highlighter and Neovim agree; test/highlight checks it), so the general
; patterns come first and each more specific one after what it narrows.
; Captures are on identifiers, the innermost nodes: a capture on a parent
; would be coloured over by the identifier's own.

(comment) @comment

; ── Any name ────────────────────────────────────────────────────────
(identifier) @variable
((identifier) @type
  (#match? @type "^[A-Z]"))
((identifier) @constant
  (#match? @constant "^[A-Z][A-Z0-9_]+$"))

; ── QML structure ───────────────────────────────────────────────────
(pragma_statement name: (identifier) @attribute)
(import_statement source: (qualified_identifier (identifier) @module))
(import_statement source: (string) @string)
(import_statement alias: (identifier) @module)

(object_declaration type: (qualified_identifier (identifier) @type))
(object_declaration target: (qualified_identifier (identifier) @property))
(component_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type)

(property_declaration name: (identifier) @property)
(signal_declaration name: (identifier) @function)

; A binding's name, then `id: name` and the handlers `onClicked: …`.
(property_binding name: (qualified_identifier (identifier) @property))
((property_binding name: (qualified_identifier . (identifier) @keyword .))
  (#eq? @keyword "id"))
((property_binding name: (qualified_identifier (identifier) @function.method .))
  (#match? @function.method "^on[A-Z]"))

(function_declaration name: (identifier) @function)
(function_expression name: (identifier) @function)
(method_definition name: (identifier) @function.method)

; ── Expressions ─────────────────────────────────────────────────────
(member_expression property: (identifier) @property)
(call_expression function: (identifier) @function)
(tagged_template tag: (identifier) @function)
(call_expression function: (member_expression property: (identifier) @function.method))
(pair key: (identifier) @property)
(shorthand_property (identifier) @property)
(parameter name: (identifier) @variable.parameter)
(arrow_function parameter: (identifier) @variable.parameter)

; ── Types ───────────────────────────────────────────────────────────
; Every segment of a type's name, `real` as well as `Item.Foo`.
(type_name (identifier) @type)
(type_predicate (identifier) @variable.parameter)
(literal_type) @type

; The pipe's topic and the operator.
(topic) @variable.special
"|>" @operator.pipe

(true) @boolean
(false) @boolean
(null) @constant.builtin
(undefined) @constant.builtin
(this) @variable.builtin

(number) @number
(negative_number) @number
(positive_number) @number
(string) @string
(template_string) @string
(string_fragment) @string
(escape_sequence) @string.escape
(template_substitution ["${" "}"] @punctuation.special)
(regex) @string.regexp

; ── match and patterns ──────────────────────────────────────────────
(match_arm "when" @keyword)
(default_label) @keyword
(binding_pattern ["let" "const"] @keyword)
(binding_pattern name: (identifier) @variable)
(guard_pattern "if" @keyword)
(or_pattern "or" @keyword.operator)
(and_pattern "and" @keyword.operator)
(not_pattern "not" @keyword.operator)
(is_expression "is" @keyword.operator)
(type_predicate "is" @keyword.operator)
; Only the reference's own segments: a computed index keeps the
; colours of the expression it is.
(pattern_name (identifier) @constant)
(extractor_pattern (pattern_name (identifier) @function))
(object_pattern_key (identifier) @property)
(object_pattern_pair key: (identifier) @property)

; ── Keywords and operators ──────────────────────────────────────────
[
  "property" "readonly" "required" "default" "signal" "component" "enum"
  "pragma" "import" "as" "on"
  "function" "async" "await" "return" "const" "let" "var" "using"
  "if" "else" "for" "while" "switch" "case"
  "try" "catch" "finally" "throw" "new" "typeof" "void" "delete"
  "in" "of" "instanceof" "yield" "match" "satisfies" "keyof" "asserts"
] @keyword

[
  "=" "+=" "-=" "*=" "/=" "%=" "**=" "&&=" "||=" "??="
  "==" "!=" "===" "!==" "<" "<=" ">" ">=" "&&" "||" "??" "!"
  "+" "-" "*" "/" "%" "**" "&" "|" "^" "~" "<<" ">>" ">>>"
  "=>" "?" "." "?." "..." "++" "--"
] @operator

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["," ";" ":"] @punctuation.delimiter

(break_statement) @keyword
(continue_statement) @keyword
