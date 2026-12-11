; Scopes, definitions and references: a host that reads them colours a reference as its
; definition.
[
  (source_file)
  (function_declaration)
  (property_declaration)
  (block)
  (match_arm)
  (if_expression)
] @local.scope

(parameter
  name: (identifier) @local.definition.parameter)
(let_declaration
  name: (identifier) @local.definition.var)
(pattern
  binding: (identifier) @local.definition.var)
(function_declaration
  name: (identifier) @local.definition.function)
(property_declaration
  name: (identifier) @local.definition.function)
(invariant_declaration
  name: (identifier) @local.definition.function)
(constant_declaration
  name: (identifier) @local.definition.constant)
(state_declaration
  name: (identifier) @local.definition.var)
(map_declaration
  name: (identifier) @local.definition.var)
(fungible_token_declaration
  name: (identifier) @local.definition.var)
(nonfungible_token_declaration
  name: (identifier) @local.definition.var)

(identifier) @local.reference
