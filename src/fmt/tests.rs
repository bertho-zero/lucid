use super::*;
use crate::{compile, modules, names, Parsed};
use std::path::{Path, PathBuf};

fn formatted(src: &str) -> String {
    match format(src) {
        Ok(out) => out,
        Err(e) => panic!("{src}\n{e:?}"),
    }
}
// `src` formats to `expected`, which formats to itself.
fn check(src: &str, expected: &str) {
    let out = formatted(src);
    assert_eq!(
        out, expected,
        "\n--- formatted:\n{out}\n--- expected:\n{expected}"
    );
    assert_eq!(formatted(expected), expected, "not idempotent:\n{expected}");
}

// ---- The rules ----

#[test]
fn spaces_indentation_and_blank_lines() {
    // Spaces around operators and after commas, four spaces per level, one blank line at most
    // between items and none after `{` or before `}`, `@allow` on its own line, `@name` before
    // what it names, a trailing comma removed from a list that fits.
    check(
        r#"// Indentation, spacing, blank lines, attributes.


import {Quote,ERR_X as ERR_Y,} from "./types/Sale.luc";
import coin from .clarity_coin;
@allow(unwrap-panic,unused-binding)
contract Example{

  const OWNER=tx.sender;



  @name("total-amount")   state total:uint=0;
  map balances:Map<principal,uint>;
  struct Entry{owner:principal,amount:uint,}
  public fn f(@name("principal") who:principal):Result<uint,uint>{
      let a=balances[who]??0;
      let b = - 5;
      total=a+1;
      return ok(a);

  }

}


"#,
        r#"// Indentation, spacing, blank lines, attributes.

import { Quote, ERR_X as ERR_Y } from "./types/Sale.luc";
import coin from .clarity_coin;
@allow(unwrap-panic, unused-binding)
contract Example {
    const OWNER = tx.sender;

    @name("total-amount") state total: uint = 0;
    map balances: Map<principal, uint>;
    struct Entry { owner: principal, amount: uint }
    public fn f(@name("principal") who: principal): Result<uint, uint> {
        let a = balances[who] ?? 0;
        let b = -5;
        total = a + 1;
        return ok(a);
    }
}
"#,
    );
}

#[test]
fn a_block_of_statements_breaks_and_a_block_of_one_value_fits_on_its_line() {
    // A function body and a block of statements break; a branch of one value stays on
    // its line when the chain fits; `match` breaks, one arm per line.
    check(
        r#"contract Blocks {
    trait feed { fn price(asset: uint): Result<uint, uint>; fn name(): Ascii<8>; }
    readonly fn one(): uint { return 1; }
    readonly fn value(a: uint): uint { a + 1 }
    public fn guard(a: uint): Result<uint, uint> {
        if a == 0 { return err(1); }
        if a > 5 {} else { print(a); }
        let v = if a > 1 { a } else { 0 };
        let w = if a > 1 { a } else if a > 100000 { a * 2 } else if a > 10000000000 { a * 3 } else { 0 };
        if a > 1 && a < 1000000000000000000 && a != 77777777777777777 && a != 88888888888888888888 { print(a); }
        let o = match some(a) { some(x) => x, none => 0 };
        match some(a) { some(x) => { print(x); }, none => { print(0); } }
        let p = match some(a) { some(x) => { x }, none => 0 };
        return ok(v + w + o + p);
    }
}
"#,
        r#"contract Blocks {
    trait feed {
        fn price(asset: uint): Result<uint, uint>;
        fn name(): Ascii<8>;
    }
    readonly fn one(): uint {
        return 1;
    }
    readonly fn value(a: uint): uint {
        a + 1
    }
    public fn guard(a: uint): Result<uint, uint> {
        if a == 0 {
            return err(1);
        }
        if a > 5 {} else {
            print(a);
        }
        let v = if a > 1 { a } else { 0 };
        let w = if a > 1 {
            a
        } else if a > 100000 {
            a * 2
        } else if a > 10000000000 {
            a * 3
        } else {
            0
        };
        if a > 1 && a < 1000000000000000000 && a != 77777777777777777 && a != 88888888888888888888 {
            print(a);
        }
        let o = match some(a) {
            some(x) => x,
            none => 0,
        };
        match some(a) {
            some(x) => {
                print(x);
            },
            none => {
                print(0);
            },
        }
        let p = match some(a) {
            some(x) => { x },
            none => 0,
        };
        return ok(v + w + o + p);
    }
}
"#,
    );
}

#[test]
fn long_lines_break_at_their_lists_and_operators() {
    // Parameters, arguments, tuples and conditions break when the line exceeds 100 columns, with a
    // trailing comma; the last argument breaks alone; a type stays on one line
    // but a struct and a long return type; a chain breaks before its operators, and
    // `{` goes on its own line after a condition that breaks.
    check(
        r#"contract Breaks {
    public fn transfer(amount: uint, sender: principal, recipient: principal, memo: Buff<34>?): Result<bool, uint> {
        if amount > 1 && amount < 1000000000000000000 && sender != recipient && recipient != tx.sender { print(amount); }
        require(amount > 1000000000000000 || sender == contract.caller || recipient == tx.sender, err(1));
        let total = amount ?? 0 + 1000000000000000000000000000 + 2000000000000000000000000000000;
        let x = memo ?? return err(ERR_SOME_VERY_LONG_ERROR_CONSTANT_NAME_FOR_THE_TEST_OF_BREAKS);
        print({ topic: "transfer", amount: amount, sender: sender, recipient: recipient, memo: memo });
        return ok(if amount > 1000000000000000000000000000000 { sender == recipient } else { false });
    }
    readonly fn context(): { sender: principal, caller: principal, sponsor: principal?, height: uint, time: uint } {
        return { sender: tx.sender, caller: contract.caller, sponsor: tx.sponsor, height: block.height, time: block.time };
    }
    readonly fn pair(a: uint, b: uint, c: uint, d: uint): Result<{ a: uint, b: uint, c: uint }, uint> {
        return ok({ a: a, b: b, c: c });
    }
    struct Proposal { script: principal, approvals: List<principal, 20>, executed: bool, created_at: uint }
    type Big = { first_field: uint, second_field: principal, third_field: bool, fourth: Buff<32> };
    public fn scope(amount: uint, to: principal): Result<bool, uint> {
        let r = as contract with stx(amount) { stx.transfer(amount, contract.self, to)? }?;
        as contract with stx(amount) { stx.transfer(amount, contract.self, to)?; }?;
        let v = restrict assets of to with stx(amount) { stx.transfer(amount, to, contract.self)? } ?? return err(1);
        return ok(r);
    }
}
"#,
        r#"contract Breaks {
    public fn transfer(
        amount: uint,
        sender: principal,
        recipient: principal,
        memo: Buff<34>?,
    ): Result<bool, uint> {
        if amount > 1
            && amount < 1000000000000000000
            && sender != recipient
            && recipient != tx.sender
        {
            print(amount);
        }
        require(
            amount > 1000000000000000 || sender == contract.caller || recipient == tx.sender,
            err(1),
        );
        let total = amount ?? 0 + 1000000000000000000000000000 + 2000000000000000000000000000000;
        let x = memo ?? return err(ERR_SOME_VERY_LONG_ERROR_CONSTANT_NAME_FOR_THE_TEST_OF_BREAKS);
        print({
            topic: "transfer",
            amount: amount,
            sender: sender,
            recipient: recipient,
            memo: memo,
        });
        return ok(if amount > 1000000000000000000000000000000 {
            sender == recipient
        } else {
            false
        });
    }
    readonly fn context(): {
        sender: principal,
        caller: principal,
        sponsor: principal?,
        height: uint,
        time: uint,
    } {
        return {
            sender: tx.sender,
            caller: contract.caller,
            sponsor: tx.sponsor,
            height: block.height,
            time: block.time,
        };
    }
    readonly fn pair(
        a: uint,
        b: uint,
        c: uint,
        d: uint,
    ): Result<{ a: uint, b: uint, c: uint }, uint> {
        return ok({ a: a, b: b, c: c });
    }
    struct Proposal {
        script: principal,
        approvals: List<principal, 20>,
        executed: bool,
        created_at: uint,
    }
    type Big = { first_field: uint, second_field: principal, third_field: bool, fourth: Buff<32> };
    public fn scope(amount: uint, to: principal): Result<bool, uint> {
        let r = as contract with stx(amount) { stx.transfer(amount, contract.self, to)? }?;
        as contract with stx(amount) {
            stx.transfer(amount, contract.self, to)?;
        }?;
        let v = restrict assets of to with stx(amount) { stx.transfer(amount, to, contract.self)? }
            ?? return err(1);
        return ok(r);
    }
}
"#,
    );
}

#[test]
fn comments_and_blank_lines_keep_their_place() {
    // A comment on its own line stays on its own line, one at the end of a line stays there, one
    // glued to a token stays before it; blank lines between statements are kept; a `clarity`
    // block and a string over two lines are written as is; `>=` after a type is `> =`.
    check(
        r#"/* A file header,
   over two lines. */

/// The contract.
@allow(unwrap-panic) // why
// between @allow and contract
contract Comments {
    /// The owner.
    const OWNER = tx.sender;   // aligned before
    const X: Buff<2>= 0x0102;
    struct S { a: uint, /* mid */ b: uint, }
    struct L {
        // leading field
        a: uint, // trailing field
        b: uint
        // after the last field
    }
    clarity {
        (define-read-only (raw)
             u1) ;; written as is
    }

    readonly fn thing(p: uint): uint {
        // first

        let a = p // after p
            + 1;
        /* glued */ let b = a;

        // before return
        return a + /* mid */ b; // after return
        // after the last statement
    }
    public fn f(a: uint): Result<bool, uint> {
        if a > 1 {
            return err(1);
        }
        // before else
        else {
            print(a);
        }
        let t = { a: 1, // field
            b: 2 };
        let l = [1, 2, /* three */ 3,];
        let c = g(a /* inside */);
        let s = "two
lines";
        let n = clarity<uint> { (+ u1
            u2) };
        return ok(true);
    }
    private fn g(a: uint): uint {
        return a;
    }
    // at the end of the contract
}
// at the end of the file
"#,
        r#"/* A file header,
   over two lines. */

/// The contract.
@allow(unwrap-panic) // why
// between @allow and contract
contract Comments {
    /// The owner.
    const OWNER = tx.sender; // aligned before
    const X: Buff<2> = 0x0102;
    struct S { a: uint, /* mid */ b: uint }
    struct L {
        // leading field
        a: uint, // trailing field
        b: uint,
        // after the last field
    }
    clarity {
        (define-read-only (raw)
             u1) ;; written as is
    }

    readonly fn thing(p: uint): uint {
        // first

        let a = p // after p
            + 1;
        /* glued */ let b = a;

        // before return
        return a + /* mid */ b; // after return
        // after the last statement
    }
    public fn f(a: uint): Result<bool, uint> {
        if a > 1 {
            return err(1);
        }
        // before else
        else {
            print(a);
        }
        let t = {
            a: 1, // field
            b: 2,
        };
        let l = [1, 2, /* three */ 3];
        let c = g(a /* inside */);
        let s = "two
lines";
        let n = clarity<uint> { (+ u1
            u2) };
        return ok(true);
    }
    private fn g(a: uint): uint {
        return a;
    }
    // at the end of the contract
}
// at the end of the file
"#,
    );
}

#[test]
fn comments_in_awkward_places() {
    // Comments in parameters, around operators, in empty blocks, between the branches of an
    // `if`, after a block, before a closing bracket.
    check(
        r#"contract T3 {
    public fn g(x: uint?, // p1
        y: uint /* p2 */): Result<uint, uint> {
        let v = x ?? /* why */ return err(1);
        let w = x
            // fallback
            ?? 0;
        if let some(z) = x { /* empty-ish */ }
        if x.is_none() {
        } else if y > 2 { print(y); } /* after chain */
        let k = if y > 1 { 1 } /* between */ else { 2 };
        let e = [ /* nothing */ ];
        /*
         * multi-line
         * block comment
         */
        let q = 1; /* trailing
                      multi-line */
        let r = { /* first */ a: 1 };
        return ok(v /* inside */);
    }
    readonly fn h(): bool {
        return true; } // after brace
}
// no newline at end
"#,
        r#"contract T3 {
    public fn g(
        x: uint?, // p1
        y: uint, /* p2 */
    ): Result<uint, uint> {
        let v = x ?? /* why */ return err(1);
        let w = x
            // fallback
            ?? 0;
        if let some(z) = x {
            /* empty-ish */
        }
        if x.is_none() {} else if y > 2 {
            print(y);
        } /* after chain */
        let k = if y > 1 { 1 } /* between */ else { 2 };
        let e = [/* nothing */];
        /*
         * multi-line
         * block comment
         */
        let q = 1; /* trailing
                      multi-line */
        let r = { /* first */ a: 1 };
        return ok(v /* inside */);
    }
    readonly fn h(): bool {
        return true;
    } // after brace
}
// no newline at end
"#,
    );
}

#[test]
fn a_parenthesis_that_spans_lines_holds_its_content_one_level_deeper() {
    // v0.14, E13. A parenthesis that does not fit, or that holds a comment on its own line or at
    // the end of a line, breaks as the arguments of a call: its content one level deeper, a chain
    // there with its operators at the indentation of its first operand, `)` on its own line; a
    // glued block comment does not break it. After a parenthesis that a comment breaks, an
    // operator follows `)`; so does the `{` of a condition that starts with a parenthesis
    // (`) {`). An index breaks the same way; a `match` between parentheses breaks alone, unless
    // a comment ends it, which would then stand after `)`; a chain that holds an `if` broken by
    // its statements breaks before its operators, as it did.
    check(
        r#"contract Parens {
    readonly fn shape(version: Buff<1>, size: uint, o: uint?): bool {
        // E13: a comment before each operand.
        let provable = (
            // p2pkh
            version == 0x00
            // p2wpkh
            || version == 0x04) && size == 20;
        // Nested, a comment before the first operand of each.
        let nested = (
            // either
            (
                // the first
                version == 0x00 || version == 0x04)
            && size == 20) || size == 32;
        // A comment after the last operand, before `)`.
        let after = (version == 0x00 || version == 0x04
            // no other version
        ) && size == 20;
        // A comment at the end of an operand line.
        let trailing = (version == 0x00 // p2pkh
            || version == 0x04 // p2wpkh
        ) && size == 20;
        // Short enough for one line without its comment, broken by it.
        let short = (
            // only one
            size) + 1;
        // Glued block comments do not break it.
        let glued = (/* the */ size /* only */) + 1;
        // Long: broken by its width alone, its operators at the indentation of the first.
        let long = (version == 0x00000000000000000000 || version == 0x04000000000000000000000000 || version == 0x05) && size == 20;
        // A comment that ends the line of `(`.
        let open = ( // either
            version == 0x00 || version == 0x04) && size == 20;
        // The condition of an `if`, the subject of a `match`: `) {`.
        if (
            // p2pkh
            version == 0x00
            // p2wpkh
            || version == 0x04) {
            return size == 20;
        }
        require((
            // p2pkh
            version == 0x00
            // p2wpkh
            || version == 0x04) && size == 20, ERR_SHAPE);
        let n = match (o // the amount
        ) { some(v) => v, none => 0 };
        // An index; a `match` between parentheses breaks alone, unless a comment ends it.
        let i = sizes[ // the version
            version];
        let m = (match o { some(v) => v, none => 0 }) + n;
        let c = (match o { some(v) => v, none => 0 } // the amount
        ) + n;
        let s = size + (if version == 0x00 { print(size); 20 } else { 32 });
        if (version == 0x00) { return true; }
        return provable && nested;
    }
}
"#,
        r#"contract Parens {
    readonly fn shape(version: Buff<1>, size: uint, o: uint?): bool {
        // E13: a comment before each operand.
        let provable = (
            // p2pkh
            version == 0x00
            // p2wpkh
            || version == 0x04
        ) && size == 20;
        // Nested, a comment before the first operand of each.
        let nested = (
            // either
            (
                // the first
                version == 0x00 || version == 0x04
            ) && size == 20
        ) || size == 32;
        // A comment after the last operand, before `)`.
        let after = (
            version == 0x00 || version == 0x04
            // no other version
        ) && size == 20;
        // A comment at the end of an operand line.
        let trailing = (
            version == 0x00 // p2pkh
            || version == 0x04 // p2wpkh
        ) && size == 20;
        // Short enough for one line without its comment, broken by it.
        let short = (
            // only one
            size
        ) + 1;
        // Glued block comments do not break it.
        let glued = (/* the */ size /* only */) + 1;
        // Long: broken by its width alone, its operators at the indentation of the first.
        let long = (
            version == 0x00000000000000000000
            || version == 0x04000000000000000000000000
            || version == 0x05
        )
            && size == 20;
        // A comment that ends the line of `(`.
        let open = ( // either
            version == 0x00 || version == 0x04
        ) && size == 20;
        // The condition of an `if`, the subject of a `match`: `) {`.
        if (
            // p2pkh
            version == 0x00
            // p2wpkh
            || version == 0x04
        ) {
            return size == 20;
        }
        require(
            (
                // p2pkh
                version == 0x00
                // p2wpkh
                || version == 0x04
            ) && size == 20,
            ERR_SHAPE,
        );
        let n = match (
            o // the amount
        ) {
            some(v) => v,
            none => 0,
        };
        // An index; a `match` between parentheses breaks alone, unless a comment ends it.
        let i = sizes[ // the version
            version
        ];
        let m = (match o {
            some(v) => v,
            none => 0,
        }) + n;
        let c = (
            match o {
                some(v) => v,
                none => 0,
            } // the amount
        ) + n;
        let s = size
            + (if version == 0x00 {
                print(size);
                20
            } else {
                32
            });
        if (version == 0x00) {
            return true;
        }
        return provable && nested;
    }
}
"#,
    );
}

#[test]
fn an_allow_before_a_declaration_stands_on_its_own_line() {
    // Before a constant, a map or a token as before a function; `@name` stays before the name.
    check(
        "contract E{\n  @allow(unwrap-panic)   @name(\"max-x\") const MAX=some(1u)!;\n\
         @allow(clarinet:unused_map) map m:Map<uint,uint>;\n  @allow(clarinet:unused_token)token t:Fungible;\n}\n",
        "contract E {\n    @allow(unwrap-panic)\n    @name(\"max-x\") const MAX = some(1u)!;\n    \
         @allow(clarinet:unused_map)\n    map m: Map<uint, uint>;\n    @allow(clarinet:unused_token)\n    \
         token t: Fungible;\n}\n",
    );
}

#[test]
fn token_declarations() {
    // `token` and its kind (v0.23): one space after the keyword and the colon, none inside the
    // chevrons; the type of the identifiers of a non-fungible token laid out as any type.
    check(
        "contract T {\n    token  silver:Fungible ;\n    token gold : Fungible<MAX_SUPPLY>;\n    \
         @name(\"Art\")   token art:NonFungible< {id:uint,  serial :Buff<4>} >;\n    \
         const MAX_SUPPLY = 5u;\n}\n",
        "contract T {\n    token silver: Fungible;\n    token gold: Fungible<MAX_SUPPLY>;\n    \
         @name(\"Art\") token art: NonFungible<{ id: uint, serial: Buff<4> }>;\n    \
         const MAX_SUPPLY = 5u;\n}\n",
    );
}

#[test]
fn imports_attributes_and_lists() {
    // An import of several items and a long `@allow` break like a list; an import of one item
    // stays on its line; a long list breaks one item per line; an operator after a `match`
    // follows its `}`; `a!=b` is `a != b`; a tuple after `=>`, and a spread written last (v0.14).
    check(
        r#"import { a_very_long_name_one, a_very_long_name_two, a_very_long_name_three, FOUR } from "./lib/File.luc";
import { sip_010_trait as Sip010 } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
@allow(clarinet:unused_data_var, clarinet:unused_map, clarinet:unused_token, clarinet:unnecessary_tuple)
contract Lists implements Sip010 {
    token   coin :Fungible< 1_000_000 >;
    public fn f(o: uint?, who: principal): Result<uint, uint> {
        let v = match o { some(a) => some(a), none => none } ?? return err(1);
        let w = [1,2,3,];
        let long_list = [100000000, 200000000, 300000000, 400000000, 500000000, 600000000, 700000000];
        log(who, v, { first: 1000000000, second: 2000000000, third: 3000000000, fourth: 400000000 });
        let s = { ...base(), first: 1 };
        let t = { topic:"x",...s, };
        let u = match o { some(a) => {first:a,...s}, none => {...s,first:0} };
        let d = a!=b;
        return ok(v);
    }
}
"#,
        r#"import {
    a_very_long_name_one,
    a_very_long_name_two,
    a_very_long_name_three,
    FOUR,
} from "./lib/File.luc";
import { sip_010_trait as Sip010 } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
@allow(
    clarinet:unused_data_var,
    clarinet:unused_map,
    clarinet:unused_token,
    clarinet:unnecessary_tuple,
)
contract Lists implements Sip010 {
    token coin: Fungible<1_000_000>;
    public fn f(o: uint?, who: principal): Result<uint, uint> {
        let v = match o {
            some(a) => some(a),
            none => none,
        } ?? return err(1);
        let w = [1, 2, 3];
        let long_list = [
            100000000,
            200000000,
            300000000,
            400000000,
            500000000,
            600000000,
            700000000,
        ];
        log(who, v, {
            first: 1000000000,
            second: 2000000000,
            third: 3000000000,
            fourth: 400000000,
        });
        let s = { ...base(), first: 1 };
        let t = { topic: "x", ...s };
        let u = match o {
            some(a) => { first: a, ...s },
            none => { ...s, first: 0 },
        };
        let d = a != b;
        return ok(v);
    }
}
"#,
    );
}

#[test]
fn files_without_declarations_line_endings_and_empty_bodies() {
    // An empty file stays empty; a file of comments keeps them; the file ends with one line
    // break; a CRLF file is written with LF, and the spaces at the end of a comment go.
    check("", "");
    check("// only\n\n\n// comments", "// only\n\n// comments\n");
    check("contract E {}", "contract E {}\n");
    check("contract E {\n\n\n}\n", "contract E {}\n");
    check(
        "contract E {\r\n    // crlf   \r\n    readonly fn a(): uint { return 1; }\r\n}\r\n",
        "contract E {\n    // crlf\n    readonly fn a(): uint {\n        return 1;\n    }\n}\n",
    );
}
#[test]
fn the_code_run_at_deployment_is_laid_out_as_a_function_body() {
    // `init {` at the indentation of declarations, its statements one per line, `init {}` when
    // empty; a function named `init` stays a function.
    check(
        "contract E {\n  state n:uint=0;\n@allow(unwrap-panic)  init   {n=1;let _=init();\n\n\n  print(n);}\n\
         private fn init():Result<bool,uint>{return ok(true);}\n}",
        "contract E {\n    state n: uint = 0;\n    @allow(unwrap-panic)\n    init {\n        n = 1;\n        \
         let _ = init();\n\n        print(n);\n    }\n    private fn init(): Result<bool, uint> {\n        \
         return ok(true);\n    }\n}\n",
    );
    check("contract E { init{ } }", "contract E {\n    init {}\n}\n");
}
#[test]
fn a_source_the_parser_refuses_is_not_formatted() {
    // The parser's diagnostic, as `lucidc` gives it: a name it refuses, a syntax error.
    for src in [
        "contract Bad {\n    readonly fn getBalance(): uint { return 1; }\n}\n",
        "contract Bad {\n    readonly fn f(): uint { return 1 }\n}\n",
        "contract Bad { /* open",
    ] {
        let expected = crate::parser::Parser::parse(src).err().expect(src);
        match format(src) {
            Err(Error::Refused(mut errors)) => {
                let e = errors.remove(0);
                assert_eq!((e.at, e.message), (expected.at, expected.message), "{src}")
            }
            other => panic!("{src}: {other:?}"),
        }
    }
}

#[test]
fn the_check_compares_the_tokens_but_the_trailing_commas() {
    let of = |texts: &[&str]| -> Vec<(ast::At, ast::At, String)> {
        texts.iter().map(|t| (0, 0, t.to_string())).collect()
    };
    let compared = |texts: &[&str]| tokens(&of(texts)).join(" ");
    // A comma before a closing bracket is the only token the formatter adds or removes.
    assert_eq!(compared(&["f", "(", "a", ",", ")"]), "f ( a )");
    assert_eq!(compared(&["{", "a", ":", "1", ",", "}"]), "{ a : 1 }");
    assert_eq!(compared(&["[", "a", ",", "b", "]"]), "[ a , b ]");
    // Any other difference is one.
    assert_ne!(compared(&["a", ",", "b"]), compared(&["a", "b"]));
}

// ---- The repository ----

// Every `.luc` of the repository, but those of `node_modules`, `build` and `target`.
pub(crate) fn sources() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("a folder of the repository")
            .map(|e| e.expect("an entry").path())
            .collect();
        entries.sort();
        for path in entries {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if !matches!(name, "node_modules" | "build" | "target") && !name.starts_with('.') {
                    walk(&path, out);
                }
            } else if name.ends_with(".luc") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = vec![];
    for dir in ["examples", "corpus", "tests"] {
        walk(&root.join(dir), &mut out);
    }
    out
}
// The source with every run of spaces and line breaks that holds no blank line made one space;
// a line break next to a comment stays, as it decides where the comment stands.
fn respaced(src: &str) -> String {
    let mut reader = syntax::Reader::new(src).expect("lexed");
    reader.file().expect("read");
    let mut out = String::new();
    let mut from = 0;
    for (at, end, _) in &reader.tokens {
        let gap = &src[from..*at];
        // Spaces and comments, in order.
        let mut pieces: Vec<(bool, &str)> = vec![];
        let mut i = 0;
        while i < gap.len() {
            let rest = &gap[i..];
            let len = if rest.starts_with("//") {
                rest.find('\n').unwrap_or(rest.len())
            } else if rest.starts_with("/*") {
                syntax::block_end(gap, i) - i
            } else {
                rest.find(|c: char| !c.is_ascii_whitespace())
                    .unwrap_or(rest.len())
            };
            pieces.push((rest.starts_with('/'), &rest[..len]));
            i += len;
        }
        for (k, (comment, text)) in pieces.iter().enumerate() {
            if *comment {
                out.push_str(text);
                continue;
            }
            let near =
                (k > 0 && pieces[k - 1].0) || pieces.get(k + 1).is_some_and(|p| p.0) || from == 0;
            out.push_str(match text.matches('\n').count() {
                0 => " ",
                1 if near => "\n",
                1 => " ",
                _ => "\n\n",
            });
        }
        out.push_str(&src[*at..*end]);
        from = *end;
    }
    out
}
// The tokens of `text` but its trailing commas, which the formatter adds or removes.
fn kept_tokens(text: &str) -> Vec<(ast::At, ast::At, String)> {
    let mut reader = syntax::Reader::new(text).expect("lexed");
    reader.file().expect("read");
    let mut out: Vec<(ast::At, ast::At, String)> = vec![];
    for t in reader.tokens {
        if matches!(t.2.as_str(), ")" | "]" | "}") && out.last().is_some_and(|l| l.2 == ",") {
            out.pop();
        }
        out.push(t);
    }
    out
}
// Where the byte `at` stands among the tokens: the token that holds it and the offset in it, or
// the token it precedes.
fn token_place(tokens: &[(ast::At, ast::At, String)], at: usize) -> String {
    match tokens
        .iter()
        .position(|(start, end, _)| *start <= at && at <= *end)
    {
        Some(i) => format!("token {i}+{}", at - tokens[i].0),
        None => format!(
            "before token {}",
            tokens
                .iter()
                .position(|(start, ..)| *start > at)
                .unwrap_or(tokens.len())
        ),
    }
}
// What the compiler says of `text`, read as the file `path`, without Clarinet: the Clarity and
// the warnings, or the errors; each position as a place among the tokens, and `line N` in a
// message as `line _`, since both follow the layout.
fn front_end(path: &Path, text: &str) -> (bool, Vec<String>) {
    let tokens = kept_tokens(text);
    let place = |file: &Path, at: usize, line: usize| {
        if file == path {
            token_place(&tokens, at)
        } else {
            format!("{}:{line}", file.display())
        }
    };
    let lines = |message: &str| {
        let mut out = String::new();
        let mut rest = message;
        while let Some(i) = rest.find("line ") {
            out.push_str(&rest[..i + 5]);
            rest = rest[i + 5..].trim_start_matches(|c: char| c.is_ascii_digit());
            out.push('_');
        }
        out + rest
    };
    let diagnostics = |failure: crate::Failure| -> Vec<String> {
        failure
            .0
            .iter()
            .map(|d| match &d.location {
                Some(l) => format!(
                    "{} {}..{}: {}",
                    place(&l.file, l.start.offset, l.start.line),
                    place(&l.file, l.end.offset, l.end.line),
                    l.file.display(),
                    lines(&d.message)
                ),
                None => lines(&d.message),
            })
            .collect()
    };
    let mut modules = modules::Modules::default();
    let module = match modules.contract(path, text) {
        Ok(module) => module,
        Err(failure) => return (false, diagnostics(failure)),
    };
    let parsed = Parsed {
        name: names::label(&module.name.text),
        path: path.to_owned(),
        source: text.to_owned(),
        module,
        entry: None,
        tested: None,
    };
    match compile(vec![parsed], &[], 7, None, &modules, 1) {
        Ok(contracts) => {
            let c = &contracts[0];
            let mut out = vec![c.built.program.text.clone()];
            out.extend(c.warnings.iter().map(|w| {
                let range = format!(
                    "{}..{}",
                    token_place(&tokens, w.at),
                    token_place(&tokens, w.end)
                );
                format!("warning {range}: {}", lines(&w.message))
            }));
            (true, out)
        }
        Err(failure) => (false, diagnostics(failure)),
    }
}
// Every source of the repository that the parser accepts is formatted, and the formatter keeps
// its promises on it: the check of `format` passes, a second run changes nothing, the result
// does not depend on the layout of the source, and the compiler says the same of the source and
// of its formatted text, Clarity, warnings and errors, at the same tokens. A source that the
// parser refuses is not formatted, with the parser's diagnostic.
#[test]
fn every_source_of_the_repository_is_formatted_without_changing_what_it_means() {
    let files = sources();
    let mut faults = vec![];
    let (mut formatted_count, mut refused, mut compiled) = (0, 0, 0);
    for path in &files {
        let src = std::fs::read_to_string(path).expect("a source");
        let name = path.display();
        let out = match format(&src) {
            Ok(out) => out,
            Err(Error::Refused(mut errors)) => {
                let e = errors.remove(0);
                let parsed = crate::parser::Parser::parse(&src).err().expect("refused");
                assert_eq!((parsed.at, parsed.message), (e.at, e.message), "{name}");
                refused += 1;
                continue;
            }
            Err(Error::Internal(m)) => {
                faults.push(format!("{name}: {m}"));
                continue;
            }
        };
        formatted_count += 1;
        match format(&out) {
            Ok(again) if again == out => {}
            _ => faults.push(format!("{name}: a second run changes the text")),
        }
        match format(&respaced(&src)) {
            Ok(other) if other == out => {}
            _ => faults.push(format!(
                "{name}: the result depends on the layout of the source"
            )),
        }
        let before = front_end(path, &src);
        let after = front_end(path, &out);
        if before != after {
            let (a, b) = before
                .1
                .iter()
                .zip(&after.1)
                .find(|(a, b)| a != b)
                .map_or((String::new(), String::new()), |(a, b)| {
                    (a.clone(), b.clone())
                });
            faults.push(format!(
                "{name}: the compiler says otherwise of the formatted text:\n  {a}\n  {b}"
            ));
        }
        compiled += usize::from(before.0);
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(
        formatted_count >= 390 && refused >= 80,
        "{formatted_count} formatted, {refused} refused"
    );
    assert!(compiled >= 50, "{compiled} compiled without Clarinet");
}
