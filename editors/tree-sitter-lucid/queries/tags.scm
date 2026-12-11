; The symbols of a source, for code navigation and outlines (`tree-sitter tags`).
(contract_declaration
  name: (type_identifier) @name) @definition.module
(function_declaration
  name: (identifier) @name) @definition.function
(property_declaration
  name: (identifier) @name) @definition.function
(invariant_declaration
  name: (identifier) @name) @definition.function
(trait_declaration
  name: (identifier) @name) @definition.interface
(method_signature
  name: (identifier) @name) @definition.method
(struct_declaration
  name: (type_identifier) @name) @definition.class
(type_alias_declaration
  name: (type_identifier) @name) @definition.type
(constant_declaration
  name: (identifier) @name) @definition.constant
(call_expression
  function: (identifier) @name) @reference.call
(call_expression
  function: (member_expression
    member: (identifier) @name)) @reference.call
