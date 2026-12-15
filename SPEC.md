# Lucid language specification

Language implemented by `lucidc` 0.23.0 · Source extension `.luc` · Output `.clar` · Reference implementation in Rust ([src/](src/)).

Lucid lets you write a Stacks contract with blocks, infix operators and explicit types. The published contract is the Clarity file the compiler produces. A reader must be able to relate a Lucid operation to the read, the write or the early exit that appears in that file.

**Project status.** The syntax and rules below are those implemented by `lucidc` 0.23.0; the reference implementation is in [src/](src/). The user guide is in [docs/](docs/README.md) and the version history in [CHANGELOG.md](CHANGELOG.md). The registry was extracted from the engine. The two reference Clarity contracts were analysed and run in Clarinet; their Lucid sources are compiled and compared with them by the test suite ([section 7](#7-conformance-cases-and-results)).

## 1. A contract written in Lucid

The owner who deploys this contract can mint a fungible token. For each recipient, the contract counts the successful mints. The balance comes from the native token ledger. The counter belongs to the contract.

```lucid
/// A token with a capped supply, which only its deployer can mint, and which counts the mints of
/// each recipient.
contract Token {
    const OWNER = tx.sender;
    const OWNER_ONLY = err(100);
    const ZERO_AMOUNT = err(101);

    token token: Fungible<1_000_000>;
    map mints: Map<principal, uint>;

    /// @error OWNER_ONLY
    /// @error ZERO_AMOUNT
    public fn mint(to: principal, amount: uint): Result<bool, uint> {
        require(contract.caller == OWNER, OWNER_ONLY);
        require(amount > 0, ZERO_AMOUNT);
        token.mint(amount, to)?;
        let previous = mints[to] ?? 0;
        mints[to] = previous + 1;
        return ok(true);
    }

    readonly fn count(who: principal): uint {
        return mints[who] ?? 0;
    }

    readonly fn balance(who: principal): uint {
        return token.balance_of(who);
    }
}
```

At initialisation, `tx.sender` designates the deployer in this example. The `mint` function checks `contract.caller`, that is, the identity of the immediate caller. The two names stay distinct when another contract calls `mint`. The mint limit comes from `define-fungible-token`. Exceeding it aborts the VM, which the `?` operator lets run its course.

The two error constants are error values, `(err u100)` and `(err u101)`: `require` returns them as they are. The public function has this reference translation.

```clarity
(define-public (mint (to principal) (amount uint))
  (begin
    (asserts! (is-eq contract-caller OWNER) OWNER_ONLY)
    (asserts! (> amount u0) ZERO_AMOUNT)
    (try! (ft-mint? token amount to))
    (let ((previous (default-to u0 (map-get? mints to))))
      (map-set mints to (+ previous u1))
      (ok true))))
```

## 2. Target and coverage

The registry `src/primitives.json` is anchored on **stacks-core 4.1.0**, commit `982320e04d8b53b7f69cc5ba963ea3fc0d25cd1f`. A Lucid target fixes both the Clarity version and the analysis epoch. The only generation target is `(7, 4.1)`: Clarity 7 at epoch 4.1. `--epoch` is kept for the next Clarity version and accepts only `4.1`. The registry keeps the version bounds of each primitive, from Clarity 1 to 7: they serve diagnostics and dependencies already deployed in an earlier version, which declare their epoch and version in an adjacent `.json` file. A project installed with an unknown engine version must request an explicit update of the target. Compilation is local. Publishing to a network is a separate operation.

| Inventory | Native functions and forms | Declarations | Native keywords | Total |
|---|---:|---:|---:|---:|
| All versions 1 to 7, distinct names | 126 | 11 | 16 | 153 |
| Available in Clarity 6 | 122 | 11 | 15 | 148 |
| Available in Clarity 7 | 122 | 11 | 15 | 148 |

Clarity 6 and 7 expose the same names here. The engine nevertheless applies different rules, in particular when analysing names and arguments. Epoch 4.1 is active on testnet, and on mainnet since Bitcoin block 979,500 (SIP-046); this is why Lucid generates only Clarity 7. A new deployment uses the implicit version of the epoch and the `SmartContract` transaction type: a transaction with the versioned payload (`VersionedSmartContract`, type `0x06`) is invalid. [Release 4.1.0](https://github.com/stacks-network/stacks-core/releases/tag/4.1.0) · [Stacks Labs announcement](https://www.stacks.co/blog/stacks-4-1-clarity-7-what-to-expect)

The count covers the three enumerations of the engine. Literals, type constructors, field names, trait identifiers and block properties are handled in their syntactic context. The registry keeps in particular the five historical names `block-height`, `get-block-info?`, `as-contract`, `at-block` and `with-stacking`. For example, `at-block` can be used up to and including Clarity 4. Any use in Clarity 6 or 7 is rejected, including in a native block.

The parity aimed at has two distinct criteria. **Expression parity**: any contract accepted by the target can be represented in the body of a `contract` by means of a `clarity` block. **Idiomatic coverage**: an operation has a documented Lucid syntax, a translation and a behaviour test. The registry measures the vocabulary of the engine. The conformance cases of [section 7](#7-conformance-cases-and-results) cover two reference contracts; the coverage matrix ([docs/coverage-matrix.html](docs/coverage-matrix.html), described in [docs/testing.md](docs/testing.md)) records, for each registry entry, the Lucid form that was compiled and exercised on the target.

## 3. Core grammar

EBNF braces repeat their content zero or more times. EBNF brackets mark an optional element. Double quotes delimit terminals. The lexical rules are given after the productions.

```ebnf
file       = { import } ( contract | { shared } ) EOF | testFile ;
testFile   = [ doc ] "test" name "{" { testDecl } "}" EOF ;
testDecl   = [ doc ] ( { allow } "property" name "(" [ params ] ")" block
                     | { allow } "invariant" name block
                     | { attribute } "private" "fn" name "(" [ params ] ")" ":" type block
                     | { attribute } "const" name [ ":" type ] "=" expr ";" ) ;
import     = { allow } "import" ( "{" items "}" "from" string
                                | name [ "," "{" items "}" ] "from" contractPath
                                | "{" items "}" "from" contractPath ) ";" ;
items      = item { "," item } [ "," ] ;
item       = pathName [ "as" name ] ;
contract   = [ doc ] { "@" "abi" "(" "kebab" ")" | allow } "contract" name
             [ "implements" implemented { "," implemented } ] "{" { decl } "}" ;
implemented = name | traitPath ;
shared     = [ doc ] ( "struct" name "{" members "}" | alias
                     | [ published ] "const" name [ ":" type ] "=" expr ";"
                     | [ published ] "fn" name "(" [ params ] ")" ":" type block ) ;
alias      = "type" name "=" type ";" ;
decl       = [ doc ] ( { attribute } visibility "fn" name "(" [ params ] ")" ":" type block
                     | { attribute } "const" name [ ":" type ] "=" expr ";"
                     | { attribute } "state" name ":" type "=" expr ";"
                     | { attribute } "map" name ":" "Map" "<" type "," type ">" ";"
                     | "struct" name "{" members "}"
                     | alias
                     | { attribute } "token" name ":"
                       ( "Fungible" [ "<" ( bound | name ) ">" ] | "NonFungible" "<" type ">" ) ";"
                     | "trait" name "{" { [ doc ] "fn" name "(" [ fields ] ")" ":" type ";" } "}" )
           | "clarity" nativeForms
           | { allow } "init" block ;
members    = [ doc ] name ":" type { "," [ doc ] name ":" type } [ "," ] ;
doc        = docLine { docLine } ;
visibility = "public" | "private" | "readonly" ;
attribute  = allow | published ;
params     = [ published ] name ":" type { "," [ published ] name ":" type } [ "," ] ;
published  = "@" "name" "(" string ")" ;
typed      = name ":" type { "," name ":" type } ;
fields     = typed [ "," ] ;
type       = baseType { "?" } ;
baseType   = "int" | "uint" | "bool" | "principal" | name
           | "Buff" "<" bound ">" | "Ascii" "<" bound ">" | "Utf8" "<" bound ">"
           | "List" "<" type "," bound ">" | "Result" "<" type "," type ">"
           | "Trait" "<" name ">" | "{" fields "}" ;
block      = "{" { stmt } [ { allow } ( "return" expr ";" | expr ) ] "}" ;
stmt       = { allow } ( "let" name [ ":" type ] "=" expr ";"
           | place assign expr ";" | "require" "(" expr "," expr [ "," ] ")" ";" | expr ";"
           | check ";" | ifChain [ ";" ] | matching [ ";" ] ) ;
check      = ( "assume" | "assert" ) "(" expr [ "," ] ")" ;  (* in a property *)
allow      = "@" "allow" "(" warning { "," warning } [ "," ] ")" ;
warning    = letter { letter | "-" } | "clarinet" ":" letter { letter | "_" } ;
ifChain    = "if" test block { "else" "if" test block } [ "else" block ] ;
test       = expr | "let" pattern "=" expr ;
pattern    = ( "some" | "ok" | "err" ) "(" name ")" ;
matching   = "match" expr "{" arm "," arm [ "," ] "}" ;
arm        = ( pattern | "none" ) "=>" ( block | "return" expr | "require" "(" expr "," expr [ "," ] ")"
           | check | place assign expr | ifChain | matching | expr ) ;
place      = postfix ;
assign     = "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" ;
expr       = coalesce ;
coalesce   = disj [ "??" [ "return" ] coalesce ] ;
disj       = conj { "||" conj } ;
conj       = equal { "&&" equal } ;
equal      = compare [ ( "==" | "!=" ) compare ] ;
compare    = bitor [ ( "<" | "<=" | ">" | ">=" ) bitor ] ;
bitor      = bitxor { "|" bitxor } ;
bitxor     = bitand { "^" bitand } ;
bitand     = shift { "&" shift } ;
shift      = sum { ( "<<" | ">>" ) sum } ;
sum        = product { ( "+" | "-" ) product } ;
product    = power { ( "*" | "/" | "%" ) power } ;
power      = unary [ "**" power ] ;
unary      = ( "!" | "-" | "~" ) unary | postfix ;
postfix    = primary { "(" [ args ] ")" | "." member | "[" expr "]" | "?" | "!" } ;
member     = name | "map" | ( "ok" | "err" ) (* followed by "(" *) ;
args       = expr { "," expr } [ "," ] ;
primary    = literal | name | "(" expr ")" | root | contractPath
           | "{" name ":" expr { "," name ":" expr } [ "," ] "}"
           | "{" "..." expr "," name ":" expr { "," name ":" expr } [ "," ] "}"
           | "{" name ":" expr { "," name ":" expr } "," "..." expr [ "," ] "}"
           | "[" [ expr { "," expr } [ "," ] ] "]"
           | ifChain | matching
           | "as" "contract" [ "with" allowances ] scopeBody
           | "restrict" "assets" "of" expr [ "with" allowances ] scopeBody
           | "clarity" "::" ( quotedName | name ) | "clarity" "<" type ">" nativeExpr
           | "from_consensus_buff" "<" type ">" "(" expr [ "," ] ")" ;
allowances = allowance { "," allowance } ;
allowance  = name [ "(" [ args ] ")" ] ;
scopeBody  = block ;
root       = "tx" | "contract" | "stx" | "block" | "chain"
           | "secp256k1" | "secp256r1" | "ed25519" | "bitcoin" | "principal" ;
contractPath = "." pathName | principalLiteral "." pathName ;
traitPath    = contractPath "::" pathName ;
pathName     = quotedName | letter { letter | digit | "_" | "-" } ;
```

- A file starts with its imports, then holds a `contract`, or only structs, type aliases, constants and functions (`shared`): a file without `contract` is a module, which other files import and which is not compiled alone. An import after a declaration, `import type`, `use`, `module` and an `implements` among the declarations are refused with the form to write. An import from a double-quoted path, resolved from the folder of the importing file, takes the structs, the type aliases and the constants of that file (any `.luc`, a contract file included), by the names they are declared with, and the functions of a module; never a function of a contract, a variable, a map, a token or a trait. Its items are plain names, each optionally renamed with `as` and a name of the same class. A file without `contract` imports contracts and traits as a contract does, for its functions. An import from a contract path names the contract (`name`, in snake_case, which each use replaces with the contract literal) and the traits it defines (items written as path names, each with `as` and a type name). `implements` in the header names an imported trait alias or a trait path. A name is bound once in a file, and a file or a contract is imported once. `@allow` before an import concerns that import (`unused-import`); before `contract`, the contract and its imports. See [docs/imports.md](docs/imports.md#imports).
- `type Name = T;` (`alias`) declares a type alias, in the body of a contract or at the top level of a file without `contract`: a synonym of `T`, not a new type. Its name is a type name (PascalCase), bound once among the structs, the aliases and the trait aliases of the file. It can be written wherever a type is, and is replaced by `T` at each use: nothing is emitted. An alias that contains itself, directly or through a struct or another alias, an unknown type, and an alias used as a value are refused at their position. A file shares its aliases like its structs; an alias that holds a `Trait<I>` is not shared. `type` is a word of the language only at the start of a declaration; so are `state` and `token`, and `from` only after the items or the name of an import (and in the `use … from` that is refused with the import to write): elsewhere, all four are names, of a field (declared, in a tuple type or literal, read after `.`), a parameter, a binding or a declaration (`found.from`, `private fn advance(_step: uint, state: Walk)`, `public fn pay(token: Trait<Sip010>)`). `Fungible` and `NonFungible` are words only after `token name:`, and type names elsewhere (`import { sip_010_trait as Fungible }`).
- A constant is imported when its value is fixed: literals, `ok`, `err`, `some`, `none`, tuple and list literals, a spread, principals (a contract literal included), operators, field reads and indexing applied to such values, and the names of other constants that are themselves fixed; a context root (`tx`, `block`, `contract`, `chain`, `stx`), a call, a `clarity` block, a branch, an exit or a name between backticks is refused, at the import, with the part that is not fixed. Each importing contract receives `(define-constant NAME value)`, the value copied, before its own declarations: first the constants that the value names, in the order of their dependencies, those not imported by name under their own Clarity name and outside the scope of the source. An integer literal of a copied constant has a `u` suffix, or the constant an annotation (see **Literal inference** in [Typing rules](#typing-rules)); otherwise the import is refused.
- A function of a module, `fn name(…): T { … }` without a visibility, is imported like a constant. Its body names only its parameters and bindings, the constants, structs, type aliases and functions of its module and of the modules that it imports, and the standard library; any other name is unknown there, a name of the importing contract included. A `clarity` block is refused in it, at its position in the module, in each function of a module that a build reads, imported or not. A module imports contracts and traits as a contract does: a call of a contract in its functions, through its import, a literal or a constant that holds one, is the `contract-call?` of that contract written out in each copy, and `Trait<I>` names a trait that the module imports, `unknown trait` otherwise. A build resolves them in the module, at their position there, against its contracts: those of the project by name, the dependencies with their interfaces and the contracts that the compiler knows; `lucidc check` of a module takes them with `--dep`. A contract that copies a function that names a trait holds one `use-trait` of that trait, by its contract and its name: under the alias of the contract's own import of it, or else under the alias of the module, out of the scope of the source, a declaration of the contract that takes that alias refused as for a hidden constant. A contract or a trait that no function of the module names is reported by `unused-import`, in the module. Each importing contract receives a `define-private` copy, after the copied constants: the functions imported in the order of the import, each after the functions that it calls, which are copied under their own Clarity name and outside the scope of the source, as are the constants that it reads; a function is copied once per contract, by its file and its name, an imported one under its local name, with `@name` when it is imported under its own name. An imported function never called is copied, and reported by `unused-import`. Each function of a module that a build reads, imported or not, is checked in the module, with those of its constants whose text gives the type: its body against the types that it declares, recursion, and its `@error` list against the errors that it returns; its errors are errors of the build, reported once under the names of the module, and `doc-errors` is a warning of the module, silenced by the `allow` of the manifest only. The copy is checked and linted in the contract as a private function written there, `@allow` before `contract` included; its diagnostics stand in the module, where its text follows the contract's in the source of the contract, and a function of the contract that passes its response on returns its errors. A parameter or a binding of the copy whose Clarity name, or the key of its spelling, a declaration of the contract takes is published as that name followed by `-N`, `N` the least number from 1 that leaves it free, in the copy only. `@allow` is written in a module before an import only.
- An ordinary name follows `[A-Za-z_][A-Za-z_0-9]*`. Reserved words and syntactic constructors are recognised before ordinary names. An ordinary name is a Lucid name, and the Clarity name emitted is its kebab-case conversion: `fn get_balance(who: principal)` publishes `get-balance`. The form of a name depends on its class (constant, type name, other name in snake_case), a reference repeats the declared spelling, and `@name("…")` (`published`) sets another published name; a name between backticks (`quotedName`) designates a name that has no Lucid spelling, and declares only a field. The section [Naming](#naming-lucid-names-and-clarity-names) below gives the complete rules. The `contract Token` declaration is a source envelope. The deployment identifier belongs to the manifest; failing that, it is the label, in PascalCase, converted (`contract ClarityCoin` deploys as `clarity-coin`). The `@abi(kebab)` directive is accepted and has no effect.
- In a contract or trait path (`pathName`), a name is read with its hyphens, as in Clarity: `.clarity-coin`, `.BNS-V2`, `'SP3FB….sip-010-trait-ft-standard::sip-010-trait`. Reading stops at the first character that is neither a letter, a digit, `_` nor `-`. After the `.` of a field access or a method call, the name stays an ordinary name.
- Integer literals are decimal. The `u` suffix denotes `uint`. Without a suffix, the literal is an `int`, except where its context requires a `uint` ([Typing rules](#typing-rules), literal inference). An underscore is allowed only between two digits. For the bound of a type, `bound` is a decimal natural number without a suffix. Values are checked against the 128-bit range of their type, including the signed lower bound. Conversions between integers are explicit.
- The other literals of the core are `true`, `false`, `none`, Clarity buffers `0x…` in hexadecimal pairs, ASCII strings `"…"`, UTF-8 strings `u"…"` and Clarity principals prefixed by an apostrophe. Escape rules and limits are those of the target. An address followed by `.name` forms a contract principal. In a sequence of nested types, each `>` closes one generic; `>>` closes two and `>>=` one before `>=` (`Result<uint, Buff<2>>`, `let d: Result<uint, Result<uint, uint>>= r;`). A type appears in an expression only after `from_consensus_buff<` or `clarity<`, so `>>` is a shift everywhere else.
- Lucid comments start with `//` and run to the end of the line, or start with `/*` and end at the matching `*/`. Block comments nest, as in Rust: a `/*` inside a block comment opens another one, which its own `*/` closes, so a comment can hold code that already contains one. Inside a block comment, `//` and `"` are plain text; a string or a name between backticks holds `/*`, `*/` and `//` as characters. An unterminated block comment is reported at its first `/*`, the outermost one left open; a `*/` outside a comment is refused, unless a `*` or a `/` follows it: `*/*` and `*//` read as `*` followed by a comment. Spaces and line breaks separate tokens. Simple statements and declarations end with `;`. Compound operators are recognised first, including `...`, `+=`, `-=`, `*=`, `/=`, `%=`, `**`, `<<`, `>>`, `&=`, `|=`, `^=`, `<<=` and `>>=`. In a type annotation, juxtaposed optional suffixes build nested optionals.
- A line comment of exactly three slashes, `///`, at the start of its line after spaces, is a doc line (`docLine`): its text is what follows `///`, without one space, up to the end of the line. The doc lines before a declaration form its doc comment (`doc`); blank lines and `//` comments may separate them, and they may also stand among or after the attributes of the declaration. A doc comment documents the contract, a function, a constant, a variable, a map, a token, a struct and each of its fields (`members`), a type alias, a trait and each of its methods. Its text is Markdown: the first paragraph is the summary, `[name]` or ``[`name`]`` links to a name of the file, of its imports or of the parameters of the documented function, or to a member (`Struct.field`, `trait.method`), and the tags `@param name text` and `@error ERR_NAME text` come last, each at the start of a line and up to a blank line or the next tag; `@param` names a parameter in its Lucid spelling, `@error` a constant whose value is `err(…)` or the name of such a constant, and the warning `doc-reference` reports a tag or a link that names nothing. The compiler computes the error constants that each function returns ([The errors a function returns](docs/documentation.md#the-errors-a-function-returns)); once the doc of a function lists one `@error`, `doc-errors` compares the list with them. Elsewhere (before an import, a parameter, a field of a tuple type, a `clarity` block or a statement, at the end of a block, of the contract or of the file, after code on the same line), `///` is an ordinary comment, reported by the warning `unused-doc`. `////`, `//!` and `/** … */` are ordinary comments; `/** … */` before a declaration and `//!` at the top of the file are reported by `doc-tag`. In the mode `none`, the default, a doc comment changes nothing in the produced Clarity; the modes `summary` and `full` (`doc_comments` of the manifest, `--doc-comments`) copy the first paragraph, or every line, of the doc of each declaration that Clarity defines as `;;` lines directly above its definition, the doc of the contract on the first lines, a link as the name it publishes between backticks, `@param name text` as `@param published-name; text`; a character outside printable ASCII, or a line that starts with `#[` or holds `@format-ignore`, in a line so published is an error. See [Documenting a contract](docs/documentation.md).
- `nativeForms` contains, between braces, a sequence of top-level forms **read by the Clarity parser**. `nativeExpr` contains, between braces, exactly one Clarity expression. Strings, Clarity `;;` comments and tuples in these blocks must be recognised before the closing of the host block. Text interpolation between the two languages would introduce ambiguities and is excluded.
- `return e;` always exits the enclosing function. A block occupies one of three positions. It is **terminal** when its value is the result of the function: the body, a branch of an `if` or a `match` that is itself the value of a terminal block, the block of a guard. It is a **statement** block when its value is ignored: a branch of an `if`, an `if let` or a `match` used as a statement. It is a **value** block when its value is read: a branch of an `if` or a `match` whose value goes to a `let`, an assignment, an argument, an operand, a condition, and the body of an asset block (`scopeBody`). Any statement (`stmt`) can be written in any block. `return e;` can end a terminal block or a statement block; at the end of a value block, the compiler rejects it, pointing at the keyword and naming what reads the value, because Clarity has no "never" value. The form `x ?? return e` is not subject to this rule.
- `ifChain` and `matching` have two uses, decided by the way their branches end. *Value*: each branch ends with a value, or with `return` if the construct is terminal, and `else` is mandatory. *Statement*: each branch is a statement block (its last statement followed by `;`, or empty) or ends with `return`; `else` is optional, and so is a `;` after it. A branch that ends with `return` suits both; mixing a value branch and a statement branch is an error. An `if` or a `match` in expression position (argument, operand, value of a `let`…) is a value; at the head of a statement, it is a statement if its branches are, an expression otherwise. In a `match` used as a statement, a branch can be a single statement: `require(c, e)`, an assignment, `return e`, a statement `if` or `match`, or an expression whose value is ignored. A `match` whose branches are values, used as a statement, is followed by `;`. An `else if` chain has at most 64 conditions.
- `if let some(v) = x`, `if let ok(v) = r` and `if let err(e) = r` (`test`) open an optional or a response, evaluated once; `v` is bound only in the first block. `else`, `else if` and `else if let` may follow, as a statement or as a value. The other side of a response receives a fresh name, which the source does not write.
- A statement whose branches all end with `return` ends its block: a statement that follows it is rejected ("unreachable statement"), and it can end the body of a function, which then has no final value. Otherwise the body of a function ends with a value or with `return e;`.
- `x ?? return e` exits the enclosing function with `e` when `x` is `none` or `err(…)`. It is the only exit form allowed in any expression position, including a non-terminal block, because it lowers to `unwrap!`, or to `asserts!` for an exit value that is not inert (**Inert exit value** in [section 5](#5-ast-and-translation)), both of which exit the function from any position. `e` extends to the end of the expression, `??` being the lowest-precedence operator, right-associative. The form is rejected outside a function and `init`, where it stops the deployment. Without `return`, `??` keeps its meaning of a fallback value.
- `init { … }` holds the code that the contract runs once, at its deployment. `init` is a word of the language only at the start of a declaration of a contract, before `{`: everywhere else it is a name, of a function (`public fn init()`, which `init()` calls, from `init` too), a parameter, a binding or a field, and `RESERVED` does not hold it. A contract has at most one; a second is refused at its keyword with the line of the first, `init(` with ``Clarity gives the deployment no arguments: `init { … }` takes none``, any other token after it with ``expected `{` ``, and `init` in a file without `contract`, which is not deployed. Its block is a statement block, which any statement of a function may stand in; `tx.sender` and `contract.caller` are the deployer, and it writes (it is not `readonly`). It has no result. Its exits stop the deployment: `require(c, e)`, `x?` on a `Result` or an optional, `x ?? return e` and `x!`, with an exit value of any type, since no declared result admits it; the contract is then not created, and nothing that `init` did remains. `return` is refused anywhere in it, at the keyword (`` `init` has no result, and `return` cannot leave it ``), and so is a final value, ``the block of `init` has no value``, with what handles a `Result`. A statement whose value is a `Result` is refused as in a function: `let _ = e;` ignores it. `@allow(…)` before it covers its block, as before a function; `@name` is refused there, and a `///` comment before it is reported by `unused-doc`, as before a `clarity` block. The checks that walk function bodies walk it: a private function called there is used, and `unused-binding`, `unchecked-insert`, `unchecked-responses`, `sender-in-as-contract`, `all-assets-unsafe` and `unwrap-panic` apply; `unchecked-sender`, of public functions, and `doc-errors` do not. Its translation is in [section 5](#5-ast-and-translation).
- A test file, `test C { … }`, holds properties and invariants of the contract `C` ([Properties and invariants](docs/properties.md)). The manifest attaches it to `C` by the field `tests` of its entry; `C` must be the label of that contract, the file holds nothing else, no import and no attribute before `test`, and a contract file is no test file, nor is a test file compiled alone. `test`, `property`, `invariant`, `assume`, `assert` and `called` are words of the language only where the grammar puts them: `test` before a name at the top of a file, `property` and `invariant` at the start of a declaration of a test file, `assume(` and `assert(` at the start of a statement or of a match arm in a property; elsewhere each is a name, and `RESERVED` holds none. A test file declares properties, invariants, private functions and constants, in the scope of `C`: every name of `C` is read there, its private functions, its constants, its `state`, its maps, its tokens and the contracts it imports by name, which the test file names as `C` does; a declaration of the test file takes no Clarity name that `C` or another test file of `C` holds, and `C` reads none of them. A `public` or `readonly` function, a `state`, a map, a token, a type, a trait, a `clarity` block and `init` are refused in a test file, with what it declares. `property p(params) { … }` is a block of statements: a final value is refused (``a property has no value``), and so are `return`, `require` and `?? return`, at their keyword, since a property has no result of its own; its parameters are those of a private function. `assume(c);` and `assert(c);` take a `bool`, and are statements of a property only; called elsewhere, `assume`, `assert` and `called` name no function. In a property, `x?` on a `Result` or an optional fails the case, whatever the type of its error; `x!` aborts it as in a function. `invariant i { … }` takes no parameter and has no declared type: its block, whose value is a `bool`, follows the rules of a `readonly` function. `called(f)`, in an invariant only, takes the name of a public function of `C` and is a `uint`. In a contract that has a test file, a definition published as `context` or `update-context`, a private function published as `test-…`, and a read-only one published as `invariant-…` or `can-test-…`, are refused at their name, in `C`, in its `clarity` blocks and in its test files: Rendezvous reads these names. Its translation is in [section 5](#5-ast-and-translation).
- `tx`, `contract`, `stx`, `block` and `chain` are context roots (`root`); so are `secp256k1`, `secp256r1`, `ed25519` and `bitcoin`, and `principal`, a type everywhere else, before `.construct(…)` and `.of(…)`. Written without backticks in expression position, they never designate an ordinary name and must be followed by a member: `block.height`, `stx.transfer(…)`. A declaration, a parameter or a binding with this name is refused; for a parameter or a published declaration, the message gives `@name`, as for a keyword: `` `tx` is a reserved root of Lucid (tx.sender, tx.sponsor), not a name. To publish `tx`, write @name("tx") before the parameter, which takes a Lucid name: for example `@name("tx") tx_value` ``. A root stays reserved where `state` and `from` are names: `tx` as a name would make `tx.sender` ambiguous. A tuple field can have this name; `@name("block")` publishes it under another Lucid name, and `` `block` `` between backticks designates an ordinary name, for example one from a `clarity` block.
- `block.info(h).p`, `block.tenure_info(h).p` and `block.burn_info(bh).p` read the property `p` of a block at a height (`postfix` reads them; no production is added). The call `block.info(h)` must be followed by a property: alone, even bound by `let` or given as an argument, it is refused, because Clarity reads one property at a time. A property is written in snake_case, as the Clarity name with each `-` written `_`; a field of its tuple can follow (`block.burn_info(bh).pox_addrs.payout`). `from_consensus_buff<T>(b)` decodes the buffer `b` into a `T`: the type is written between angle brackets, and the buffer is the only argument; without `<`, the form is refused with the spelling to write. `from_consensus_buff` and `to_consensus_buff` are functions of the standard library, reserved like the roots: a declaration, a parameter or a binding with one of these names is refused, and `to_consensus_buff` used without a call is refused too (see **Blocks read at a height** and **Consensus encoding** under [Standard library](#standard-library)).
- The `!` suffix forces an optional or a response (`unwrap-panic`). Since compound operators are recognised first, `x!=y` reads `x != y`. The forced value is compared with `x! == y` or `(x!) == y`, and the sequence `!==` is rejected as ambiguous.
- For the same reason, `x??` reads as the operator `??`, never as two propagations. When no default value follows it (`;`, `)`, `,`, `}`, `]`, `?` or the end of the file), the error says so at the operator and gives `(x?)?`: `` `x??` is read as `x ?? …`, the operator `??` without its default value (found `;`); two propagations are written `(x?)?` ``. Reading `x??` as two propagations before such a token would make `x?? - 1` and `x?? -1` mean two different things.
- `[a, b, c]` is a list literal, trailing comma allowed. `[]` is the empty list, whose type comes from the context, like that of `none`. After the name of a map, `[k]` reads it; after any other expression, `[i]` reads an element of a sequence (see **Lists** under [Standard library](#standard-library), and [docs/lists.md](docs/lists.md)).
- Every list that a parenthesis, a bracket or a brace closes can end with a comma: the arguments of a call (`f(a, b,)`), the parameters of a function or of a trait method, `require(c, e,)`, `from_consensus_buff<T>(b,)`, `@allow(a, b,)`, list and tuple literals, struct fields and tuple types, import items, the arguments of an allowance and the arms of a `match`. A list that no bracket closes takes none (`implements A, B` before `{`, the allowances after `with`), nor do the arguments of a type between angle brackets (`Map<K, V>`, `Result<T, E>`, `List<T, N>`), whose number is fixed; an empty item (`f(,)`, `f(a,,)`) is refused. The formatter writes this comma when it breaks a list over several lines.
- The bitwise operators and `**` (`bitor` to `power`) take the precedence of Rust, with the `**` of Solidity and JavaScript, right-associative. A unary operand directly left of `**` without parentheses, a negative literal included, is refused, as JavaScript refuses it: `` `-x ** 2` is ambiguous: write `(-x) ** 2` or `-(x ** 2)` ``. The table of [editors/tree-sitter-lucid/test/precedence.txt](editors/tree-sitter-lucid/test/precedence.txt) gives mixed expressions and their trees, which the parser and the tree-sitter grammar both check.
- `map` is accepted as a method name after a dot (`member`): `xs.map(f)`. It stays reserved everywhere else. So are `ok` and `err` when `(` follows them, the methods `r.ok()` and `r.err()` of a `Result`; `t.ok` without parentheses is refused, and a field named `ok` is read `` t.`ok` ``. In `xs.map(f, …)`, `xs.filter(f)` and `xs.fold(f, initial)`, the argument `f` is not an evaluated expression: it is the name of a function of the contract, or `clarity::name` for a native function. In `xs.as_max_len(n)`, `n` is an integer literal. An arrow `=>` in an argument list, and a statement that starts with `for` or `while` followed by a name or a parenthesis, are refused with a dedicated message: Lucid has neither anonymous functions nor loops; `for` and `while` remain ordinary names.
- An assignment has a target (`place`) read as an expression, which the compiler classifies: a `state` variable (declared in Lucid or in a `clarity` block) accepts `=` and, if it is of type `int` or `uint`, `+=`, `-=`, `*=`, `/=` and `%=`, and `&=`, `|=`, `^=`, `<<=` and `>>=`, whose shift amount is a `uint`; an entry `m[k]` of a declared map (in Lucid or in a `clarity` block) accepts `=` only. Any other target is refused with a message that gives the rewrite: a parameter or a binding is immutable, a constant is fixed at deployment, a list element is replaced with `xs = xs.replace_at(i, v) ?? return e;`, a field with a spread (`s = { ...s, f: x };`, or `let e = m[k] ?? return …; m[k] = { ...e, f: x };` for a map entry), and `m[k] op= e` with `m[k] = (m[k] ?? 0) op e;`. An assignment is refused in a `readonly` function.
- `{ ...base, field: value, … }` completes the tuple `base`: a single spread, at the head, followed by at least one field; `{ ...b }` is refused (`` `{ ...b }` changes nothing: write `b` ``). The spread may also come last, after at least one field: `{ field: value, …, ...base }` is the fields written, which those of `base` replace or complete, `(merge { field: value } base)`. In both forms the parts are evaluated in the order written and the later one wins, as in `merge`. A spread between fields is refused, with the nested form that says the same in the order written (`` a spread is written first or last in a tuple, not between fields. Read in order, each part replacing the fields before it, this tuple is `{ ...{ x: 1, ...a }, y: 2 }` ``), and so is a second spread, which `clarity::merge(a, b)` writes.
- `{` followed by a name and `:`, or by `...`, starts a tuple wherever an expression may start, the value of a `match` arm after `=>` included: `none => { sats: 0, ustx: 0 }`, `err(_e) => { ...walk, error: CHECK_MALFORMED }`. No statement starts with `name:` or `...` (Lucid has no labels, and a statement starts with a keyword or an expression), so the two tokens after the brace decide; after `=>`, a brace followed by anything else opens a block. A tuple as the only content of a block is written in its own braces, `if c { { ...found, index: i } } else { found }`. Where a block is required (the body of a function, a branch of `if` or `else`, the body of an asset block), a brace followed by a tuple's start is refused with what to write: `` a block opens here, not a tuple: `sats:` starts no statement. A tuple that is the value of the block is written inside it, `{ { sats: … } }`; a binding is written `let sats = …;` ``. The kind of a token is its type: `Fungible`, `Fungible<cap>` or `NonFungible<T>`. The supply cap, a maximum as every number between angle brackets, is a decimal natural number without a suffix, of the range of a `uint`, or the name of a constant of type `uint`: a `const` of the contract, an imported constant or a `define-constant` of a `clarity` block. Another expression is refused at its position with `` declare another expression as a constant ``, and so are a name that is not a constant, `= e` (the supply cap is not an initial supply), a type after `Fungible` and a cap after the type of `NonFungible`. `fungible` and `nonfungible` are names: a declaration that starts with one of them is refused at it with the declaration to write, `` a token is declared with `token`, its kind as its type: write `token gold: Fungible<1_000_000>` ``.
- `as contract` and `restrict assets` open an asset block (`as-contract?`, `restrict-assets?`, Clarity 4 and later). The words `as`, `contract`, `restrict`, `assets`, `of` and `with` are recognised only in this sequence: `as` and `restrict` alone remain ordinary names. An allowance (`allowance`) is one of the names `stx`, `ft`, `nft`, `staking`, `stacking`, `pox` and `all_assets_unsafe`, spelled exactly so; it is not an expression and is allowed only after `with`. The body (`scopeBody`) is an ordinary block whose final value is optional: without one, the body is `true`. It is a value block: `return` cannot end it; a guard, `require`, `x?` and `x ?? return e` keep their meaning there. The block is an expression of type `Result<T, uint>`, `T` the value of the body, a response included: used as a statement, it must be followed by `?` or bound by `let`. The section [Asset outflows](#asset-outflows) gives the semantics.
- Calls are resolved statically. A syntactically callable form must designate a function, an asset method, a map method, a context function, a value method, a contract or an allowed intrinsic. A variable that holds an ordinary value is not a function. Call cycles, illegal bounds and incompatible traits produce a diagnostic.

### Naming: Lucid names and Clarity names

Clarity names things in kebab-case, with characters that a language with infix operators cannot read in an identifier. A Lucid source therefore uses Lucid names, in snake_case, and the compiler emits the corresponding Clarity name, each `_` turned into `-`. The rule applies to all contracts, without a directive. A name is written one way only.

**Classes.** Three classes of names are distinguished by their form and their position.

| Class | Positions | Form | Clarity name |
|---|---|---|---|
| Constant | `const` | `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*` | The spelling (convention of Clarity and Clarinet) |
| Type name | `struct`, `type` alias, trait alias and struct or type alias imported under `as`, `contract` label | `[A-Z][A-Za-z0-9]*` (PascalCase); for the `contract` label, without two capitals in a row | Not emitted for a struct; the spelling for a trait alias; for the `contract` label, the default deployment name (below) |
| Other name | Function, parameter, `state`, `map`, `token`, field, `let`, `match` and `if let` binder, `trait` and its methods, contract imported by name | `[a-z][a-z0-9]*(_[a-z0-9]+)*` (snake_case): lowercase letters, digits and single `_` between two words; a leading `_` marks an ignored binding | The conversion; nothing for an imported contract, whose uses are its literal |

A name outside the form of its position is rejected at its position, with the spelling to use (`` `getNFTById`: capital letter in a name. Names are written in snake_case: write `get_nft_by_id` (→ get-nft-by-id); for another published name, @name("…") ``, `` constant `max_supply` is written MAX_SUPPLY: it is published as written (Clarity/Clarinet convention) ``, `` `TOTAL`: all capitals are reserved for constants; write `total` ``, `` contract `vault` is written in PascalCase: `Vault` (deployed as `vault` without --contract-name) ``). A reserved word of the language in name position is rejected too (`` `principal` is a Lucid keyword, not a name ``, followed by how to publish that name with `@name`). A trait alias is not converted: the alias `Reader` and a parameter `reader` coexist; the default linter of Clarinet would flag it (`case_trait`), a lint that the Clarinet project of a build disables (**Lints of Clarinet** in [Warnings](#warnings)); no effect on the ABI.

**Conversion.** For an other name: a leading `_`, which marks a binding ignored on purpose, is removed and appended at the end; every other `_` becomes a hyphen. Nothing else: a digit stays where it is written, an acronym is a word in lowercase, a one-letter word is a word like any other.

| Lucid name | Clarity name |
|---|---|
| `get_balance` | `get-balance` |
| `last_id` | `last-id` |
| `to_print` | `to-print` |
| `get_uri`, `token_id`, `get_nft_by_id` | `get-uri`, `token-id`, `get-nft-by-id` |
| `sip010_trait` | `sip010-trait` |
| `sip_010_trait`, `get_pool_v_1_2`, `get_x_coordinate` | `sip-010-trait`, `get-pool-v-1-2`, `get-x-coordinate` |
| `v2_pool`, `pool_v2` | `v2-pool`, `pool-v2` |
| `sha256_hash`, `to_uint128`, `amount1`, `x2y` | `sha256-hash`, `to-uint128`, `amount1`, `x2y` |
| `_total_due`, `_memo` | `total-due_`, `memo_` |
| `ERR_NOT_FOUND` (constant) | `ERR_NOT_FOUND` |

**`contract` label.** Without `--contract-name` or a manifest, a contract compiled alone deploys under its converted label: a hyphen before each capital that is not the first letter, then all letters in lowercase (`ClarityCoin` → `clarity-coin`, `Sip010Token` → `sip010-token`). Two capitals in a row would make this conversion ambiguous: they are rejected (`NFTMarket` → write `NftMarket`).

**Inverse.** Every Clarity name `[a-z][a-z0-9]*(-[a-z0-9]+)*`, followed or not by a `_`, has one Lucid spelling and only one: each `-` becomes `_`, and a trailing `_` becomes a leading `_`. A constant is its own spelling, as a field too (a field in the form of a constant, `L`, `MASK`, is published as written). Any other name (`getRawValue`, `ERR-AUTH`, `a_sum`, `sha512/256`) has no Lucid spelling as a declared or a local name; a name of another contract has one more rule (*External references*). Between valid Lucid names and lowercase kebab Clarity names, the conversion is a bijection, character for character.

**Capitals.** A spelling that changes the published name or makes it ambiguous is rejected: the form of a class, a reference that does not repeat the declared spelling, the standard library outside snake_case, and any capital in an other name that the contract declares or binds, which the conversion cannot write; a name of another contract keeps its capitals (*External references*). There is no style warning. The diagnostic gives the snake_case spelling of the words of the name, split at camelCase humps and at runs of capitals (`getBalance` → `get_balance`, `getNFTById` → `get_nft_by_id`, `tokenURI` → `token_uri`). A reference that starts with a lowercase letter and contains a capital (`lastId`) is rejected likewise; a reference that starts with a capital without being a constant or a declared type (`Timelock`) is not declared, and the diagnostic names the close declaration. After `clarity::`, the primitive is written as in the Clarity documentation, each `-` turned into `_` (`` `clarity::bitAnd`: capital letter in a name. A primitive is written as in Clarity, each `-` turned into `_`: write `clarity::bit_and` ``).

**Internal references.** A reference repeats exactly the spelling of its declaration: a Lucid name designates the binding in scope, then the definition of the contract that declares it, and no other. `lastId` for `state last_id`, `TOTAL` for `state total`, `entry.ownerId` for a field `owner_id` declared in Lucid are rejected: `` `TOTAL` is not declared; close name: state variable `total` (line 3); write `total` ``. The comparison without case or separators serves only the suggestion. A name that names nothing gets the one declaration close to it, when there is one (the same but for case and separators, or at two edits at most, a third of a longer name), and none when two are as close: `` unknown value `totl`; close name: state variable `total` (line 2) ``. A definition from a `clarity` block, which has no Lucid spelling, is designated by the spelling whose conversion is its name.

**Standard library.** Members of the roots (`block.burn_height`), value methods (`index_of`, `as_max_len`), asset and map methods (`balance_of`, `total_supply`, `owner_of`, `mint`, `transfer`, `burn`, `set`, `insert`, `delete`), allowances (`all_assets_unsafe`) and qualified natives (`clarity::bit_and`) have a single spelling, in snake_case. `balanceOf` is rejected: `` `coin.balanceOf`: write `coin.balance_of` (the standard library is written one way only, in snake_case) ``.

**Backticks.** `` `name` `` designates a name that has no Lucid spelling, or whose spelling would be a word of the language or a root: an actual name of a dependency or of a `clarity` block, a primitive after `clarity::` (`` clarity::`sha512/256` ``), a field of a Clarity tuple (`` x.`Raw_Field` ``). A name that has a Lucid spelling is written without them (`` `last-id` `` and `` clarity::`bit-and` `` are rejected); after `clarity::`, a word of the language is also read as a name (`clarity::ok`). Backticks declare a name only on a struct or tuple field, where they stand for `@name`: a field whose Clarity name the conversion cannot give is declared between backticks, `` { `Raw_Field`: uint } ``. A field in capitals has a spelling, its name, as a constant has: `{ MASK: uint }` declares it and `x.MASK` reads it, from a declaration or from a Clarity type (a dependency, its interface, a `clarity` block); `` `MASK` `` is refused with `MASK` to write, and `` `low` `` with `low`. Before `(`, a member is a function or a method of another contract, spelled as it publishes it (*External references*): `` .oracle.`getRaw`() `` is refused with `getRaw` to write.

**Ignored bindings.** A `let`, a `match` or `if let` binder and a parameter of a function can start with `_`: the binding is ignored on purpose, and published under the converted name followed by `_` (`_memo` → `memo_`), distinct from `memo`. It is not read (`` `_memo` is marked ignored: remove the `_` from its declaration (line 2) to read it ``). This includes a parameter of a `public` or `readonly` function: its published name is the one the ABI shows, `memo_`, the inverse of the conversion as everywhere else (`public fn transfer(_amount: uint, …)` publishes `(amount_ uint)`). `_` alone binds nothing, is not read, and receives a reserved name `lucid-unused-N` in the Clarity produced.

**Published name.** `@name("…")` before a published declaration (`fn`, `state`, `map`, `token`, `const`) or before a function parameter sets the Clarity name. The string is a Clarity identifier `[a-zA-Z][a-zA-Z0-9_!?+<>=/*-]*` of at most 128 bytes, which is neither a native function nor a keyword and which differs from the conversion of the Lucid name. References use the Lucid name; the Clarity produced uses the published name everywhere, including in the token name of an allowance (`nft(megapont_ape_club, [id])` emits `(with-nft current-contract "Megapont-Ape-Club" (list id))`). `@name` combines with `@allow`; it is rejected before `contract`, before another declaration, on a field and on a parameter of a `trait` method.

**External references.** The compiler knows the actual names of the contracts of the project and of the dependencies (`contracts` and `dependencies` of the manifest, `--dep`): public and read-only functions, traits and trait methods, read from the Lucid and Clarity sources. A Lucid spelling R designates the actual name N if and only if the conversion of R is N, capitals kept: nothing is published there, and a spelling that names nothing is refused, so a name of another contract is written as it is published, each `-` written `_` (`getRawValue`, `.zvstBTC`, `Wrapped_Bitcoin` for `Wrapped-Bitcoin`, `PRICE`); a path name written with its hyphens is the actual name itself; so is a name between backticks, which only a name without such a spelling takes (`` `a_sum` ``, `` `slice?` ``, a word of the language).

| Reference | Set of actual names |
|---|---|
| `.name`, `'ADDRESS.name`, in an expression or an import | Contracts known at this address (the deployer for `.name`) |
| A trait imported from a contract, `contract::trait` in `implements` | Traits defined by the contract |
| `.contract.method(…)`, `name.method(…)` for a contract imported by name | Public and read-only functions of the contract |
| `p.method(…)` where `p` is a `Trait<I>` parameter | Methods of the trait `I` |

`.clarity_coin` designates `.clarity-coin`; `sip_010_trait` designates `sip-010-trait`, `sip010_trait` does not; the actual name `getRawValue` is written `getRawValue`. Without a match, the name is rejected at its position with the closest actual name and its spelling (`` `get_asset_prise` becomes `get-asset-prise`, absent from the public and readonly functions of `.legacy-oracle`; close actual name: get-asset-price; write `get_asset_price` ``, `` `getAssetPrice` is absent from the public and readonly functions of `.legacy-oracle`; close actual name: get-asset-price; write `get_asset_price` ``). A method of a `trait` of the contract, declared in Lucid, repeats its spelling. A field of a Clarity type is read under the spelling whose conversion is its name, as written in capitals, between backticks when none gives it (`` x.`Raw_Field` ``, `x.L`).

A name whose reference set is not known at compile time receives the conversion, or stays as it is if written with hyphens, and Clarinet checks the result: a published contract not declared as a dependency (and its traits and methods), a contract principal used as a value, a trait imported in a `clarity` block, an unreadable dependency. A contract of the same deployer that is called, imported by name, or whose trait is imported, must be known: its absence is an error. A contract principal from which a known contract differs only by case or separators (`.bns_v2` against `.BNS-V2`) is rejected.

**Collisions.** Clarity places functions, variables, maps, tokens, constants, traits, parameters and bindings in a single namespace per contract and allows no shadowing. Some violations are detected by the VM only when the function runs. The compiler refuses them all before calling Clarinet, at the position of the name, on the published name as well as on the conversion of the Lucid name of a declaration renamed by `@name`. Two distinct snake_case spellings never give the same name: a collision comes from a repeated name, from `@name` or from a `clarity` block.

| Collision | Diagnostic |
|---|---|
| Two definitions of the contract with the same Clarity name | `` `balance` (line 2) and `get_balance` give the same Clarity name `get-balance`; rename one of the two declarations ``; a repeated name: `` duplicate contract name `get_balance`: the function `get_balance` (line 2) already has it; rename the state variable `` |
| Name published by `@name` already taken | `` @name("total"): `total` is already the name of the state variable `total` (line 2) `` |
| Two fields or two parameters | `` duplicate field or parameter `last_id` ``; with `@name`: `` duplicate field or parameter: `a` and `b` give the same Clarity name `b`; rename one of them `` |
| Two methods of a `trait` | `` duplicate method `get_it` `` |
| Two bindings visible at the same point | `` duplicate binding `a_b` `` |
| Binding or parameter with the name of a definition of the contract | `` the binding `total` takes the Clarity name `total`, already held by the state variable `total` (line 2). Clarity forbids shadowing a definition of the contract: rename the binding `` |
| Name of a Clarity native function or keyword | `` `is_ok` becomes `is-ok`, a name reserved by Clarity (native function): the deployment would fail; rename the declaration ``; for a common name, a suggestion: `len` → `length`, `list` → `items`, `get` → `value`; for a public or readonly function named as a primitive that an earlier version left free, `` …; a public or readonly function takes it only to implement the method of that name of a trait defined in Clarity 1, which the contract implements `` |
| Call, in the contract, of a function that takes the name of a native function to implement a trait (below) | `` `stx_account` is published as `stx-account`, the name of a native function of Clarity: in this contract, `(stx-account …)` applies the native, so the function is not called here; other contracts call it, through its trait or by its name `` |
| Native name published by `@name` | `` @name("len"): `len` is a name reserved by Clarity (native function), which no definition can take: the deployment would fail, and @name cannot help. Choose another published name `` |
| Name that Clarity reads as a uint literal, `u` and a digit: a definition, a parameter, a binding, a field, a trait or a method, by its published name | `` `u2_share` becomes `u2-share`, which is read by Clarity as a uint literal, `u` and a digit: the deployment would fail; rename the binding, for example `u_2_share` ``; by `@name`, `` @name("u2-share"): Clarity reads `u2-share` as a uint literal, `u` and a digit: no Clarity name starts so ``; a contract so named, which a deployment name may be, in a reference: `` the contract `u1-token` cannot be named in Clarity: Clarity reads `.u1-token` as `.` and a uint literal, `u` and a digit, and the deployment would fail `` |
| Name of a context root | `` `block` is a reserved root of Lucid (block.height, block.time, block.burn_height, block.tenure_height, block.info(height).property, block.tenure_info(height).property, block.burn_info(burn_height).property); rename the binding ``; for a parameter or a published declaration, `` …, not a name. To publish `block`, write @name("block") before the parameter, which takes a Lucid name: for example `@name("block") block_value` `` |
| Name of a function of the standard library | `` `to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`); rename the binding ``; for a parameter or a published declaration, the `@name` that publishes it, as for a root |

The reserved names are the `function` and `keyword` entries of `primitives.json`, all versions together. The check applies to every definition and every binding, including a constant or a name published by `@name`. Fields escape it: they live in their tuple.

One exception, Clarity 7's (stacks-core 4.1.0, `TraitChecker`, `is_shadowable_reserved`): a public or readonly function may take a name that Clarity 7 reserves and an earlier version left free, `stx-account` or `stacks-block-height` for instance, to implement the method of that name of a trait that the contract implements, defined in a version that left it free. That version is the one of the trait's contract: the `clarity_version` of the `.json` beside a dependency, or of the interface of a contract that the compiler knows; a contract of the project, or a dependency without one, is of the target's version, and unlocks nothing. In the contract, Clarity applies a native function in place of the function by that name, so a call to it, or its name given to `map`, `filter` or `fold`, is refused; a keyword's name applied calls the function, which the compiler lets through.

## 4. Types, identities and effects

| Lucid type | Clarity representation | Rule |
|---|---|---|
| `int`, `uint`, `bool`, `principal` | Same name | Arithmetic operations on integers of the same sign |
| `Buff<N>`, `Ascii<N>`, `Utf8<N>` | `(buff N)`, `(string-ascii N)`, `(string-utf8 N)` | Explicit bound, measured according to the Clarity type |
| `List<T, N>` | `(list N T)` | N is an upper bound |
| `T?` | `(optional T)` | `some(x)` and `none` |
| `Result<T,E>` | `(response T E)` | `ok(x)` and `err(e)` |
| `struct` and brace types | Tuple with named fields | Structural expansion and field checks at the chosen epoch. Fields are emitted in kebab-case. |
| `type A = T;`, then `A` | The Clarity of `T` | A synonym: `A` is replaced by `T` at each use, and nothing is emitted for it. A diagnostic shows the declared type as written, then the type it stands for: `Memo (Buff<34>?)`. |
| `Trait<I>` | `<I>` | I is a resolved trait alias |

The checker must distinguish the **type of a value** from a **syntactic identity**. The name of a map, of a token or of a function passed to `fold` occupies a special position in the AST. A string that contains this name is another value. A `Map<K,V>` is a storage declaration. It is not used as a parameter type.

A public function returns a `Result`. A `readonly` function can read the state. The whole body, its helpers and its inter-contract calls must satisfy the read-only checker of the epoch; the type checker applies its rule (see **Read-only functions** below). A private body can write when it is called in a context that allows writing. Every intermediate response must be handled according to the rules of Clarity. A runtime error, such as an arithmetic overflow, keeps the behaviour of the VM.

Local names are immutable. `state` introduces persistent storage. `x = e;` requires `x` to be a `state` and gives a write; `x op= e;` means `x = x op e;` on a numeric `state`; `m[k] = v;` writes the entry `k` of the map `m`. No assignment is written in a `readonly` function. A return annotation or a native block annotation is checked against the inferred type, applying Clarity admissibility. Thus `return ok(true);` can satisfy `Result<bool,uint>` with an error branch never taken. The compiler fabricates no value to materialise this branch. These checks are made by the compiler's type checker before Clarinet; the rules are detailed below.

### Typing rules

The compiler applies these rules itself, on the AST, before Clarinet (`src/types.rs`, `src/typer.rs`). They are those of the Clarity checker: the type checker adds none, and refuses a program only if Clarity refuses it. A construct it does not cover receives the unknown type, written `…`, which every rule accepts; Clarinet then decides.

**Types.** `int`, `uint`, `bool`, `principal`, `Buff<N>`, `Ascii<N>`, `Utf8<N>`, `List<T, N>`, `T?`, `Result<T, E>`, tuples, `Trait<I>`. To these is added the undetermined type of Clarity, written `_`: it is the content of `none` (`_?`), the side of a response that is not constructed (`ok(1u)` is a `Result<uint, _>`), the element of `[]` (`List<_, 0>`). A contract literal `.token` is a `principal` that Clarity also accepts for a `Trait<I>`.

**Literals.** `1u` is a `uint`. `1` is an `int`, or a `uint` by inference (below). A string has the length of its text once the escapes are read: `"abc"` is an `Ascii<3>`, `u"a\u{1F600}"` a `Utf8<2>`, `0x00ff` a `Buff<2>`. `[a, b]` is a `List<T, 2>`, `T` being the least common type of `a` and `b`.

**Inference of integer literals.** A non-negative integer literal written without a suffix is a `uint` if the type expected at its position is `uint`, an `int` otherwise. The expected type of an expression comes:

1. from a declaration: parameter of the called function (contract, trait, Lucid contract of the project, Clarity dependency, standard library, token), type of a `state`, annotation of a `const` or a `let`, field of a `struct`, key and value of a map, identifier and supply cap of a token, amount of an allowance, return type for the final value and for each early exit;
2. from the neighbour: the other operand of `+ - * / %`, of `< > <= >=`, of `== !=`, the optional value of `??`, the other elements of a list, the other branch of an `if` or a `match`, when this neighbour is a `uint`;
3. from the uses of a name: a `let` or a `const` without annotation passes on to its value the type expected at each of its uses. A constant imported from another file is the exception: copied into each importing contract, it would take a type from the uses of each one. Its integer literals therefore carry their type, a `u` suffix or the annotation of the constant, which fixes the type of its value and which no use changes; a literal without either is refused at the import.

The expected type goes down through `ok(…)`, `err(…)`, `some(…)`, list and tuple literals, the read `xs[i]` of a list, the branches of an `if` and a `match`, arithmetic operators, `??`, and the names of point 3; it crosses neither a call, nor a parameter, nor a variable, nor a `clarity` block. The function given to `map`, `filter` or `fold` also sets an expected type: that of its parameters for the elements of a list literal and for the initial value; a native function that refuses `int` elements makes the literals of a list literal read as `uint`. An expression is converted only if reading its literals as `uint` is enough to have it admitted; otherwise no literal is touched and the error is that of typing without inference.

Formally: the contract is typed with all its unsuffixed literals read as `int`. At each point where a rule of this chapter refuses an expression because a `uint` is expected where it returns an `int`, the literals that cause it are marked `uint`, and typing resumes with these marks, until none is added. The errors returned are those of the last pass. Consequences: a contract valid without inference keeps all its literals, hence its Clarity; a literal has only one type, and a name used as a `uint` then as an `int` is an error, reported on the `int` use; a negative literal is never a `uint`; a literal between 2^127 and 2^128 - 1 is allowed only where it is read as `uint`; beyond, it is refused when read. Lowering emits `u42` for a literal `42` marked `uint`.

**Admission** (`admits_type`). A declared type `D` admits a value of type `V` when:

| `D` | `V` admitted |
|---|---|
| `int`, `uint`, `bool` | The same type |
| `principal` | `principal`, contract literal; not a `Trait<I>` value, which Clarity refuses there: `contract.of(t)` gives the principal of a `Trait<I>` parameter `t` |
| `Trait<I>` | `Trait<I>`, contract literal (Clarinet checks that it implements the trait); not just any `principal` |
| `Buff<N>`, `Ascii<N>`, `Utf8<N>` | Same kind, length `M ≤ N` |
| `List<T, N>` | `List<U, M>` with `M ≤ N` and `T` admitting `U`; `[]` |
| `T?` | `U?` with `T` admitting `U`; `none` |
| `Result<T, E>` | `Result<U, F>`: `T` admits `U` and `E` admits `F`, an undetermined side being always admitted |
| `{ a: T, … }` | Tuple with the same fields, each type admitting the corresponding field |

Admission applies to an argument against the parameter, to a value against the annotation of a `let` or a `const`, to the initial value and to the assignment of a `state`, to a map key and value, to the identifier of a token, and to everything a function returns against its declared type.

**Least common type** (`least_supertype`). The two branches of an `if` or a `match`, the elements of a list, the two sides of `==` and `!=`, the optional value and the default of `??` must have one. Two equal types join into themselves; `_` yields to the other type; two sequences of the same kind take the greater length; lists, optionals, responses and tuples with the same fields join component by component. Thus `if c { none } else { some(1u) }` is a `uint?`, `if c { ok(1u) } else { err(false) }` a `Result<uint, bool>`. `int` and `uint`, a string and a buffer, an optional and its value have none.

**Functions.** Parameters have exactly their declared type. The type of a function, for its callers and in the interface of the contract, is the least common type of its final value and of each early exit: value of `require(c, e)`, of `x ?? return e`, of a guard `if c { return e; }`, and what `x?` propagates (`none` for an optional, `err(e)` for a response). The declared type must admit each of these values. A public function declares a `Result`.

**Operators.** `+ - * / %`: two `int` or two `uint`, result of the same type. `-x`: `int`. `< > <= >=`: two `int`, two `uint`, two strings of the same kind or two buffers; `bool`. `== !=`: two values that have a common type; `bool`. `&& || !`: `bool`.

**Optionals and responses.** `x ?? d` requires a `T?` whose `T` is determined and returns the common type of `T` and `d`. `x!` and `x ?? return e` return the content of a `T?` or the `ok` value of a `Result<T, E>`; `T` must be determined. `x?` also requires, for a response, that `E` be determined. `match` requires an optional subject for `some` / `none`, a response for `ok` / `err`, all sides determined. `x.field` reads a tuple, or reads through an optional tuple, returning an optional. A statement cannot leave a response unhandled.

**Storage, tokens, context.** `m[k]` is a `V?`. `m.set`, `m.insert` and `m.delete` return a `bool`. `m[k] = v;` requires `K` to admit `k` and `V` to admit `v`; `x op= e;` requires a `state` of type `int` or `uint` whose type admits `e`. `{ ...b, f: x }` requires `b` to be a tuple and has the type Clarity gives to `merge`: the fields of `b`, those that are named being replaced (their type can change) or added; an unsuffixed integer literal there takes the type of the field of `b` it replaces. `{ f: x, ...b }` has the type of `(merge { f: x } b)`: the fields of `b`, with their types, and those written that `b` does not have; a field written that `b` has is replaced, and its literal keeps its own type. Stored in typed storage, a field that the declared type does not have is refused on that field, with the close field. `mint`, `transfer` and `burn` return a `Result<bool, uint>`, `balance_of` and `total_supply` a `uint`, `owner_of` a `principal?`. An `as contract` or `restrict assets` block is a `Result<T, uint>`, `T` being the type of its body; a body whose value is a `Result<A, E>` gives a `Result<Result<A, E>, uint>`, and where such a block, or `?`, `!` or `?? return e` on it, is refused, as a statement that leaves its value or as a value of a type refused where the type it would have if the body propagated its error is admitted, the diagnostic names the end of the body: ``the body of `as contract` ends with a response, which the block gives as its value: to propagate its error, end the body with `stx.transfer(…)?` ``. Context values and functions with a fixed signature take their type from the `typing` field of the registry.

**Sequences.** A sequence is a list, a buffer or a string; its element is `T` for a `List<T, N>`, `Buff<1>`, `Ascii<1>` or `Utf8<1>` otherwise. The rules are those of `check_special_map`, `check_special_filter`, `check_special_fold` and `check_special_as_max_len` (stacks-core 4.1.0).

| Form | Conditions | Type |
|---|---|---|
| `xs.map(f, ys, …)` | `f` has as many parameters as there are sequences; parameter `i` admits the element of sequence `i` | `List<R, n>`: `R` is the type of `f` for its callers, `n` the smallest bound of the sequences |
| `xs.filter(f)` | `f` has one parameter, which admits the element; `f` returns `bool` | The type of `xs` |
| `xs.fold(f, a)` | `f` has two parameters; the first admits the element, the second admits `a` and admits the type `R` that `f` returns | The least common type of `a` and `R` |
| `xs.as_max_len(n)` | `xs` is a sequence; `n` is a literal | The sequence of the same kind with bound `n`, optional |
| `xs[i]` | `xs` is a sequence, `i` a `uint` | The element, optional |
| `xs.slice(a, b)` | `xs` is a sequence, `a` and `b` are `uint` | The type of `xs`, optional |
| `xs.replace_at(i, x)` | `xs` is a sequence, `i` a `uint`, the element admits `x`; on a string or a buffer, `x` is not empty (`0x`, `""`) | The type of `xs`, optional |

A native function (`clarity::name`) is applied with its own rule to the element types, then, for `fold`, to the element and to its own result. The undetermined type `_` is admitted by no parameter: `map`, `filter` and `fold` refuse the literal `[]`, whose element is `_`, whereas a `List<_?, N>` or a `List<List<_, 0>, N>` is fine. When a sequence or the result of `f` is known only by a bound (`clarity` block, dependency), the result is bounded likewise and Clarinet decides. A function that writes, applied from a `readonly` function, is refused: Clarity reads `(map f xs)` as an application of `f` (see **Read-only functions** below).

**Read-only functions.** The rule is that of the read-only checker of stacks-core 4.1.0 (`clarity/src/vm/analysis/read_only_checker/mod.rs`), verified with Clarinet 4.3.0. An expression writes if it applies one of the thirteen primitives that write (`var-set`, `map-set`, `map-insert`, `map-delete`, `ft-mint?`, `nft-mint?`, `ft-transfer?`, `nft-transfer?`, `ft-burn?`, `nft-burn?`, `stx-transfer?`, `stx-transfer-memo?`, `stx-burn?`), whatever the Lucid form that lowers to it; if it calls a function of the contract whose body writes, public or private, transitively; if it gives such a function to `map`, `filter` or `fold`; if it calls another contract through a trait or through a constant (`(contract-call? C f)` with `C` a name is dynamic for the checker, even when `C` is a constant holding a contract literal; the diagnostic gives the import, `import c from .c;`, whose uses are the literal); or if it calls a function of another contract that is not read-only. Branches do not matter: a write in a branch never taken counts. `print`, reads, `as-contract?` and `restrict-assets?` whose body writes nothing, a function of the contract whose body writes nothing (public included), and a read-only function of another contract named by its literal are read-only. The value of a constant, the initial value of a `state` and the supply cap of a token need not be read-only. The type checker records the effects of each function as it checks its body, follows the calls (Clarity has no recursion), and refuses each write of a `readonly` function at its position, with the chain of calls when it is indirect. It reads the Clarity of `clarity` blocks with the same rule; a `contract-call?` written there with a contract literal, and a call of a contract unknown while compiling, are left to Clarinet.

**Recursion.** Clarity has no recursion. Its definition sorter (stacks-core, `clarity/src/vm/ast/definition_sorter/`, at the revision that Clarinet 4.3.0 pins), which orders the definitions of a contract before the type checker reads them, refuses a contract whose definitions depend on each other in a cycle, without a position (`detected interdependent functions (a, b)`). The compiler applies its rule to the Clarity it produces, `clarity` blocks included (`src/recursion.rs`), and refuses each cycle at the call or the reference that closes it, the definitions walked in the order of the contract: `` recursive call `a → b → a` `` when the cycle joins functions, `` circular definition `LIMIT → limit → LIMIT` `` when a constant, a variable, a map, a token or a trait is in it. The rule, for epoch 4.1 and Clarity 7: a definition depends on each definition whose name its form mentions, wherever it stands, but the name it defines, the keys of a tuple (`{ k: v }`, `(tuple (k v))`) and of `get`, the function that `contract-call?` names, the names of `let` bindings and of parameters, and the forms of `define-non-fungible-token`, `use-trait` and `impl-trait`; a name that Clarity 7 reserves (a native function or a keyword) is no dependency where a value stands, nor a native function where one is applied; a function given to `map`, `filter` or `fold` is one, and a type counts as a value. A `let` binding or a parameter named like a definition stops the sorter first, with an error at its place, and no cycle is reported (Lucid refuses such a name itself, except in a `clarity` block). So the sorter reads as references some names that are none for a reader: the property of `block.info(h).time`, `(get-stacks-block-info? time h)`, names a function `time`; the type `uint?`, `(optional uint)`, a function `optional`, and likewise `response`, `buff`, `string-ascii` and `string-utf8`; a binding of `match` in a `clarity` block, a function of its name. A cycle that only such names close is reported at each of them, with what Clarity reads there: `` Clarity reads the property `time` as the function `time` (line 2), and so sees a recursion, `time → time`, which it refuses: rename the function, `block_time` for example ``. The diagnostic is of the stage `types`, silenced with the type checker by `LUCID_TYPER=off`, and the command line, the language server and the playground report it alike (`src/analysis.rs`). The copy that checks the Lucid annotations writes no witness of an annotation whose Clarity type names a definition of the contract, `uint?` in a contract with a function `optional`, or `uint` with one that `@name("uint")` publishes: called where the value is annotated, that witness would close a cycle that the contract does not hold.

**External calls.** A trait method has the signature of its declaration. A function of a Lucid contract of the same project has the inferred type of its body: the called contract is typed before the caller. For a Clarity dependency, the parameters are read from the declaration; the result of a public function is a response with unknown sides, that of a read-only function is unknown, unless the interface of the contract, as Clarinet writes it, is kept beside its source: it gives the result of each function.

**Clarity blocks.** `clarity<T> { … }` has a type that `T` admits: its kind is known, its lengths and undetermined sides are not, and the type checker refuses only what no type admitted by `T` would satisfy. A definition of a `clarity { … }` block is typed by what its declaration writes (types of a variable, a map, a token, parameters of a function).

A type error is returned at the position of the faulty expression, with the expected type and the type found written in Lucid. Name and form errors are returned first. Clarinet then validates the contract produced; a concordance oracle compares, at each run of the suite, the inferred types with the interface Clarinet returns (`tests/oracle.mjs`).

### Warnings

A diagnostic has a severity: error or warning. It is written on the error output in the format of gcc and clang: `file:line:column: error: message`, or `file:line:column: warning[name]: message` for a warning; every diagnostic with a position adds the source line, with what it is about underlined. An error without a position in a source (command line, files, Clarinet) is written `lucidc: error: message`, and its message starts with the path of the file concerned, if there is one; an error of the manifest stands at the key or the value of `lucid.json` that it is about, written as an error of a source. Every diagnostic with a position has a range, a start and an end: what it is about (a name, an expression), or at least the token where it starts; `--message-format json` writes each diagnostic as one JSON object per line on the error output, with its severity, the name of a warning, its code (the name of a warning, or the code of an error that has one: `arity`, `default-fields`, `tuple-fields`, `fold-initial`, `empty-element`, `propagation-always-ok`), the stage of `lucidc` that produced it (`origin`: the command line, the manifest, the syntax, the imports, the lowering, the type checker, the warnings, Clarinet, `--check` or the formatter), its message, its file and its range (lines and columns from 1, the column in characters, and offsets in bytes), and its human rendering ([Diagnostics as JSON](docs/project.md#diagnostics-as-json)). A warning has a stable name and is displayed once the contract has been validated by Clarinet. It never changes the Clarity produced, and stops compilation only with `--deny-warnings` or `"deny_warnings": true` in the manifest (the key `"denyWarnings"` is refused with a message that gives this one). The user guide is [docs/warnings.md](docs/warnings.md).

| Name | Condition |
|---|---|
| `unwrap-panic` | Any expression `x!`. |
| `sender-in-as-contract` | `tx.sender` or `contract.caller` in the body of an `as contract`, at any block depth, including under a nested `restrict assets`. Allowances are evaluated before the sender changes and are not concerned. |
| `all-assets-unsafe` | The `all_assets_unsafe` allowance. |
| `unused-binding` | A `let`, a `match` or `if let` binder that no expression of its scope reads, `clarity` block included, and whose name does not start with `_`. |
| `unused-private` | A `private` function that no function, constant, initial value, `init` or `clarity` block of the contract calls, and that is given to no `map`, `filter` or `fold`. |
| `allocation-id-type` | An allowance `nft(token, ids)` or `nft(contract.self, "name", ids)` on a token declared by the contract, whose identifiers are a list of a type with no common type with that of the token. Clarity accepts identifiers of any type: this is not a type error, and no literal there is inferred `uint`, which would change the Clarity of a program already accepted. |
| `unchecked-responses` | A statement `e;` whose type is a list of responses. |
| `unchecked-insert` | A statement `m.insert(k, v);` on a map of the contract: `map-insert` writes nothing if the key exists, and its result, the only sign of the failure, is ignored. |
| `fold-order` | `xs.fold(f, a)` where the reverse order of the parameters of `f`, a function of the contract, also type-checks, and where its first parameter has an accumulator name (`acc`, `accum`, `accumulator`, `total`, `sum`, `carry`, `memo`, `prev`, `previous`, `prior`, `running`, `agg`) or its second an element name (`x`, `item`, `element`, `elem`, `el`, `entry`, `current`, `cur`), compared without case or leading `_`; or `f` is a native function that is not commutative (`-`, `/`, `mod`, `pow`, `bit-shift-left`, `bit-shift-right`). When only the reverse order type-checks, it is an error, reported once. |
| `unreadable-height` | A block read at a height that Clarity never reads, so that the result is always `none`: `block.info(h)` or `block.tenure_info(h)` where `h` is `block.height`, or `block.height` plus or minus an integer literal whose result is not below `block.height`; `block.burn_info(h)` where `h` is `block.burn_height` plus a positive literal. `h` is the expression itself or a `let` binding bound to such an expression. |
| `height-domain` | A height of another kind than the one the family takes: `block.tenure_height` or `block.burn_height` (alone, or plus or minus an integer literal, directly or through a `let` binding) given to `block.info` or `block.tenure_info`, which take a Stacks block height; `block.height` or `block.tenure_height` given to `block.burn_info`, which takes a Bitcoin block height. A height computed otherwise is not examined. |
| `deep-nesting` | A function whose produced Clarity holds a value nested deeper than the simnet of Clarinet 4.3.0 deploys a function body: more than 41 lists around a name, a number, a bool or `none`, 40 around a buffer or a standard principal, 39 around a string or a contract principal, the `define` at 1 and a tuple `{ … }` counting two. Computed on the Clarity produced, after S1 gives way to the flat form (section 5); silenced by an `@allow` before the function or `contract`. Beyond 132 lists, or 134 levels as the parser of Clarity counts them (a tuple `{ … }` two), the compiler refuses the contract, as Clarity does. |
| `unchecked-sender` | In a public function, `t.transfer(q, s, r)` or `t.burn(q, s)` on a token `t` of the contract (`ft-transfer?`, `nft-transfer?`, `ft-burn?`, `nft-burn?`, which do not check their sender) where `s` is a parameter, a `let` bound to one, or the binder of an `if let` or a `match` on one; or such a parameter given, at a position that reaches a sender that way, to a private function, or as the sequence or initial value of `map`, `filter` or `fold` with one. Unless a guard that dominates the operation names the caller (`tx.sender`, `contract.caller`; a binding of one of them, or of a value computed from them and from no parameter; a call of a function of the contract whose body reads one; all outside `as contract`) and either names the parameter (or a binding of it) or names no parameter at all (a role check; a field of a parameter, a value computed from one and a binding of such a value count as naming a parameter): the condition of `require`, of an `if` around the operation, of a statement `if` one of whose branches returns, the subject of an `if let` or a `match` around it, the operand of `?`, `?? return` or `!` in an earlier statement other than an asset operation. Each operand of a `&&` is a guard of its own. In the operand of `?`, `?? return` or `!`, the caller named only within a call of another contract makes no role check. A guard in the private function covers its sinks; an `@allow(unchecked-sender)` there trusts its callers. |
| `unused-import` | A name imported that the file never uses: a struct or a type alias (no type names it), a constant (the source never reads it), a function of a module (the source never names it), a contract imported by name (the source never reads its name), a trait alias (no type, `implements` or `clarity` block names it). In a file without `contract`, its own structs, type aliases, constants and functions are its uses; reported when a contract imports the file, once per build. |
| `unused-doc` | A doc comment (`///` lines) that documents no declaration: before an import, a parameter, a field of a tuple type, a `clarity` block or a statement, at the end of a block, of the contract or of the file, after code on the same line. Silenced by the `@allow` in force where it stands: a statement, a function, the contract; in a file without `contract`, by the `allow` of the manifest. |
| `doc-tag` | In a doc comment, a line that starts with an `@` tag other than `@param` and `@error` (the message gives the Lucid form of the tags of NatSpec and of the Clarity conventions); `@param` outside the doc of a function or of a trait method, `@error` outside the doc of a function; `:`, `;`, `-` or `\|` after the name of a tag; a paragraph after the tags; a heading `# Errors` (doc of a function), `# Parameters` or `# Arguments` (doc of a function or a method), outside a fenced block of code; `/** … */` before a declaration; `//!` at the top of a file. Silenced like `unused-doc`, the doc of a function by the `@allow` of the function. |
| `doc-reference` | In a doc comment, `@param` without a name, with a name that is not a parameter of the documented function or trait method (in its Lucid spelling), twice, or without text; `@error` without a name, with a name that is not a constant in scope (declared, imported under its local name, or defined by a `clarity` block), a constant whose value is neither `err(…)` nor the name of an error constant, or twice; a link `[name]` or ``[`name`]`` outside a code span, not followed by `(`, `[` or `:` and not after a name or a bracket, that names nothing in scope, or `[A.m]` where `A` is not a struct or a trait or has no member `m`. Silenced like `doc-tag`. |
| `doc-errors` | In the doc of a function that holds at least one `@error`: an error constant that the function returns and that no `@error` names; an `@error` naming an error constant that the function does not return, when every exit of the function is understood. A function returns `C`, a constant whose value is `err(…)` or the name of one, when `C` is the error of a `require`, the exit value of `?? return` or `return`, the value of the body or of a branch or arm of it, at any depth, an asset block included; or when it propagates with `?`, or returns, the response of a function `g` of the contract that returns `C` (a call `g(…)`, or `xs.fold(g, …)`). The errors of native operations and of other contracts are left out. An exit value or a propagated response that is neither a constant, a call of a function of the contract, `ok(…)`, `some(…)`, a native operation nor a value of another type than a response (`err(…)` written in place, a binding, a `clarity` block) makes the set open: then only the constants that the list leaves out are reported. `err(C)`, where `C` is a constant whose value is an integer or the name of such a constant, makes it open too; the reference of the contract (`lucidc doc`) lists `C` among the errors of the function, as an error code with its value. Silenced like `doc-tag`. |
| `unused-allow` | A name of an `@allow(…)` written in the source that silences no warning where it is written; the closest of the `@allow` that name a warning silences it. The `allow` field of the manifest is not concerned. |

```ebnf
attribute = "@" "allow" "(" warning { "," warning } ")" | published ;
warning   = "unwrap-panic" | "sender-in-as-contract" | "all-assets-unsafe"
          | "unused-binding" | "unused-private"
          | "allocation-id-type" | "unchecked-responses"
          | "unchecked-insert" | "fold-order"
          | "unreadable-height" | "height-domain" | "deep-nesting"
          | "unused-import" | "unchecked-sender" | "unused-doc" | "doc-tag"
          | "doc-reference" | "doc-errors" | "unused-allow" | "clarinet:" lint ;
lint      = "at_block" | "error_const" | "noop" | "renamed_builtin"
          | "unnecessary_as_max_len" | "unnecessary_tuple" | "unused_const"
          | "unused_data_var" | "unused_map" | "unused_token" | "unused_trait" ;
```

**Lints of Clarinet.** The Clarinet project that validates a build lints the contracts written in Lucid with the lints above, and disables `panic`, `unused_binding` and `unused_private_fn` (reported by Lucid), `flatten_variadic` (it flags the Clarity of `a + b + c`), `unnecessary_public` (it flags print-only and trait-mandated public functions) and the `case_*` lints (Lucid sets the names). Each lint that Clarinet reports on a Lucid contract is a warning named `clarinet:<lint>`, at the name of the declaration that the message names, otherwise at the Lucid source of the flagged Clarity, which the source map of the generated contract gives: an expression, a tuple type at its braces, the text of a `clarity` block. Its message is said in Lucid terms (Lucid names and operators); a message that Lucid does not know is relayed as Clarinet writes it, with the line, column and text in the generated contract. Not relayed: `unused_const` for an imported constant (`unused-import`), and the message of `noop` that calls `(- x)` without effect (it negates `x`). `@allow(clarinet:<lint>)` stands before `contract` or a declaration that takes `@allow`, and before a statement for a lint placed at an expression; never before an import; `allow` of the manifest accepts the same names; `--deny-warnings` counts the relayed lints; an idle `@allow(clarinet:…)` is `unused-allow`. See [docs/warnings.md](docs/warnings.md#lints-of-clarinet).

One or more `@allow` attributes precede `contract` (scope: the contract and its imports), a function declaration (scope: the function), a `const`, a `state`, a `map` or a `token` of a contract or of a test file (scope: the declaration, its value included), mixed or not with their `@name` ([Naming](#naming-lucid-names-and-clarity-names)), `init` (scope: its block), a statement of a block, `return e;` and the final value included (scope: the statement and its blocks; `allow` in the core grammar), or an import (scope: the import). The closest one silences the warning. Any other place and any other name are errors. `unused-private` is silenced on the reported function. The `"allow": [warning, …]` field of the manifest is equivalent to an `@allow` before each `contract` of the project; `"deny_warnings": true` does not block on a warning allowed this way; an unknown name is a manifest error. A reference that does not repeat the declared spelling is an error. `non-camel-case` is not a warning: a name is written in snake_case and a capital is an error; its name, in `@allow` as in `allow`, is refused with this reason.

**Ignored bindings.** The name of a `let`, of a binder or of a parameter of a function can start with `_`: the value is ignored on purpose, and the binding is published under the converted name followed by `_` (`_memo` → `memo_`). It is not read. `_` alone binds nothing, is not read, and receives a reserved name `lucid-unused-N` in the Clarity produced. A leading `_` is refused for any other declaration and for a field ([Naming](#naming-lucid-names-and-clarity-names)).

## 5. AST and translation

The Rust parser produces nodes that carry their byte offset in the source file. Resolution replaces each name with its identity, its category and its Clarity name (section [Naming](#naming-lucid-names-and-clarity-names)). The generator then builds a Clarity AST, which it serialises to `.clar`. It keeps a mapping from the emitted nodes to the Lucid source in order to report the engine's diagnostics.

```text
Module     = Contract(name, imports, declarations) | Library(imports, declarations)
           | Tests(name, declarations)
Decl       = Const | State | Map | Struct | Alias | FT | NFT | Function
           | Trait | UseTrait | ImplTrait | ContractName | NativeTopLevel | Init(block)
           | Property(name, params, block) | Invariant(name, block)
Stmt       = Let | Store | Require | DiscardChecked | If(test, blocks) | Assume | Assert
Test       = Bool(expr) | Let(pattern, binding, subject)
Tail       = Return(expr) | Value(expr) | Open
Position   = Terminal | Statement | Value
Expr       = Literal | Ref | Tuple | Spread | Field | Index | Unary | Binary
           | Call | Branch | Propagate | Coalesce | Exit | AssetScope | NativeExpr
AssetScope = (owner | contract) + allowances + block
Resolved   = Local | Constant | Storage | MapName | AssetName | Function
           | Contract | TraitValue | Keyword | NativeFunction
TypedExpr  = Expr + type + effects + span
```

In the table, `L(e)` denotes the Clarity subtree of `e`. `v` is a fresh name. The names `x`, `m`, `n`, `a` appear in an identical form in both languages; a snake_case name is emitted in kebab-case. `T` and `E` denote types. The translation preserves the order and multiplicity of evaluations, returns, state reads and writes, and events. The exact cost can vary with the bindings and control forms emitted.

| Lucid form | Translation and conditions |
|---|---|
| `const x = e;` / `state x: T = e;` | `(define-constant x L(e))` / `(define-data-var x L(T) L(e))` |
| Read / assignment of a `state` | `(var-get x)` / `(var-set x L(e))`. The value produced by the assignment is discarded in statement position. |
| `x op= e;` for a numeric `state` | `(var-set x (op (var-get x) L(e)))`, `%` giving `mod`: the Clarity of `x = x op e;`. |
| `m[k] = v;` | `(map-set m L(k) L(v))`: `k` is evaluated before `v`. Statement only; on a `Map<K, V?>`, `m[k] = none;` stores `none` and deletes nothing. |
| `{ ...b, f: x, g: y }` | `(merge L(b) { f: L(x), g: L(y) })`: `b` is evaluated first, then the fields in order. |
| `{ f: x, g: y, ...b }` | `(merge { f: L(x), g: L(y) } L(b))`: the fields in order, then `b`, whose fields win. |
| `map m: Map<K,V>;` | `(define-map m L(K) L(V))` |
| `m[k]` | `(map-get? m L(k))`, of type `V?` even if `V` is already optional |
| `m.set(k,v)`, `m.insert(k,v)`, `m.delete(k)` | `map-set`, `map-insert`, `map-delete`. The boolean result remains available in expression position: `set` always returns true, `insert` returns false and writes nothing if the key exists, `delete` returns false if it does not exist. |
| `token n: Fungible<cap>;` / `token n: Fungible;` / `token n: NonFungible<ID>;` | `(define-fungible-token n L(cap))` / `(define-fungible-token n)` / `(define-non-fungible-token n L(ID))`. The supply cap is not an initial supply: the supply starts at 0, and a mint that would exceed it aborts the transaction. |
| `n.mint(q,to)` / `n.balance_of(p)` for an FT | `(ft-mint? n L(q) L(to))` / `(ft-get-balance n L(p))` |
| `n.burn(q,p)` for an FT / `n.burn(id,p)` for an NFT | `(ft-burn? n L(q) L(p))` / `(nft-burn? n L(id) L(p))`. Response `Result<bool,uint>` with the VM's codes. |
| `as contract with a₁, …, aₙ { s₁; …; v }` | `(as-contract? (L(a₁) … L(aₙ)) L(s₁) … L(v))`. Without `with`, the list is `()`. A body without a final value receives `true`. Type `Result<T,uint>`. See [Asset outflows](#asset-outflows). |
| `restrict assets of o with a₁, …, aₙ { s₁; …; v }` | `(restrict-assets? L(o) (L(a₁) … L(aₙ)) L(s₁) … L(v))`. `o` is evaluated first. |
| An asset block `B` whose body ends with a response `r` | The form `F` of `B` ends with `(some L(r))` in place of `L(r)`, and `B` is `(match F o (ok (unwrap-panic o)) i (err i))`, `o` and `i` fresh, of type `Result<Result<A,E>,uint>`. `B?`, `B!` and `B ?? return e` are `(unwrap-panic (try! F))`, `(unwrap-panic (unwrap-panic F))` and `(unwrap-panic (unwrap! F L(e)))`, or `unwrap-panic` around the lazy form of `?? return` when `e` has an effect. `(unwrap-panic o)` never aborts: the body ends with `(some …)` unless it leaves the function or aborts. |
| Allowances `stx(q)`, `ft(c,n,q)`, `nft(c,n,ids)`, `staking(q)`, `pox`, `all_assets_unsafe` | `(with-stx L(q))`, `(with-ft L(c) L(n) L(q))`, `(with-nft L(c) L(n) L(ids))`, `(with-staking L(q))`, `(with-pox)`, `(with-all-assets-unsafe)`. For a token `t` declared in the contract, `ft(t,q)` and `nft(t,ids)` emit `current-contract` and the Clarity name of `t` as a string. |
| `tx.sender` / `contract.caller` | `tx-sender` / `contract-caller`. The other members of the roots `tx`, `contract`, `stx`, `block`, `chain`, `secp256k1`, `secp256r1`, `ed25519`, `bitcoin` and `principal` are given in [Standard library](#standard-library). |
| `x!` for a `T?` or a `Result<T,E>` | `(unwrap-panic L(x))`. Returns `T` for `some` or `ok`. For `none` or `err`, the VM aborts the transaction: no value is returned and all writes are rolled back. |
| `[a, b]` / `[]` | `(list L(a) L(b))` / `(list)`. Elements are evaluated in order. The type of the empty list is deduced by the target. |
| `x.m(a)` where `x` is a value and `m` a value method | `(f L(x) L(a))`, `f` being the native function associated with `m`. `x` is evaluated first. Any other method on a value is rejected. |
| `require(c,e);` | `(asserts! L(c) L(e))`. `e` is the exit value, passed as is: an error constant `const E = err(100u);` or `err(…)`. It is evaluated only on failure, and the enclosing function returns it. Its type must be compatible with the declared return, response or not. |
| `x ?? return e` for a `T?` or a `Result<T,E>` | `(unwrap! L(x) L(e))` if `e` is inert, otherwise `(let ((v L(x))) (asserts! (is-some v) L(e)) (unwrap-panic v))`, with `is-ok` for a `Result`. Returns `T` for `some` or `ok`. For `none` or `err`, evaluates `e` and exits the enclosing function with this value; `e` is evaluated only in this case. The error carried by `x` is not propagated. Accepted in any expression position inside a function or `init`. See **Inert exit value** below the table. |
| `r?` for a `Result<T,E>` | `(try! L(r))`. Returns `T` on success, propagates the error otherwise. |
| `o?` for a `T?` | `(try! L(o))`. The early exit is `none`. A function that must return a `Result` and does not convert this absence fails type checking. |
| `o ?? d` | `(default-to L(d) L(o))` if `d` is inert, otherwise `(match L(o) v v L(d))`. Evaluates `o` once. `default-to` is a function, which evaluates `d` first and even for `some`: only an inert `d`, whose evaluation cannot be observed, takes it (see **Inert exit value** below the table); any other is evaluated only for `none`, in the branch of the `match`. |
| `if c { a } else { b }` | `(if L(c) L(a) L(b))`. The join type and the allowed effects are checked by the target. Of type `bool`, `if c { a } else { false }` is `(and L(c) L(a))` and `if c { true } else { b }` is `(or L(c) L(b))`: they evaluate `c`, then the other branch only when the `if` would, and give the same value, at a lower cost than `if`. `if c { true } else { false }` is `L(c)`; an `if` whose branch kept would be `true` or `false` stays, as `(and c true)` or `(or c true)` is an operand that Clarinet flags. A condition `x && y` gives `(and L(x) L(y) L(a))`, `x \|\| y` gives `(or L(x) L(y) L(b))` (rule C). |
| `if c { a } else if d { b } else { e }` | `(if L(c) L(a) (if L(d) L(b) L(e)))`. The final `else` is mandatory for a value. |
| Statement `if c { i; }` | `(and L(c) (begin L(i) true))`. The boolean closes each statement block. `(and L(c) B)` evaluates `c`, then `B` only when `c` holds, as `(if L(c) B true)` does, at a lower cost; it gives `false` where the `if` gives `true`, and the value of the statement is never read. `if c { } else { i; }` is `(or L(c) (begin L(i) true))`. An empty block on both sides keeps `(if L(c) true true)`. With `else if` and `else`, the `if`s nest and each statement block ends with `true`; an `else if` without `else` is an `and`: `(if L(c) A (and L(d) B))`. A condition `x && y` gives its operands to the `and` (rule C): `if x && y { i; }` is `(and L(x) L(y) (begin L(i) true))`. Refused in value position. A statement block whose only form is an `asserts!`, a `var-set` or a `map-set` (a `require`, a guard, an assignment, `m.set`) is that form, without `begin` or `true`: `(and L(c) (var-set x L(v)))`. Each of these is a `bool` that is `true` whenever it returns, so the branch keeps its value and its type; `map-insert`, `map-delete`, `print` and the other forms keep `(begin … true)`. Likewise a function body or a terminal branch `{ i; return true; }`, or a block read that ends with the literal `true`, whose only form is one of them is that form: `private fn note(a: uint): bool { x = a; return true; }` gives `(var-set x a)`, `if c { x = v; true } else { false }` gives `(and L(c) (var-set x L(v)))`; another value keeps the `begin`. A statement `if c { x?; }` whose other branch is missing or empty is `(and L(c) (try! L(x)))` for a `bool`, and otherwise `(if L(c) (try! L(x)) k)`, `k` the constant of the type of `x?`, which Clarity requires of the other branch: `u0` for a `uint`, `0` for an `int`, `none` for an optional (`(if L(c) k (try! L(x)))` for `if c { } else { x?; }`, `(or L(c) (try! L(x)))` for a `bool`). Another type of `x?` (a principal, a sequence, a tuple, a type that the type checker leaves to Clarinet), more than `x?;`, two branches with statements, an `else if`, `if let` and `match` keep `(begin (try! L(x)) true)`. |
| Guard `if c { return x; }`, in any block | `(asserts! (not L(c)) L(x))`. The condition `!c` emits `L(c)` and `a != b` emits `(is-eq L(a) L(b))`. `x` is evaluated only if the guard is taken. Its type must be compatible with the declared return, response or not. A chain of guards flattens into successive `asserts!`. |
| Guard `if c { i; return x; }` followed by the rest `s`, terminal block | `(if L(c) (begin L(i) L(x)) L(s))`. The rest of the block becomes the `else` branch (S1). An earlier `let` binding encloses the whole. A function that S1 would nest beyond what the simnet of Clarinet deploys (41 lists, see `deep-nesting`) is lowered without S1: `(asserts! (not L(c)) (begin L(i) L(x)))` then `L(s)`, and S2 for `if let`. |
| Same, elsewhere; `if c { i; return x; } else { j; }` | `(asserts! (not L(c)) (begin L(i) L(x)))`, then the rest or `L(j)`. |
| `if let some(v) = o { i; return x; }` followed by `s`, terminal block | `(match L(o) v (begin L(i) L(x)) L(s))` (S1). S1 applies when only one branch continues and it binds no name of the source: Clarity forbids shadowing. |
| Same, elsewhere | `(match L(o) v (begin L(i) (asserts! false L(x))) true)` (S2). |
| `if let p(v) = x { a } else { b }`, statement or value | `(match L(x) v A B)` for `some`, `(match L(x) v A w B)` for `ok`, `(match L(x) w B v A)` for `err`, `w` being a fresh name; as a statement, each block ends with `true`, except a block reduced to one `asserts!`, `var-set` or `map-set`: `if let some(c) = o { require(d, e); }` gives `(match L(o) c (asserts! L(d) L(e)) true)`. |
| Statement branch ended by `return x`, outside S1 | `(asserts! false L(x))` in place of the final `true`: the only form that exits after statements, its value `true` being ignored. |
| Branch of a statement `match` `=> require(c, e)`, `=> x = v` | `(asserts! L(c) L(e))`, `(var-set x L(v))`, without `begin` or `true`. |
| Statement whose branches all return, at the end of a terminal block | The statement read as a value: `(if L(c) L(x) L(y))`, `(match L(o) v L(x) L(y))`. |
| `let x = e;` followed by the rest `s` | `(let ((x L(e))) L(s)…)`. The binding encloses the rest of the block. Preceding statements keep their position. When the rest is a single `let` (the next binding, or the `let` of a lazy exit), the binding joins it, Clarity 7 binding in order: `let a = e; let b = f;` gives `(let ((a L(e)) (b L(f))) …)`, each binding after the first on its own line under the first, with the same evaluations, exits and names. A statement between two bindings, or a rest that S1 places in a branch, keeps them apart; a `let` in the value of a binding stays there. |
| End of block and `return e;` | The last expression gives the value. A sequence of several expressions uses `begin` or the sequential body of a `let`. `return e;` exits the enclosing function: at the end of a terminal block it emits `L(e)` in place of the value of the block, at the end of a statement block `(asserts! false L(e))`. It is rejected at the end of a value block (`let`, argument, operand, field, condition, `require`, body of an asset block), with what reads the value. The form `x ?? return e` is not subject to this rule. A statement after a `return`, or after a statement whose branches all return, is rejected. |
| `+ - * / %` and comparisons | Binary calls of the same operators, with `%` → `mod`, `==` → `is-eq`, `!=` → `not` applied to `is-eq`. Unary minus on `int` uses `(- L(e))`. By rule C, `a + b + c` is `(+ L(a) L(b) L(c))` when `c` is inert: `(+ (+ a b) c)` checks `a + b` before evaluating `c`, the flat form after, which only an inert `c` makes unobservable; any other `c` keeps the nesting. Likewise for `-`, `*` and `/`; never for `%`, a right nesting `a + (b + c)`, or the unary `(- x)`, which is not a subtraction. `xs.concat(ys).concat(zs)` is `(concat L(xs) L(ys) L(zs))` whatever `zs`: `concat` cannot fail once Clarity accepts it, the sum of the bounds being checked at deployment, so the moment of its checks cannot show; a right nesting `xs.concat(ys.concat(zs))` stays as written. |
| `a & b`, `a \| b`, `a ^ b`, `~a`, `a << n`, `a >> n`, `a ** b` | `(bit-and L(a) L(b))`, `(bit-or …)`, `(xor …)`, `(bit-not L(a))`, `(bit-shift-left L(a) L(n))`, `(bit-shift-right …)`, `(pow L(a) L(b))`. `a` and `b` are of the same type, `int` or `uint`; `n` is a `uint`. A left chain of `&` or `\|` is one call whatever its operands, `(bit-and L(a) L(b) L(c))`, and a chain of `^` one `(bit-xor …)`: they cannot fail, so the moment of their checks cannot show, as for `concat`. A right nesting stays as written. `**` and the shifts take two operands. The lowering refuses three programs that Clarity accepts and that do not do what they say: a literal shift amount of 128 or more (Clarity takes it modulo 128), a negative literal exponent (an abort unless the base is 0 or 1), and a power of two literals that overflows its type. `x op= e` for these operators is `(var-set x (op (var-get x) L(e)))`. |
| `&&`, `||`, `!` | `and`, `or`, `not`. The native short-circuit of `and` and `or` is kept. `a && b && c` is `(and L(a) L(b) L(c))`, likewise `||`: they evaluate from left to right and stop at the same operand. |
| Tuple and field | `{ a: e, b: f }` emits the tuple `{ a: L(e), b: L(f) }`, a tuple type `{ a: T }` the type `{ a: L(T) }`: braces on one line, spaced as `clarinet format` writes them, which the parser of Clarity expands into `(tuple (a L(e)) (b L(f)))`. `x.a` becomes `(get a L(x))` when `x` designates a tuple. Access to an unknown field is an error. |
| `public fn`, `readonly fn`, `private fn` | `define-public`, `define-read-only`, `define-private`. Parameter types stay in the output. The return annotation is checked before being erased. |
| `init { s₁; …; sₙ }` | The block lowered as a statement block, without the `true` that ends it, each form that remains a form at the top level of the contract, in order: `L(s₁) … L(sₙ)`. These forms come after every other form of the contract, the helpers that the lowering adds and the forms of the `clarity` blocks included, wherever `init` is written: every constant and every initial value is computed before them, in the order written, and none reads what they write. A `let` takes the rest of the block into its body, as in a function, without a final `true` when the body holds another form. `let _ = e;` before any other `let` is `L(e)` alone, a form at the top level whose response Clarity does not check; after one, in its body, it binds a fresh name, as in a function, since Clarity refuses an unchecked response in the body of a `let`. The exits are the forms of a function, `asserts!`, `try!`, `unwrap!`, `unwrap-panic`, which Clarity accepts at the top level and which abort the deployment. In the modes `summary` and `full` of `doc_comments`, nothing is written above these forms. |
| The declarations of the test files of `C` | After the forms of `C`, in the copy of `C` that the build writes under `build/` and that Clarinet checks, never in `out_dir`: each form of a test file, in order, then, with an invariant, `(define-map context (string-ascii 128) { called: uint })` and `(define-private (update-context (function-name (string-ascii 128)) (called uint)) (ok (map-set context function-name { called: called })))`, each form after the line `;; #[env(simnet)]`. Clarinet checks `C` without these forms and with them. Fresh names of these forms are written `lucid-x-tN`. |
| `property p(a: T) { s₁; …; sₙ }` | `(define-private (test-p (a L(T))) …)`, its body the statements lowered as an instruction block whose final `true` is `(ok true)`. Its type is `(response bool (string-ascii N))`, `N` the length of its longest failure, or `(response bool UnknownType)` without one. |
| `assume(c);` / `assert(c);` in a property | `(asserts! L(c) (ok false))` / `(asserts! L(c) (err "F:L:K: assert(c)"))`. A failure is the string `F:L:K: text`: `F` the path of the test file relative to the manifest, `/` between its folders; `L:K` the line and the column of the keyword, or of `x` for `x?`; `text` the source as written, its spaces collapsed to one, a character outside printable ASCII written `\u{…}`. |
| `x?` in a property | For a `Result` whose error is a `uint` or an `int`, `(let ((r L(x))) (asserts! (is-ok r) (err (concat "F:L:K: x? gave (err u" (concat (int-to-ascii (unwrap-err-panic r)) ")")))) (unwrap-panic r))`, `r` fresh, without the `u` for an `int`: its length counts the 40 characters of `int-to-ascii`; for another error, `(unwrap! L(x) (err "F:L:K: x? gave an error"))`; for an optional, `(unwrap! L(x) (err "F:L:K: x? gave none"))`. |
| `invariant i { … }` / `called(f)` | `(define-read-only (invariant-i) B)`, `B` the block lowered as the body of a function / `(default-to u0 (get called (map-get? context "f")))`, `"f"` the Clarity name of `f`. |
| `trait`, `import { payments as I } from .traits;`, `contract X implements I {` or `contract X implements .traits::payments {` | `define-trait`, `(use-trait I .traits.payments)`, `(impl-trait .traits.payments)`. Trait methods keep their ordered types and response; their name is converted. The alias `I` is kept. The contract and the trait are resolved against the actual names. The `impl-trait` forms come first in the contract, in the order of the header; then the `use-trait` of each imported alias that the Clarity of the contract names (`<I>`, from a `Trait<I>` type or a `clarity` block), in the order of the imports; an alias named only by `implements` gives none. |
| `import { X, S } from "./f.luc";` | Nothing for a struct or a type alias; `(define-constant X L(v))` for a constant, after the `use-trait` forms and before the declarations of the contract, the constants that `v` names first. |
| `import other from .other;`, then `other` | The contract literal `.other` at each use: `other.pay(x)` is `(contract-call? .other pay L(x))`, `tx.sender == other` is `(is-eq tx-sender .other)`. |
| `.other.pay(x)` or `target.pay(x)` with `target: Trait<I>` | `(contract-call? .other pay L(x))` or `(contract-call? target pay L(x))`. The contract and the method are resolved against the actual names: `.clarity_coin.get_balance(p)` emits `(contract-call? .clarity-coin get-balance L(p))`. Parameters, effects and the response are resolved before emission. Two other receivers are contracts: a binding `let same = target;` that renames a `Trait<I>` parameter, and a constant initialised with a contract literal (`const COIN = .clarity_coin;`), whose call emits `(contract-call? COIN pay L(x))`. Any other receiver is a value. |
| Value intrinsic / keyword | Qualified access `clarity::` emits the exact name if it is between backticks, its kebab-case conversion if it is written like an ordinary name (`clarity::is_standard`). A name that has a Lucid spelling takes no backticks. A value call emits `(name arg…)` in source order. It is allowed when the registry classifies the function `"args": "evaluated"`. |

Names introduced by the generator must be fresh in the actual scope, including against names coming from native blocks. For the same input and the same target, the output must be deterministic. An optimisation that replaces a `match` with `default-to` must in particular prove that evaluating the default is unobservable, including its runtime errors. The reference translation keeps `match`.

**Inert exit value.** `unwrap!` is a native function: the VM evaluates both its arguments before the call. `(unwrap! L(x) L(e))` would therefore evaluate `e` even for `some` or `ok`. It receives only an inert exit value, whose evaluation is unobservable: no write, no event, no call, no exit (`?`, `?? return`), no runtime error. Inert are literals (`none` included), contract literals and keywords (`tx.sender`, `block.height`…), a parameter, a binding, a constant, the read of a `state` variable, the read `m[k]` of a map, the element `xs[i]` of a sequence, the field `x.a` of a tuple, and `ok(…)`, `err(…)`, `some(…)`, a tuple, a list, `!`, `&&`, `||`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `a ?? b`, `&`, `|`, `^`, `~`, `<<` and `>>`, whose components are all inert. Arithmetic is not, because it can overflow or divide by zero, and neither is `**`. Nothing else is, including in case of doubt. Any other exit value goes through `asserts!`, a special form that evaluates it only on failure; `v` is a fresh name and `x` is evaluated only once. The target records the type of `e` as a possible result of the function with `asserts!` as with `unwrap!`: return type inference is the same. The choice between `is-some` and `is-ok` follows the type of `x` inferred by the type checker; if it is not known (result of a function of a Clarity dependency or of a `clarity` block), an exit value that is not inert is refused at the position of `x`. The other forms that promise conditional evaluation lower to special forms of the target: `require` and guards to `asserts!` or `if`, `if let` to `match`, `x ?? d` to `match` unless `d` is inert (`default-to`, by the same rule as `unwrap!`), `&&` and `||` to `and` and `or`.

### Errors and early exits

Lucid follows the Clarity idiom: an error constant holds the complete error value, and the exit forms return it without transforming it. No shortcut wraps a code in `err(…)`.

```lucid
contract Vault {
    const OWNER = tx.sender;
    const ERR_OWNER_ONLY = err(100u);
    const ERR_UNKNOWN_ACCOUNT = err(101u);
    const ERR_INSUFFICIENT = err(102u);

    map balances: Map<principal, uint>;

    public fn withdraw(who: principal, amount: uint): Result<uint, uint> {
        require(tx.sender == OWNER, ERR_OWNER_ONLY);
        let balance = balances[who] ?? return ERR_UNKNOWN_ACCOUNT;
        require(balance >= amount, ERR_INSUFFICIENT);
        balances[who] = balance - amount;
        return ok(balance - amount);
    }
}
```

```clarity
(define-constant OWNER tx-sender)
(define-constant ERR_OWNER_ONLY (err u100))
(define-constant ERR_UNKNOWN_ACCOUNT (err u101))
(define-constant ERR_INSUFFICIENT (err u102))
(define-map balances principal uint)

(define-public (withdraw (who principal) (amount uint))
  (begin
    (asserts! (is-eq tx-sender OWNER) ERR_OWNER_ONLY)
    (let ((balance (unwrap! (map-get? balances who) ERR_UNKNOWN_ACCOUNT)))
      (asserts! (>= balance amount) ERR_INSUFFICIENT)
      (map-set balances who (- balance amount))
      (ok (- balance amount)))))
```

| Need | Form | Exit of the function |
|---|---|---|
| False condition | `require(c, e);` or the guard `if !c { return e; }` | `e` |
| Absent optional or response in error, with a chosen exit value | `x ?? return e` | `e` |
| Response in error, to be propagated as is | `x?` | the error of `x` |
| Absent optional, with a fallback value | `x ?? d` | none: the expression is `d` |

The exit value `e` can be an `ok(…)` response. In a public function, the VM rolls back the writes that precede an `err` exit and keeps those that precede an `ok` exit. In a private function, only that function is exited. In a function that does not return a `Result`, `e` is a value of the return type.

The type checker checks the type of `e` against the declared return, at the position of `e` ([Typing rules](#typing-rules), **Functions**): in a function that declares a `Result`, a plain value, for example a constant initialised with a literal, is not a response, and the diagnostic suggests `err(…)`.

### Standard library

The following forms lower to an exact primitive of the target. "Since" is the first Clarity version that has it. The compiler reads this bound and the removal bound in the registry, and rejects a form unavailable on the target, naming the Lucid form and the primitive. The target, Clarity 7, has them all.

| Lucid form | Translation | Since | Type and conditions |
|---|---|---:|---|
| `stx.transfer(q, from, to)` | `(stx-transfer? L(q) L(from) L(to))` | 1 | `Result<bool,uint>`. The error codes are those of the VM. |
| `stx.transfer_memo(q, from, to, memo)` | `(stx-transfer-memo? L(q) L(from) L(to) L(memo))` | 2 | `Result<bool,uint>`; `memo` is a `Buff<34>` |
| `stx.burn(q, from)` | `(stx-burn? L(q) L(from))` | 1 | `Result<bool,uint>` |
| `stx.balance_of(p)` | `(stx-get-balance L(p))` | 1 | `uint` |
| `stx.account(p)` | `(stx-account L(p))` | 2 | `{ locked: uint, unlock_height: uint, unlocked: uint }` |
| `stx.liquid_supply` | `stx-liquid-supply` | 1 | `uint` |
| `contract.self` | `current-contract` | 4 | `principal` |
| `contract.caller` | `contract-caller` | 1 | `principal` |
| `contract.of(t)` | `(contract-of t)` | 1 | `principal`. `t` is the name of a `Trait<I>` parameter, or of a binding that renames it: the target reads a trait reference, not a value. |
| `contract.hash(p)` | `(contract-hash? L(p))` | 4 | `Result<Buff<32>, uint>`, the SHA-512/256 of the code of the contract; `err(1)` for a standard principal, `err(2)` for a contract that does not exist |
| `secp256k1.verify(h, sig, key)`, `secp256r1.verify(h, sig, key)`, `ed25519.verify(m, sig, key)` | `(secp256k1-verify L(h) L(sig) L(key))`, `(secp256r1-verify …)`, `(ed25519-verify L(m) …)` | 1, 4, 6 | `bool`; `sig` a `Buff<65>`, a `Buff<64>`, a `Buff<64>`; `key` a `Buff<33>`, a `Buff<33>`, a `Buff<32>`; `h` a `Buff<32>`, `m` a buffer |
| `secp256k1.recover(h, sig)`, `secp256k1.decompress(key)` | `(secp256k1-recover? L(h) L(sig))`, `(secp256k1-decompress? L(key))` | 1, 6 | `Result<Buff<33>, uint>`: `err(1)` when no key can be recovered, `err(2)` for a malformed signature; `Result<Buff<65>, uint>`: `err(1)` for an invalid key |
| `bitcoin.tx_output(tx, vout)` | `(get-bitcoin-tx-output? L(tx) L(vout))` | 6 | `Result<{ amount: uint, script: Buff<1024>, txid: Buff<32> }, uint>`: `err(1)` not a transaction, `err(2)` no such output, `err(3)` a script over 1,024 bytes |
| `bitcoin.verify_merkle_proof(leaf, root, index, count, siblings)` | `(verify-merkle-proof L(leaf) L(root) L(index) L(count) L(siblings))` | 6 | `bool`; `siblings` a `List<Buff<32>, 24>` |
| `principal.construct(version, bytes)`, `principal.construct(version, bytes, name)` | `(principal-construct? L(version) L(bytes))`, with `L(name)` | 2 | `Result<principal, E>`, `E` the tuple of an `error_code`, which Lucid writes between backticks (`` `error_code` ``: uint), and a `value: principal?`: code `0` another network (the principal in `value`), `1` a bad version or hash, `2` a bad name |
| `principal.of(key)` | `(principal-of? L(key))` | 1 | `Result<principal, uint>`, the principal of the key on the network; `err(1)` for an invalid key |
| `block.height` | `stacks-block-height` | 3 | `uint` |
| `block.time` | `stacks-block-time` | 4 | `uint` |
| `block.burn_height` | `burn-block-height` | 1 | `uint` |
| `block.tenure_height` | `tenure-height` | 3 | `uint` |
| `chain.id` | `chain-id` | 2 | `uint` |
| `chain.is_mainnet` | `is-in-mainnet` | 2 | `bool` |
| `chain.is_regtest` | `is-in-regtest` | 1 | `bool` |
| `tx.sender` | `tx-sender` | 1 | `principal` |
| `tx.sponsor` | `tx-sponsor?` | 2 | `principal?` |
| `x!` | `(unwrap-panic L(x))` | 1 | `T` for a `T?` or a `Result<T,E>`; transaction aborted otherwise |
| `x.is_some()` / `x.is_none()` | `(is-some L(x))` / `(is-none L(x))` | 1 | `bool`; `x` is an optional |
| `r.is_ok()` / `r.is_err()` | `(is-ok L(r))` / `(is-err L(r))` | 1 | `bool`; `r` is a response |
| `xs.len()` | `(len L(xs))` | 1 | `uint`; list, buffer or string |
| `xs.index_of(x)` | `(index-of? L(xs) L(x))` | 2 | `uint?` |
| `xs.element_at(i)` | `(element-at? L(xs) L(i))` | 2 | `T?` |
| `xs.concat(ys)` | `(concat L(xs) L(ys))`; a chain `xs.concat(ys).concat(zs)` is one call, `(concat L(xs) L(ys) L(zs))` | 1 | Sequence whose bound is the sum of the two bounds |
| `xs.append(x)` | `(append L(xs) L(x))` | 1 | `List<T, N+1>`. No mutation: `push` does not exist. |
| `xs.slice(a, b)` | `(slice? L(xs) L(a) L(b))` | 2 | The type of `xs`, optional |
| `xs.replace_at(i, x)` | `(replace-at? L(xs) L(i) L(x))` | 2 | The type of `xs`, optional |
| `xs.map(f, ys, …)` | `(map F L(xs) L(ys) …)` | 1 | `List<R, n>` (**Lists** below) |
| `xs.filter(f)` | `(filter F L(xs))` | 1 | The type of `xs` |
| `xs.fold(f, a)` | `(fold F L(xs) L(a))` | 1 | Common type of `a` and of the result of `f` |
| `xs.as_max_len(n)` | `(as-max-len? L(xs) un)` | 1 | Sequence with bound `n`, optional |
| `xs[i]` | `(element-at? L(xs) L(i))` | 2 | `T?`; `xs` is not the name of a map |
| `[a, b]` / `[]` | `(list L(a) L(b))` / `(list)` | 1 | `List<T, n>`; type of the empty list deduced by the target |
| `block.info(h).p` | `(get-stacks-block-info? P L(h))` | 3 | `T?`, the type of the property: `id_header_hash`, `header_hash` `Buff<32>`, `time` `uint`; `h` is a `uint`, a Stacks block height |
| `block.tenure_info(h).p` | `(get-tenure-info? P L(h))` | 3 | `T?`: `time`, `miner_spend_winner`, `miner_spend_total`, `block_reward` `uint`, `vrf_seed`, `burnchain_header_hash` `Buff<32>`, `miner_address` `principal`; `h` is a Stacks block height |
| `block.burn_info(bh).p` | `(get-burn-block-info? P L(bh))` | 2 | `T?`: `header_hash` `Buff<32>`, `pox_addrs` `{ addrs: List<{ hashbytes: Buff<32>, version: Buff<1> }, 2>, payout: uint }`; `bh` is a Bitcoin block height |
| `from_consensus_buff<T>(b)` | `(from-consensus-buff? C(T) L(b))` | 2 | `T?`; `b` is a buffer of at most 1,048,576 bytes; `T` holds no `Trait<I>` |
| `to_consensus_buff(x)` | `(to-consensus-buff? L(x))` | 2 | `Buff<N>?`, `N` the largest encoding of a value of the type of `x` |
| `x.sha256()`, `x.hash160()`, `x.keccak256()`, `x.sha512()`, `x.sha512_256()` | `(sha256 L(x))`, `(hash160 L(x))`, `(keccak256 L(x))`, `(sha512 L(x))`, `(sha512/256 L(x))` | 1 | `Buff<32>`, `Buff<20>`, `Buff<32>`, `Buff<64>`, `Buff<32>`; `x` a buffer, an int or a uint, hashed as its 16 bytes little-endian |
| `b.to_uint_le()`, `b.to_uint_be()`, `b.to_int_le()`, `b.to_int_be()` | `(buff-to-uint-le L(b))`, `(buff-to-uint-be L(b))`, `(buff-to-int-le L(b))`, `(buff-to-int-be L(b))` | 2 | `uint` or `int`; `b` a buffer of at most 16 bytes |
| `u.to_int()` / `i.to_uint()` | `(to-int L(u))` / `(to-uint L(i))` | 1 | `int` / `uint`; aborts out of range |
| `n.to_ascii()`, `n.to_utf8()` | `(int-to-ascii L(n))`, `(int-to-utf8 L(n))` | 2 | `Ascii<40>`, `Utf8<40>`; `n` an int or a uint |
| `x.to_ascii()` | `(to-ascii? L(x))` | 4 | `Result<Ascii<N>, uint>`; `x` a bool, a principal, a buffer or a Utf8 string, `N` 5, 170, 2n + 2 or n; on an int or a uint, the row above |
| `s.parse_int()`, `s.parse_uint()` | `(string-to-int? L(s))`, `(string-to-uint? L(s))` | 2 | `int?`, `uint?`; `s` an Ascii or Utf8 string |
| `n.sqrt()`, `n.log2()` | `(sqrti L(n))`, `(log2 L(n))` | 1 | the type of `n`, int or uint; aborts on a negative, and for `log2` on 0 |
| `p.is_standard()`, `p.destruct()` | `(is-standard L(p))`, `(principal-destruct? L(p))` | 2 | `bool`; `Result<{ hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }, …>` |
| `r.ok()`, `r.err()` | `(match L(r) v (some v) w none)`, `(match L(r) w none e (some e))`; `r.ok() ?? d` and `r.err() ?? d`, `(match L(r) v v w L(d))` and `(match L(r) w L(d) e e)`; `r.err()!`, `(unwrap-err-panic L(r))`; `r.err() ?? return e`, `(unwrap-err! L(r) L(e))` under the rule of `x ?? return e` | 1 | `T?`, `E?` for a `Result<T, E>`; `T`, `E` under `??`, `!` and `?? return` (**The two sides of a Result** below) |

**Roots.** An unknown member, a value followed by parentheses, a function used without arguments and a wrong number of arguments are rejected with the list of the members of the root.

**Blocks read at a height.** In the table, `P` is the Clarity name of the property `p`, each `_` written `-`; the property names and their types are those of the `properties` field of the registry. Each property read is one call of the target, with the height evaluated at that call: `block.info(h)` alone is not a value. An unknown property is rejected at its position with the properties of the family, the families that have it, or a close name; a property called with parentheses, a family without a call, without a property or with another number of arguments than one, each have their message. `block.burn_info(bh).pox_addrs.payout` reads the field through the optional, `(get payout (get-burn-block-info? pox-addrs L(bh)))`, of type `uint?`. The target returns `none`, for `info` and `tenure_info`, at a height that is not below the current one (`block.height`) or above 2^32 - 1, and for `block_reward` until the reward has matured; for `burn_info`, at a Bitcoin height the target does not know, which includes any height above `block.burn_height`. The warnings `unreadable-height` and `height-domain` ([Warnings](#warnings)) report the heights that the source states and that are always unreadable or of another kind. The user guide is [docs/stdlib.md](docs/stdlib.md#blocks-read-at-a-height).

**Consensus encoding.** `C(T)` is the Clarity type of `T`, a struct expanded to its tuple. The type checker gives `from_consensus_buff<T>(b)` the type `T?` and checks that `b` is a buffer; a `T` that holds a `Trait<I>`, directly or through a struct, is rejected by the compiler: the target accepts it but returns `none` for every value that holds a contract. Decoding is exact: remaining bytes, a missing field or a bound exceeded give `none`, but a field that the type does not have is dropped. The bound `N` of `to_consensus_buff(x)` is that of the target (`max_serialized_size`): one byte of type prefix, then 16 for an `int` or a `uint`, nothing for a `bool`, 150 for a principal or a trait reference (a contract name has at most 128 characters), 4 plus the bound for a `Buff` and an `Ascii`, 4 plus four times the bound for a `Utf8`, 4 plus the bound times the size of an element for a list, 4 plus, for each field, 1, the length of its Clarity name and its size for a tuple, the content for an optional (`none` alone: the prefix only) and the largest side for a `Result`. A type that is only a bound (a `clarity` block, a call of a Clarity dependency) gives a bound; a list whose elements are of undetermined type (`[]`) is rejected, as by the target; `N` above 1,048,571 is left to Clarinet, which refuses an optional buffer that large. The user guide is [docs/stdlib.md](docs/stdlib.md#consensus-encoding).

**Lists.** In the table, `F` is the Clarity name of the function `f`: the converted name of a function of the contract (`set_signer` gives `set-signer`), the exact name of a function of a `clarity { … }` block, or the name of the native function written `clarity::name`. A function of the contract can be `private`, `readonly` or `public`. A native function is allowed only if the registry marks it `"callback": true`: these are the 43 "simple" functions of the Clarity analyser (`TypedNativeFunction::Simple`), the only ones it resolves by name in this position. Any other argument is refused at its position: unknown name (with the close name, when there is one), local binding, constant, variable, map, token, call `f(…)`, any other expression, native special form. The receiver is evaluated first, then the other arguments in source order; `fold` calls `f(element, accumulator)` and returns the initial value for an empty sequence; `map` stops at the end of the shortest sequence. `xs.as_max_len(n)` requires for `n` an integer literal from 0 to 4,294,967,295, with or without a suffix, emitted `un`. Brackets lower to `map-get?` when the indexed expression is the name of a map of the contract, to `element-at?` for any other expression; an indexed token, function or trait is an error. None of these forms adds a definition to the contract produced: there is neither anonymous function nor loop, and the Clarity emitted is that of the table. The user guide is [docs/lists.md](docs/lists.md).

**Value methods.** The type of the receiver decides the meaning of `x.m(…)`. If `x` is the name of a token or a map, which are names and not values, `m` is an asset or map method. If `x` is a value of type `Trait<I>` (a parameter, a binding that renames it, the content of a `match` on a `Trait<I>?`), a contract literal or a constant whose value is one, the call is a `contract-call?`. In all other cases `x` is a value, evaluated as the first argument, and `m` must be one of the value methods of the table. Any other method is rejected at the position of its name, with the methods that apply to the type of the receiver when it is known; it is never lowered to `contract-call?`. The type checker then checks the type of the receiver, at its position (`` `.to_int()` applies to a uint, found int: it is already an int ``). `x.to_ascii()` is `int-to-ascii` when `x` is an int or a uint and `to-ascii?` otherwise, the type inferred for `x` deciding; when it is not known (a Clarity dependency, a `clarity` block), the form is refused.

**The two sides of a Result.** `r.ok()` and `r.err()` are value methods whatever the receiver: Clarity reserves `ok` and `err`, so no contract function bears these names. Each use is one form: `r.err()!` is `unwrap-err-panic`; `r.err() ?? return e` is `unwrap-err!` for an inert `e`, otherwise `(let ((v L(r))) (asserts! (is-err v) L(e)) (unwrap-err-panic v))`, `e` evaluated only on `ok(…)`; `r.ok() ?? d` and `r.err() ?? d` are one `match`, `d` evaluated only for the other side; any other use is the `match` of the table. A `match` on a response is typed by Clarity only when both types are known: the type checker refuses `r.ok()` and `r.err()` written as a `match` on a value whose other side is undetermined (a function that only returns `ok(…)`), as it refuses `match` and `if let`; `unwrap-err-panic` and `unwrap-err!` need only the error type. `r.ok()!` and `r.ok() ?? return e` are refused with `r!` and `r ?? return e`, which read the value of a `Result` already.

**Abort by `x!`.** `unwrap-panic` returns no error value: the transaction fails on a runtime error, all its writes are rolled back, and a calling contract cannot regain control. The forms `x ?? return e`, `x?` and `x ?? d` of the previous section remain those of an expected case.

### Asset outflows

`as contract` and `restrict assets` lower to `as-contract?` and `restrict-assets?`, introduced by Clarity 4. The semantics below were established in two ways: by reading stacks-core at the registry commit ([execution](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity/src/vm/functions/post_conditions.rs): `special_as_contract`, `special_restrict_assets`, `eval_allowance`, `evaluate_body_with_allowance_check`, `check_allowances`; [typing](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity/src/vm/analysis/type_checker/v2_1/natives/post_conditions.rs): `check_as_contract`, `check_restrict_assets`, `check_allowance`), then by running them in simnet on epochs 4.0 (Clarity 6) and 4.1 (Clarity 7), which give the same results. The suite `tests/assets.mjs` replays these trials on the Clarity produced by the compiler. The user guide is [docs/assets.md](docs/assets.md).

<!-- lucid context: const OWNER = tx.sender; const ERR_NOT_OWNER = err(100); -->
```lucid
public fn withdraw(amount: uint, recipient: principal): Result<bool, uint> {
    require(contract.caller == OWNER, ERR_NOT_OWNER);
    return as contract with stx(amount) { stx.transfer(amount, contract.self, recipient)? };
}
```

```clarity
(define-public (withdraw (amount uint) (recipient principal))
  (begin
    (asserts! (is-eq contract-caller OWNER) ERR_NOT_OWNER)
    (as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract recipient)))))
```

**Form and type.** `(as-contract? (allowance…) body₁ … bodyₙ)` and `(restrict-assets? owner (allowance…) body₁ … bodyₙ)`, with at least one body expression. The type is `(response A uint)`, `A` being the type of the last expression. The type checker refuses a response for **any** expression of the body, the last one included (`intermediary responses in consecutive statements must be checked`), and admits an optional that holds one. In Lucid, the block has the type `Result<T, uint>`; a response that ends the body is carried out of the form as `(some r)` (*Response at the end of the body*, below).

**Sequence of evaluation.** In order: the owner (for `restrict assets`), then each allowance, from left to right, once, in the caller's context; then the body, in a sub-context that can be rolled back; then the check of the owner's outflows against the allowances.

| Outcome of the body | Outflows of the owner | Value of the form | Writes, transfers and events of the body |
|---|---|---|---|
| Completed, value `v` | Within the allowances | `(ok v)` | Kept |
| Completed | An allowance exceeded | `(err i)`, 0-based rank of the first allowance exceeded | Rolled back |
| Completed | An asset without an allowance | `(err u128)` | Rolled back |
| Exit by `try!`, `asserts!` or `unwrap!` (Lucid: `x?`, `require`, `x ?? return e`) | Within the allowances | None: the **enclosing function** returns the exit value | Kept by the form, then treated like those of the function: rolled back if a public function returns `err`, kept if the exit is `ok` or if the function is private |
| Exit by `try!`, `asserts!`, `unwrap!`, or abort by `unwrap-panic` (`x!`) | An allowance exceeded at that moment | `(err i)`: the exit or the abort is abandoned and the function **continues** after the form | Rolled back |
| Abort by `unwrap-panic` or another runtime error | Within the allowances | None: the transaction stops | Rolled back with the transaction |

The index `128` is the value of `MAX_ALLOWANCES`, which also bounds the length of the list. The engine documentation announces an event describing the violation; the simnet emits none at epoch 4.1, and the receipt contains no event of the rolled-back body.

**Early exits.** `try!`, `asserts!` and `unwrap!` exit the enclosing function from the body, as from any other position; their value is typed against the return of that function. The only particularity is the fifth row of the table. Lucid draws three rules from it:

- `x?`, `require(c, e)`, `x ?? return e` and the guard `if c { return e; }` are accepted in the body with their ordinary meaning; the guard there is an `asserts!`;
- `return e;` cannot end the body, and the compiler rejects it at the position of the keyword. The body is a value block: its value is wrapped in `ok`, and no form of the target expresses "exit the function with `e`" at the end of the body without changing the order of effects;
- the value of the block must be handled. The compiler rejects a block used as a statement without `?`.

**Response at the end of the body.** A body whose last expression is a response `r`, of type `Result<A, E>`, gives it: the block is a `Result<Result<A, E>, uint>`, `(ok r)` when the allowances held, `(err i)` otherwise, the two errors kept apart, as the draft of Clarity vNEXT types the form. The decision is typed: `ok(…)`, a transfer, a call to a contract or function that returns a `Result`, another asset block, an `if` whose branches return a response, whatever the form; a type the compiler does not know is left to Clarinet. The last form is `(some r)`, an optional, which the target admits, and the block is `(match F o (ok (unwrap-panic o)) i (err i))`; `?`, `!` and `?? return e` on the block apply to `F`, then `(unwrap-panic …)` takes the response out of the optional, which is always there: the body either ends with it, or leaves the function, or aborts. The behaviour of the table above is unchanged: an exit of the body or an allowance exceeded gives no `(some r)`. Measured in simnet (`tests/assets.mjs`): the body's `ok` and `err` read by `match`, `?`, `!` and `?? return`, an allowance exceeded, a called contract that fails, its writes undone at its `contract-call?` and the body's kept, `restrict assets` the same.

**Identities.** In the body of `as contract`, `tx-sender` and `contract-caller` both equal the principal of the contract (`contract.self`), and the watched owner is the contract. In the body of `restrict assets`, they keep their value; the watched owner is the principal given after `of`, and only it: the outflows of another principal are not checked.

**Allowances.**

| Lucid | Target | Since | Arguments and rule |
|---|---|---:|---|
| `stx(q)` | `(with-stx q)` | 4 | `q: uint`. Sum of the µSTX transferred and burned by the owner ≤ `q`. |
| `ft(c, n, q)` | `(with-ft c n q)` | 4 | `c: principal` (a contract principal, otherwise a runtime abort), `n: Ascii<128>`, `q: uint`. Sum of the units of the token `n` of `c` transferred and burned ≤ `q`. `"*"` applies to each fungible token of `c`, taken separately. |
| `ft(t, q)` | `(with-ft current-contract "t" q)` | 4 | `t` is a fungible token of the contract; the string is its Clarity name. |
| `nft(c, n, ids)` | `(with-nft c n ids)` | 4 | `ids` is a list of at most 128 elements, of any type. Each NFT sent out must appear in it. `"*"` applies to all the collections of `c`. An identifier of another type matches nothing. |
| `nft(t, ids)` | `(with-nft current-contract "t" ids)` | 4 | `t` is a non-fungible token of the contract. |
| `staking(q)` | `(with-staking q)` | 6 | Total µSTX staked by a call to the active PoX contract ≤ `q`. |
| `stacking(q)` | `(with-stacking q)` | 4, removed in 6 | Former name of the previous one. Rejected on the target, Clarity 7, with the name to use. |
| `pox` | `(with-pox)` | 6 | Allows the PoX actions that modify a position. |
| `all_assets_unsafe` | `(with-all-assets-unsafe)` | 4 | No limit. Alone in its list; forbidden in `restrict assets`. |

- An asset sent out must be covered by at least one allowance, otherwise `(err u128)`. Several allowances for the same asset are as many caps: all must be respected, and the index returned is the smallest rank exceeded. The order of the list has no other effect.
- Only outflows count: transfer and burn. A mint and a receipt require no allowance.
- A list has at most 128 allowances. An empty list forbids any outflow.
- A token name that is not a Clarity name (`"bad name"`) aborts the transaction (`BadTokenName`). The compiler rejects such a literal. It also checks that a literal used with `contract.self` names a declared token of the right kind. The name of a token of another contract cannot be checked: a mistake gives an allowance without effect, hence `(err u128)`.
- The three static checks of the target are repeated by the compiler with the Lucid position: `all_assets_unsafe` accompanied, `all_assets_unsafe` in `restrict assets`, more than 128 allowances. The type of the arguments remains checked by the target.

**Availability.** `as-contract?`, `restrict-assets?`, `with-stx`, `with-ft`, `with-nft` and `with-all-assets-unsafe` exist since Clarity 4; `with-stacking` in Clarity 4 and 5; `with-staking` and `with-pox` since Clarity 6. The old `as-contract` stops at Clarity 3. The compiler reads these bounds in the registry and rejects a form absent from the target, naming the Lucid form and the primitive: `` `as contract` (`as-contract?`) is unavailable in Clarity 3 ``. `ft-burn?` and `nft-burn?` exist since Clarity 1.

**Burning.** `t.burn(q, p)` burns `q` units of the fungible token `t` held by `p`, and `t.burn(id, p)` the NFT `id` held by `p`. Clarity does not require `p` to be `tx-sender`: authorisation is up to the contract. In an asset block, a burn by the watched owner counts as an outflow.

### The qualified name of a primitive

A function with evaluated arguments, even with unusual punctuation, can be written this way. This concerns the 81 functions that the registry classifies `"args": "evaluated"`; a name without punctuation is written without backticks, as in `clarity::merge(a, b)` or `clarity::bit_and(a, b)`. Every active primitive also has a Lucid form in call position (`data.sha512_256()`, `a & b`, `secp256k1.verify(…)`, [Standard library](#standard-library)), or is the alias of one (`element-at`, `index-of`). The qualified name stays accepted, as the escape hatch, and it is how a native function is named for `map`, `filter` or `fold`:

```lucid
readonly fn digests(items: List<Buff<32>, 4>): List<Buff<32>, 4> {
    return items.map(clarity::`sha512/256`);
}
```

A special form that expects a literal type or a property name can be written with its Clarity grammar. `from-consensus-buff?`, `get-burn-block-info?`, `get-stacks-block-info?` and `get-tenure-info?` each have a Lucid form ([Standard library](#standard-library)), and no active entry needs a block. `clarity::` refuses a special form, and the diagnostic gives the equivalent Lucid form when there is one, the block otherwise. The type placed between angle brackets is a checked static assertion. The parameter `data` is resolved in the scope of the function.

```lucid
readonly fn decode(data: Buff<17>): uint? {
    return clarity<uint?> { (from-consensus-buff? uint data) };
}
```

At contract level, `clarity { … }` also accepts initialisation expressions, traits and declarations. The names defined this way take part in resolution in both directions, and the compiler detects their collisions. Verification is done on the complete contract with the dependencies resolved: Clarinet applies to these fragments its type checker, its effect checks and its version rules; the Lucid type checker reads only their declarations (**Clarity blocks** in [Typing rules](#typing-rules)). An announced type that does not match the inferred type blocks compilation.

Lucid gives no semantics to `while`, to capturing lambdas or to user generics (arrow functions and `for` or `while` loops are refused with a dedicated message, [section 3](#3-core-grammar)). The native variants of `map`, `filter` and `fold` remain expressible, and are written in Lucid (**Lists** under [Standard library](#standard-library)): a `fold` keeps its named callback function, the element–accumulator order and the initial value. A conforming compiler rejects an undefined construct, with its source position.

## 6. Using the registry

Each entry describes a precise name, its category, the Rust variant that represents it, the point of introduction and the first version that excludes it. `removed_in: null` indicates no upper bound in the revision examined. The fields `table`, `documentation` and `type_rule` are relative to the engine commit given at the top of the JSON. The `signature` field describes the call form. The typing rule pointed to by `type_rule` is authoritative for overloads, bindings and context-dependent checks. The `typing` field gives the type checker the Lucid type of a keyword (`"uint"`) or the signature of a function whose types are fixed (`"(uint, principal, principal) -> Result<bool, uint>"`, `A | B` for a parameter that accepts several types): 15 keywords and 32 functions have one. The 49 functions with evaluated arguments whose rule is generic (`+`, `is-eq`, `concat`, `merge`, `unwrap-panic`…) are typed by a rule written in `src/typer.rs`; a test checks that each function falls under one or the other.

`args` classifies the arguments of the entry. `evaluated`: each argument is an ordinary expression, evaluated exactly once, in order, before the operation; the entry is then called with `clarity::name(…)`. `special`: at least one argument is a name, a type, a binding, a callback function, a list of permissions or a lazily evaluated branch; the entry requires its Lucid syntax or a block. `none`: keyword without arguments. The registry counts 81 `evaluated` functions, 45 `special` functions and 11 `special` declarations, and 16 `none` keywords. This field does not copy `dispatch`: the engine treats as "special", to measure their cost on the evaluated values, 24 functions that nevertheless evaluate all their arguments (`stx-transfer?`, `list`, `concat`, `append`, `slice?`, `print`, `<`, `secp256k1-verify`…). Each classification was read in `functions/*.rs` and in the typing rule of the entry, then the coverage suite runs every `evaluated` entry through `clarity::` and checks that the others are refused.

`callback: true` marks the 43 native functions that the Clarity analyser resolves by name in `map`, `filter` and `fold` (its "simple" functions, `TypedNativeFunction::Simple` in the typing rule pointed to by `type_rule`): arithmetic and bit operators, comparisons, `and`, `or`, `not`, conversions, hashes, `stx-get-balance`, `stx-account`, `stx-burn?`, `is-standard`, `principal-destruct?`, `contract-hash?`. They are written `clarity::name` in place of the function. This field overlaps neither `args` (`and` and `or`, lazy in a call, are allowed; `len` or `is-eq`, with evaluated arguments, are not) nor `dispatch`. `tests/lists.mjs` checks it for each active function by giving it to `map` in the simnet.

`properties` gives, for `get-stacks-block-info?`, `get-tenure-info?` and `get-burn-block-info?`, the Clarity name of each property and the Lucid type of its value; the compiler reads it for the forms `block.info(h).p`, and `tests/blocks.mjs` checks it against the properties that the Clarinet documentation lists.

`lucid_name` gives a shortcut or the available native route. `lowering` says whether the Clarity representation is an exact call, an atom or a declaration. `effects` classifies **the operation itself**. For example, `+` can receive an operand that writes to storage, and `fold` can call a function with effects. The analysis must compose the effects of the arguments and callbacks and take lazy branches into account. The `effects` field is not enough to allow a function in a read-only context. The VM decides the validity of the target contract.

The engine also distinguishes the forms that occupy a particular syntactic position. Thus `with-stx` belongs to a list of permissions and `define-trait` to the top level. Their presence in the inventory does not allow an ordinary call. The registry keeps the variants and signatures instead of normalising aliases or removed names. `alias_of` marks an entry that is another name of an active entry, the same function of stacks-core (same handler, type rule and cost function): `element-at` and `index-of`, the Clarity 1 names of `element-at?` and `index-of?`. Lucid has no form of its own for them; their `lucid_name` is the form of the entry they name, which emits that entry, and the coverage matrix shows them as aliases. An update of the engine must produce a diff of this registry and rerun the tests associated with the epoch.

[Function table](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity/src/vm/functions/mod.rs) · [Keywords](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity/src/vm/variables.rs) · [Declarations](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity/src/vm/functions/define.rs) · [Versions by epoch](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity-types/src/version.rs)

## 7. Conformance cases and results

The files `examples/Token.luc` and `examples/Fallback.luc` fix the source syntax. Their `.clar` files (`examples/token.clar`, `examples/fallback.clar`) are the expected outputs, written by hand; the outputs of the compiler for the six examples are in `examples/clarity/`. The script `verify.py` replays these contracts on a temporary simnet and compares the exact values. It requires Python 3 and Clarinet 4.3.0.

```sh
python3 verify.py
# If the binary is elsewhere
python3 verify.py --clarinet /path/to/clarinet
```

| Scenario run | Observed result |
|---|---|
| New contract, then a zero mint | The counter and the balance are zero. The call returns `(err u101)`. |
| Mint of 12, call through an intermediate contract, mint of 3 | The intermediate call receives `(err u100)`. The final balance is 15 for two mints. |
| Supply cap of 1,000,000 exceeded | VM abort `SupplyOverflow` |
| Option present then absent | `(some u2)` gives 2 with zero calls to the default. `none` gives 9 with one call to the default. |
| Propagation of a response | `(err u45)` comes out without a write. `(ok u7)` allows the following write and comes out as a success. |
| Write followed by the public return `(err u900)` | The write is rolled back. The value read after the call stays 2. |
| Four invalid contracts | Clarinet rejects the write in a read-only function, the ignored intermediate response, the `int/uint` mix and the historical keyword `block-height`. |

**Verification performed.** The set of names of each of the seven versions matches `clarinet docs -c N`. At epoch 4.1, the only target, the script checks 20 successive results, one runtime abort and four analysis rejections. These trials concern the Clarity oracles.

**First compiler criterion.** Parse the two Lucid files, compare the Clarity ASTs obtained with the oracles up to a hygienic renaming, then run the same scenarios on the generated files. The syntax tests must also check the precedence of `?` and `??`, nested `>` in types, the conversion of names, exact names between backticks and the reading of braces in Clarity strings and tuples. To extend coverage, compare on two identically initialised simnets the values, state, ABI and events of the reference and generated contracts. Keep divergences and VM aborts as regression cases. This criterion is checked at each run of `npm test --prefix tests`: `tests/conformance.mjs` compiles the Lucid sources, compares their Clarity AST and ABI with those of the oracles (renaming only the `match` binder, which the oracles name by hand and the compiler generates as `lucid-opt-N`), and replays the same 20 scenarios, events and supply cap on both. The corpus applies the same comparison to eight ported real contracts ([docs/testing.md](docs/testing.md)).

## Design note: StxScript

StxScript shows the value of writing types and familiar operations before producing a readable Clarity file. Its project documents partial coverage. In the revision `6a9ed6f` of the generator examined, the default operator emits `default-to`. This decision changes the expected behaviour of a lazy `??` when the default writes to the state or fails. Lucid defines this operator with `match` and provides a contract that measures the number of executions of the default. StxScript remains a source of inspiration for the syntax. Lucid's generator is implemented in Rust. [StxScript project](https://github.com/cryptuon/stxscript) · [Generator examined](https://github.com/cryptuon/stxscript/blob/6a9ed6f6cbce8e555d4f1b170ce8dae6c5cc9c73/stxscript/clarity_generator.py) · [Clarity implementation of the operations](https://github.com/stacks-network/stacks-core/blob/4.1.0/clarity/src/vm/functions/mod.rs)
