/**
 * @file The grammar of Lucid for tree-sitter.
 * @license MIT OR Apache-2.0
 *
 * The productions of SPEC.md, section 3 (Core grammar), for the highlighting and the structure of
 * a source in an editor. Strict on the form: what the grammar of the specification does not
 * produce is an error here too. Permissive on the rules that lucidc checks after reading the form:
 * the spelling of a name by its class, where `@name` and `@allow` stand, the shape of the branches
 * of a block, duplicates; the diagnostics of lucidc say those. test/repository.mjs checks the
 * grammar against the parser of lucidc on every `.luc` of the repository.
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

// The precedence of the operators, as `precedence` in src/parser.rs, and of what binds tighter.
// The bitwise operators and `**` (v0.14) take Rust's places, `**` those of Solidity and
// JavaScript; test/precedence.mjs checks the trees of both parsers on the same expressions.
const PREC = {
  coalesce: 1,
  or: 2,
  and: 3,
  equal: 4,
  compare: 5,
  bit_or: 6,
  bit_xor: 7,
  bit_and: 8,
  shift: 9,
  sum: 10,
  product: 11,
  power: 12,
  unary: 13,
  postfix: 14,
};

const commaSep1 = (rule) => seq(rule, repeat(seq(',', rule)));
// A list that a bracket closes may end with a comma (v0.13).
const commaSepTrailing = (rule) => optional(seq(commaSep1(rule), optional(',')));
// The operators of an assignment (`place assign expr`).
const ASSIGN = ['=', '+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '<<=', '>>='];

module.exports = grammar({
  name: 'lucid',

  // A keyword is a word of the grammar only where the grammar expects it: elsewhere it is a name.
  word: ($) => $.identifier,

  // Block comments nest, which a regular expression cannot read: src/scanner.c.
  externals: ($) => [$.block_comment],

  extras: ($) => [/\s/, $.line_comment, $.doc_comment, $.block_comment],

  supertypes: ($) => [$._expression, $._declaration, $._type, $._statement],

  conflicts: ($) => [
    // `if c { … } else { … }` at the start of a statement is a statement, or the start of an
    // expression (`if c { 1 } else { 2 } + 1`): the parser of lucidc decides with the shape of the
    // branches, this grammar with what follows.
    [$._statement_expression, $._expression],
    // `assert(c)` at the start of a statement or of a branch is a check, or a call that continues
    // (`assert(c)?;`): the check when both read to the end (`prec.dynamic`).
    [$.check_expression, $._check_word],
  ],

  rules: {
    // A file: its imports, then a contract, or the structs, type aliases and constants of a module;
    // or a test file, without imports (v0.20).
    source_file: ($) =>
      choice(
        seq(
          repeat($.import_declaration),
          optional(choice($.contract_declaration, repeat1($._shared_declaration))),
        ),
        $.test_declaration,
      ),

    // ------------------------------------------------------------------------------------ imports

    // `import { Quote } from "./types/Sale.luc";`, `import coin from .clarity_coin;`,
    // `import oracle, { price_source as PriceSource } from .oracle;`.
    import_declaration: ($) =>
      seq(
        repeat($.attribute),
        'import',
        choice(
          seq($.import_list, 'from', field('source', choice($.string, $.contract_path))),
          seq(
            field('binding', $.identifier),
            optional(seq(',', $.import_list)),
            'from',
            field('source', $.contract_path),
          ),
        ),
        ';',
      ),
    import_list: ($) => seq('{', commaSepTrailing($.import_item), '}'),
    import_item: ($) =>
      seq(field('name', $._path_name), optional(seq('as', field('alias', $.identifier)))),

    // `.clarity-coin`, `'SP3FB….sip-010-trait-ft-standard`: a contract name is read with its
    // hyphens, as in Clarity. A principal followed by `.` always starts a contract path.
    contract_path: ($) =>
      choice(
        seq('.', field('name', $._path_name)),
        prec(PREC.postfix + 1, seq(field('address', $.principal), '.', field('name', $._path_name))),
      ),
    // `.traits::reader`.
    trait_path: ($) => seq(field('contract', $.contract_path), '::', field('trait', $._path_name)),
    _path_name: ($) => choice(alias($._path_segment, $.identifier), $.quoted_identifier),
    _path_segment: (_) => /[A-Za-z][A-Za-z0-9_-]*/,

    // ----------------------------------------------------------------------------------- contract

    contract_declaration: ($) =>
      seq(
        repeat($.attribute),
        'contract',
        field('name', alias($.identifier, $.type_identifier)),
        optional($.implements_clause),
        field('body', $.declaration_list),
      ),
    // `implements Sip010, .traits::reader`: an imported trait alias, or a trait path.
    implements_clause: ($) =>
      seq('implements', commaSep1(choice(alias($.identifier, $.type_identifier), $.trait_path))),
    declaration_list: ($) => seq('{', repeat($._declaration), '}'),

    // What a module shares: since v0.23, functions too, written `fn` without a visibility.
    _shared_declaration: ($) =>
      choice(
        $.struct_declaration,
        $.type_alias_declaration,
        $.constant_declaration,
        $.function_declaration,
      ),

    _declaration: ($) =>
      choice(
        $.function_declaration,
        $.constant_declaration,
        $.state_declaration,
        $.map_declaration,
        $.struct_declaration,
        $.type_alias_declaration,
        $.token_declaration,
        $.trait_declaration,
        $.clarity_declaration,
        $.init_declaration,
      ),

    // `@allow(unwrap-panic, clarinet:unused_const)`, `@name("published-name")`, `@abi(kebab)`.
    attribute: ($) =>
      seq(
        '@',
        choice(
          seq('allow', '(', commaSepTrailing($.lint_name), ')'),
          seq('name', '(', field('published', $.string), ')'),
          seq('abi', '(', 'kebab', ')'),
        ),
      ),
    // The name of a warning, with its hyphens, or of a lint of Clarinet.
    lint_name: (_) => /[a-z][a-z0-9_]*(-[a-z0-9_]+)*(:[a-z][a-z0-9_]*)?/,

    visibility: (_) => choice('public', 'private', 'readonly'),

    // A function of a contract has a visibility; one of a module has none (v0.23), which the
    // compiler requires of each.
    function_declaration: ($) =>
      seq(
        repeat($.attribute),
        optional(field('visibility', $.visibility)),
        'fn',
        field('name', $._name),
        field('parameters', $.parameters),
        ':',
        field('return_type', $._type),
        field('body', $.block),
      ),
    parameters: ($) => seq('(', commaSepTrailing($.parameter), ')'),
    parameter: ($) =>
      seq(repeat($.attribute), field('name', $._name), ':', field('type', $._type)),

    constant_declaration: ($) =>
      seq(
        repeat($.attribute),
        'const',
        field('name', $._name),
        optional(seq(':', field('type', $._type))),
        '=',
        field('value', $._expression),
        ';',
      ),
    state_declaration: ($) =>
      seq(
        repeat($.attribute),
        'state',
        field('name', $._name),
        ':',
        field('type', $._type),
        '=',
        field('value', $._expression),
        ';',
      ),
    map_declaration: ($) =>
      seq(
        repeat($.attribute),
        'map',
        field('name', $._name),
        ':',
        'Map',
        '<',
        field('key', $._type),
        ',',
        field('value', $._type),
        '>',
        ';',
      ),
    struct_declaration: ($) =>
      seq(
        repeat($.attribute),
        'struct',
        field('name', alias($.identifier, $.type_identifier)),
        field('body', $.field_declaration_list),
      ),
    field_declaration_list: ($) => seq('{', commaSepTrailing($.field_declaration), '}'),
    field_declaration: ($) =>
      seq(repeat($.attribute), field('name', $._name), ':', field('type', $._type)),
    // `type Memo = Buff<34>?;`
    type_alias_declaration: ($) =>
      seq(
        'type',
        field('name', alias($.identifier, $.type_identifier)),
        '=',
        field('type', $._type),
        ';',
      ),
    // `token gold: Fungible<1_000_000>;`, `token gold: Fungible<MAX_SUPPLY>;`, `token silver:
    // Fungible;`, `token badge: NonFungible<uint>;` (v0.23). `token` is a keyword at the start of a
    // declaration only, `Fungible` and `NonFungible` after `token name:` only: names everywhere
    // else (`word`). The supply cap is a decimal number without suffix, or a name, the constant
    // that lucidc checks.
    token_declaration: ($) =>
      seq(
        repeat($.attribute),
        'token',
        field('name', $._name),
        ':',
        choice(
          seq(
            'Fungible',
            optional(
              seq('<', field('supply_cap', choice(alias(/[0-9][0-9_]*/, $.integer), $._name)), '>'),
            ),
          ),
          seq('NonFungible', '<', field('identifier_type', $._type), '>'),
        ),
        ';',
      ),
    trait_declaration: ($) =>
      seq('trait', field('name', $._name), '{', repeat($.method_signature), '}'),
    method_signature: ($) =>
      seq(
        'fn',
        field('name', $._name),
        field('parameters', $.parameters),
        ':',
        field('return_type', $._type),
        ';',
      ),
    clarity_declaration: ($) => seq('clarity', field('body', $.clarity_block)),
    // `init { … }` (v0.18), the code run at deployment: `init` is a keyword at the start of a
    // declaration only, a name everywhere else (`word`).
    init_declaration: ($) => seq(repeat($.attribute), 'init', field('body', $.block)),

    // ---------------------------------------------------------------------------------- test file

    // `test StxDefi { … }` (v0.20): the properties, invariants, private functions and constants
    // that extend the contract it names in the simnet. `test` is a keyword at the top of a file
    // only, `property` and `invariant` at the start of a member of a test file: names everywhere
    // else (`word`). Without an attribute before `test`.
    test_declaration: ($) =>
      seq(
        'test',
        field('name', alias($.identifier, $.type_identifier)),
        field('body', $.test_declaration_list),
      ),
    // Its functions are private: lucidc refuses a `public fn` there, which the grammar reads.
    test_declaration_list: ($) =>
      seq(
        '{',
        repeat(
          choice(
            $.property_declaration,
            $.invariant_declaration,
            $.function_declaration,
            $.constant_declaration,
          ),
        ),
        '}',
      ),
    // `property deposit_credits(amount: uint) { … }`: no result type; `assume(c);` and
    // `assert(c);` in its block.
    property_declaration: ($) =>
      seq(
        repeat($.attribute),
        'property',
        field('name', $._name),
        field('parameters', $.parameters),
        field('body', $.block),
      ),
    // `invariant name { condition }`: no parameters, a `bool` written without its type.
    invariant_declaration: ($) =>
      seq(repeat($.attribute), 'invariant', field('name', $._name), field('body', $.block)),

    // ------------------------------------------------------------------------------ Clarity text

    // The text of a `clarity` block, which the Clarity parser of lucidc reads: lists, tuples,
    // strings and `;;` comments, so that the braces of a tuple do not end the block.
    clarity_block: ($) => seq('{', repeat($._clarity_form), '}'),
    _clarity_form: ($) =>
      choice($.clarity_list, $.clarity_tuple, $.clarity_string, $.clarity_comment, $.clarity_atom),
    clarity_list: ($) => seq('(', repeat($._clarity_form), ')'),
    clarity_tuple: ($) => seq('{', repeat($._clarity_form), '}'),
    clarity_string: (_) => token(seq(optional('u'), '"', repeat(choice(/[^"\\]/, /\\./)), '"')),
    clarity_comment: (_) => token(seq(';;', /.*/)),
    clarity_atom: (_) => /[^\s(){}";]+/,

    // -------------------------------------------------------------------------------------- types

    _type: ($) =>
      choice(
        $.primitive_type,
        alias($.identifier, $.type_identifier),
        $.quoted_identifier,
        $.sized_type,
        $.list_type,
        $.result_type,
        $.trait_type,
        $.tuple_type,
        $.optional_type,
      ),
    primitive_type: (_) => choice('int', 'uint', 'bool', 'principal'),
    // `Buff<34>`, `Ascii<32>`, `Utf8<64>`.
    sized_type: ($) =>
      seq(choice('Buff', 'Ascii', 'Utf8'), '<', field('bound', $.integer), '>'),
    list_type: ($) =>
      seq('List', '<', field('element', $._type), ',', field('bound', $.integer), '>'),
    result_type: ($) =>
      seq('Result', '<', field('ok', $._type), ',', field('err', $._type), '>'),
    trait_type: ($) => seq('Trait', '<', field('trait', $.identifier), '>'),
    tuple_type: ($) => seq('{', commaSepTrailing($.field_declaration), '}'),
    // `uint?`, and `uint??`, read as two optionals.
    optional_type: ($) => prec.left(seq(field('type', $._type), choice('?', '??'))),

    // ------------------------------------------------------------------------------------- blocks

    // Statements, then a final value, or nothing.
    block: ($) =>
      seq(
        '{',
        repeat($._statement),
        optional(seq(repeat($.attribute), field('value', $._expression))),
        '}',
      ),

    _statement: ($) =>
      choice(
        $.let_declaration,
        $.require_statement,
        $.check_statement,
        $.return_statement,
        $.assignment_statement,
        $.expression_statement,
      ),
    let_declaration: ($) =>
      seq(
        repeat($.attribute),
        'let',
        field('name', $._name),
        optional(seq(':', field('type', $._type))),
        '=',
        field('value', $._expression),
        ';',
      ),
    require_statement: ($) => seq(repeat($.attribute), $.require_expression, ';'),
    require_expression: ($) =>
      seq(
        'require',
        '(',
        field('condition', $._expression),
        ',',
        field('error', $._expression),
        optional(','),
        ')',
      ),
    // `assume(c);` and `assert(c);` (v0.20), the checks of a property: `assume` and `assert` open
    // one before `(` at the start of a statement or of a branch of a match, and stay names
    // everywhere else (`_check_word`). The grammar reads a check so in any block, where lucidc
    // reads it in a property only, and a call elsewhere; `assert(c)?;` is a call here too.
    check_statement: ($) => seq(repeat($.attribute), $.check_expression, ';'),
    check_expression: ($) =>
      prec.dynamic(
        1,
        seq(
          choice('assume', 'assert'),
          '(',
          field('condition', $._expression),
          optional(','),
          ')',
        ),
      ),
    // `assume` and `assert` read as a name, where the grammar could read a check.
    _check_word: ($) => alias(choice('assume', 'assert'), $.identifier),
    return_statement: ($) =>
      seq(repeat($.attribute), 'return', field('value', $._expression), ';'),
    assignment_statement: ($) =>
      seq(
        repeat($.attribute),
        field('place', $._expression),
        field('operator', choice(...ASSIGN)),
        field('value', $._expression),
        ';',
      ),
    expression_statement: ($) =>
      seq(
        repeat($.attribute),
        choice(seq($._expression, ';'), prec(1, seq($._statement_expression, optional(';')))),
      ),
    // An `if` or a `match` at the start of a statement, which needs no `;`.
    _statement_expression: ($) => choice($.if_expression, $.match_expression),

    // -------------------------------------------------------------------------------- expressions

    _expression: ($) =>
      choice(
        $.identifier,
        $._check_word,
        $.quoted_identifier,
        $.integer,
        $.buffer,
        $.string,
        $.principal,
        $.boolean,
        $.none,
        $.contract_path,
        $.parenthesized_expression,
        $.list_expression,
        $.tuple_expression,
        $.if_expression,
        $.match_expression,
        $.asset_block,
        $.clarity_reference,
        $.clarity_expression,
        $.decode_expression,
        $.unary_expression,
        $.binary_expression,
        $.coalesce_expression,
        $.call_expression,
        $.member_expression,
        $.index_expression,
        $.try_expression,
        $.force_expression,
      ),

    parenthesized_expression: ($) => seq('(', $._expression, ')'),
    list_expression: ($) => seq('[', commaSepTrailing($._expression), ']'),
    // `{ a: x }`, `{ ...base, field: value }`, `{ field: value, ...base }` (v0.14): one spread,
    // first or last, and at least one field.
    tuple_expression: ($) =>
      seq(
        '{',
        choice(
          seq(optional(seq($.spread, ',')), commaSep1($.field_initializer)),
          seq(commaSep1($.field_initializer), ',', $.spread),
        ),
        optional(','),
        '}',
      ),
    spread: ($) => seq('...', $._expression),
    // `=> { assert: x }`: the brace opens a block or a tuple, where `assert` may start a check.
    field_initializer: ($) =>
      seq(field('name', choice($._name, $._check_word)), ':', field('value', $._expression)),

    // `if c { … } else if let some(v) = x { … } else { … }`.
    if_expression: ($) =>
      seq(
        'if',
        field('condition', choice($._expression, $.let_condition)),
        field('consequence', $.block),
        optional(field('alternative', $.else_clause)),
      ),
    let_condition: ($) => seq('let', $.pattern, '=', field('value', $._expression)),
    else_clause: ($) => seq('else', choice($.block, $.if_expression)),
    pattern: ($) => seq(choice('some', 'ok', 'err'), '(', field('binding', $._name), ')'),

    match_expression: ($) =>
      seq('match', field('value', $._expression), '{', commaSepTrailing($.match_arm), '}'),
    // An arm is a block, or one statement or expression without braces.
    match_arm: ($) =>
      seq(
        field('pattern', choice($.pattern, 'none')),
        '=>',
        field(
          'value',
          choice(
            prec(1, $.block),
            seq('return', $._expression),
            $.require_expression,
            $.check_expression,
            $.arm_assignment,
            $._expression,
          ),
        ),
      ),
    arm_assignment: ($) =>
      prec.right(
        seq(
          field('place', $._expression),
          field('operator', choice(...ASSIGN)),
          field('value', $._expression),
        ),
      ),

    // `as contract with stx(amount) { … }`, `restrict assets of owner with ft(coin, n) { … }`.
    asset_block: ($) =>
      seq(
        // `as` and `restrict` stay names elsewhere (SPEC.md): they open the form only before
        // `contract` and `assets`.
        choice(
          seq(alias($.identifier, 'as'), 'contract'),
          seq(alias($.identifier, 'restrict'), 'assets', 'of', field('owner', $._expression)),
        ),
        optional(seq('with', commaSep1($.allowance))),
        field('body', $.block),
      ),
    allowance: ($) => seq(field('name', $._name), optional(field('arguments', $.arguments))),

    // `clarity::bit_and`, ``clarity::`sha512/256` ``.
    clarity_reference: ($) =>
      seq('clarity', '::', field('name', choice($.identifier, $.quoted_identifier))),
    // `clarity<uint> { (+ a b) }`.
    clarity_expression: ($) =>
      seq('clarity', '<', field('type', $._type), '>', field('body', $.clarity_block)),
    // `from_consensus_buff<T>(b)`.
    decode_expression: ($) =>
      seq(
        'from_consensus_buff',
        '<',
        field('type', $._type),
        '>',
        '(',
        field('buffer', $._expression),
        optional(','),
        ')',
      ),

    unary_expression: ($) =>
      prec(PREC.unary, seq(field('operator', choice('!', '-', '~')), field('operand', $._expression))),

    binary_expression: ($) => {
      /** @type {[number, RuleOrLiteral][]} */
      const table = [
        [PREC.or, '||'],
        [PREC.and, '&&'],
        [PREC.equal, choice('==', '!=')],
        [PREC.compare, choice('<', '<=', '>', '>=')],
        [PREC.bit_or, '|'],
        [PREC.bit_xor, '^'],
        [PREC.bit_and, '&'],
        [PREC.shift, choice('<<', '>>')],
        [PREC.sum, choice('+', '-')],
        [PREC.product, choice('*', '/', '%')],
      ];
      return choice(
        ...table.map(([precedence, operator]) =>
          prec.left(
            precedence,
            seq(
              field('left', $._expression),
              field('operator', operator),
              field('right', $._expression),
            ),
          ),
        ),
        // `a ** b ** c` is `a ** (b ** c)`.
        prec.right(
          PREC.power,
          seq(field('left', $._expression), field('operator', '**'), field('right', $._expression)),
        ),
      );
    },
    // `x ?? d`, `x ?? return e`: the lowest precedence, right-associative.
    coalesce_expression: ($) =>
      prec.right(
        PREC.coalesce,
        seq(field('left', $._expression), '??', optional('return'), field('right', $._expression)),
      ),

    call_expression: ($) =>
      prec(PREC.postfix, seq(field('function', $._expression), field('arguments', $.arguments))),
    arguments: ($) => seq('(', commaSepTrailing($._expression), ')'),
    // `x.f`, and `xs.map(f)`: `map` is a method name after a dot.
    member_expression: ($) =>
      prec(
        PREC.postfix,
        seq(
          field('object', $._expression),
          '.',
          field('member', choice($.identifier, $.quoted_identifier, alias('map', $.identifier))),
        ),
      ),
    index_expression: ($) =>
      prec(
        PREC.postfix,
        seq(field('object', $._expression), '[', field('index', $._expression), ']'),
      ),
    try_expression: ($) => prec(PREC.postfix, seq(field('value', $._expression), '?')),
    force_expression: ($) => prec(PREC.postfix, seq(field('value', $._expression), '!')),

    // ---------------------------------------------------------------------- names and literals

    _name: ($) => choice($.identifier, $.quoted_identifier),
    identifier: (_) => /[A-Za-z_][A-Za-z0-9_]*/,
    // A name between backticks: a Clarity name without a Lucid spelling.
    quoted_identifier: (_) => /`[A-Za-z0-9_!?+*\/=<>-]+`/,

    // `1_000`, `10u`.
    integer: (_) => /[0-9][0-9_]*u?/,
    // `0x0102`.
    buffer: (_) => /0x[0-9A-Fa-f]*/,
    // `"…"` (ASCII) and `u"…"` (UTF-8).
    string: ($) =>
      seq(
        choice('"', 'u"'),
        repeat(choice($.string_content, $.escape_sequence)),
        token.immediate('"'),
      ),
    string_content: (_) => token.immediate(prec(1, /[^"\\]+/)),
    escape_sequence: (_) => token.immediate(/\\./),
    // `'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE`.
    principal: (_) => /'[A-Za-z0-9]+/,
    boolean: (_) => choice('true', 'false'),
    none: (_) => 'none',

    // ----------------------------------------------------------------------------------- comments

    // `//`, but not `///` followed by anything but `/`: `////` is an ordinary comment.
    line_comment: (_) => token(seq('//', optional(choice(seq(/[^\/\n]/, /.*/), seq('//', /.*/))))),
    // `///` followed by anything but `/`: a doc line. Whether it documents a declaration is for
    // lucidc to say (`unused-doc`).
    doc_comment: (_) => token(seq('///', optional(seq(/[^\/\n]/, /.*/)))),
  },
});
