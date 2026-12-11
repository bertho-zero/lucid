; The highlighting of Lucid. Capture names of nvim-treesitter: the tree-sitter CLI, Helix and Zed
; fall back to the prefix they know (`keyword.function` → `keyword`). Where two patterns capture
; the same node, the later one wins: general patterns come first.

; Names.
(identifier) @variable
(quoted_identifier) @variable

; A constant is written in SCREAMING_SNAKE (SPEC.md, Naming).
((identifier) @constant
  (#match? @constant "^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$"))

; Types.
(type_identifier) @type
(primitive_type) @type.builtin
[
  "Buff"
  "Ascii"
  "Utf8"
  "List"
  "Result"
  "Trait"
  "Map"
  "Token"
] @type.builtin
(trait_type
  trait: (identifier) @type)
(trait_declaration
  name: (identifier) @type)

; Declarations and their members.
(function_declaration
  name: (identifier) @function)
(property_declaration
  name: (identifier) @function)
(invariant_declaration
  name: (identifier) @function)
(method_signature
  name: (identifier) @function.method)
(parameter
  name: (identifier) @variable.parameter)
(field_declaration
  name: (_) @property)
(field_initializer
  name: (_) @property)
(member_expression
  member: (_) @property)
(constant_declaration
  name: (identifier) @constant)
(pattern
  binding: (identifier) @variable)
"max_supply" @property

; The context roots before a member: `tx.sender`, `block.height`, `stx.transfer(…)`,
; `contract.caller`, `chain.id`; since v0.14, `secp256k1.verify(…)`, `bitcoin.tx_output(…)`,
; `principal.of(…)`… The list is `ROOTS` of src/ast.rs (test/consistency.mjs).
(member_expression
  object: (identifier) @variable.builtin
  (#any-of? @variable.builtin "tx" "contract" "stx" "block" "chain" "secp256k1" "secp256r1" "ed25519" "bitcoin" "principal"))

; Calls.
(call_expression
  function: (identifier) @function.call)
(call_expression
  function: (member_expression
    member: (identifier) @function.method.call))
((call_expression
  function: (identifier) @constructor)
  (#any-of? @constructor "ok" "err" "some"))
(pattern
  [
    "some"
    "ok"
    "err"
  ] @constructor)
(match_arm
  pattern: "none" @constant.builtin)
(clarity_reference
  name: (_) @function.builtin)
"from_consensus_buff" @function.builtin
(allowance
  name: (_) @function.builtin)

; Contracts and traits.
(contract_path
  name: (_) @module)
(contract_path
  address: (principal) @constant)
(trait_path
  trait: (_) @type)
(import_declaration
  binding: (identifier) @module)
(import_item
  name: (_) @type)
(import_item
  alias: (identifier) @type)

; Attributes.
(attribute
  "@" @attribute)
(attribute
  [
    "allow"
    "name"
    "abi"
    "kebab"
  ] @attribute)
(lint_name) @string.special

; Keywords.
[
  "import"
  "from"
  "as"
  "contract"
  "implements"
  "struct"
  "type"
  "trait"
  "clarity"
  "init"
  "test"
  "const"
  "state"
  "map"
  "fungible"
  "nonfungible"
  "let"
  "restrict"
  "assets"
  "of"
  "with"
] @keyword

[
  "fn"
  "property"
  "invariant"
] @keyword.function

(visibility) @keyword.modifier

[
  "return"
  "require"
  "assume"
  "assert"
] @keyword.return

[
  "if"
  "else"
  "match"
] @keyword.conditional

; Literals.
(integer) @number
(buffer) @number
(string) @string
(escape_sequence) @string.escape
(principal) @constant
(boolean) @boolean
(none) @constant.builtin

; Operators and punctuation.
[
  "="
  "+="
  "-="
  "*="
  "/="
  "%="
  "&="
  "|="
  "^="
  "<<="
  ">>="
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "+"
  "-"
  "*"
  "/"
  "%"
  "**"
  "&"
  "|"
  "^"
  "~"
  "<<"
  ">>"
  "!"
  "&&"
  "||"
  "??"
  "?"
  "=>"
  "..."
] @operator

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ","
  ";"
  ":"
  "."
  "::"
] @punctuation.delimiter

; Comments.
(line_comment) @comment
(block_comment) @comment
(doc_comment) @comment.documentation

; The Clarity of a `clarity` block, for a host without a Clarity grammar to inject.
(clarity_comment) @comment
(clarity_string) @string
(clarity_list
  .
  (clarity_atom) @function.builtin)
