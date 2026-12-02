; Highlights for Ljós's own dialect (.ljos).

(comment) @comment

; ── QML structure ───────────────────────────────────────────────────
(pragma_statement name: (identifier) @attribute)
(import_statement source: (qualified_identifier) @module)
(import_statement source: (string) @string)
(import_statement alias: (identifier) @module)

(object_declaration type: (qualified_identifier) @type)
(object_declaration target: (qualified_identifier) @property)
(component_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type)

(property_declaration name: (identifier) @property)
(property_declaration type: (type_name) @type)
(signal_declaration name: (identifier) @function)

; `id: name` and the handlers `onClicked: …`
((property_binding name: (qualified_identifier) @keyword)
  (#eq? @keyword "id"))
((property_binding name: (qualified_identifier (identifier) @function.method .))
  (#match? @function.method "^on[A-Z]"))
(property_binding name: (qualified_identifier) @property)

(function_declaration name: (identifier) @function)
(function_expression name: (identifier) @function)
(method_definition name: (identifier) @function.method)

; ── Types ───────────────────────────────────────────────────────────
(type_name) @type
(type_predicate (identifier) @variable.parameter)
(literal_type) @type

; ── Expressions ─────────────────────────────────────────────────────
(call_expression function: (identifier) @function)
(call_expression function: (member_expression property: (identifier) @function.method))
(member_expression property: (identifier) @property)
(pair key: (identifier) @property)
(parameter name: (identifier) @variable.parameter)
(arrow_function parameter: (identifier) @variable.parameter)
(shorthand_property (identifier) @property)

(identifier) @variable
((identifier) @constant
  (#match? @constant "^[A-Z][A-Z0-9_]+$"))
((identifier) @type
  (#match? @type "^[A-Z]"))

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
(pattern_name) @constant
(extractor_pattern (pattern_name) @function)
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
