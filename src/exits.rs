// The error constants that each function of a contract can return (v0.13, step 13d-3), for the
// `@error` lists of doc comments (docs.rs, `doc-errors`), the reference of the contract and the
// hover (reference.rs, v0.21).
//
// A function returns an error constant `C`, a constant whose value is `err(…)` (docs.rs,
// `Scope`), when `C` is an exit value of its body: the error of `require(c, C)`, of
// `x ?? return C`, of `return C`, the value of the body or of one of its branches; or when it
// returns or propagates the response of another function of the contract that does
// (`g(…)?`, `return g(…)`, `xs.fold(g, …)?`). The errors of native operations
// (`ft-transfer?`…) and of other contracts are not constants of the contract: they are left
// out. An exit `err(C)`, where `C` is a constant that holds an integer (`const C = 100;`, the
// style of the Clarity that `lucidc import` converts), returns the error code `C`, which the
// reference lists; `doc-errors` reads it as an error that no constant names. The set is complete
// when every exit value is understood; an exit whose error the compiler cannot name (`err(e)`
// rebuilt by a `match`, a binding that holds a response, a `clarity` block) leaves it open: it
// may hold more constants than those found.
use crate::ast::*;
use crate::docs::Scope;
use crate::typer::Typed;
use crate::types::Ty;
use std::collections::BTreeMap;

// Where a function returns a constant: the start of the exit (`require(…)`, `return …`,
// `g(…)?`…), and the function of the contract through which it comes, if the exit is a call.
#[derive(Clone, Debug)]
pub struct Exit {
    pub at: At,
    pub through: Option<String>,
}
// The error constants of a function and its error codes, each with its first exit in the source,
// and whether the set is complete: every exit an error constant, an error code, or no error.
#[derive(Clone, Debug, Default)]
pub struct ErrorSet {
    pub constants: BTreeMap<String, Exit>,
    pub codes: BTreeMap<String, Exit>,
    pub complete: bool,
}
impl ErrorSet {
    // Whether every error is an error constant, as `doc-errors` compares an `@error` list: an
    // error code is an error that no constant names.
    pub fn named(&self) -> bool {
        self.complete && self.codes.is_empty()
    }
}

// The error sets of the functions of `module`, by Lucid name. `scope`: whether a constant, by its
// name in the source, is an error constant, or holds an error code.
pub fn sets(module: &Module, typed: &Typed, scope: &Scope) -> BTreeMap<String, ErrorSet> {
    let mut functions = BTreeMap::new();
    // Those of its source, and the copies of the functions of a module (v0.23), whose errors a
    // function of the contract returns when it passes their response on.
    for d in &module.decls {
        if let DeclKind::Fn(_, n, _, _, body) = &d.kind {
            functions.insert(n.text.clone(), body);
        }
    }
    let mut sets = Sets {
        typed,
        scope,
        functions,
        done: BTreeMap::new(),
        visiting: vec![],
    };
    let names: Vec<String> = sets.functions.keys().cloned().collect();
    for name in names {
        sets.of(&name);
    }
    sets.done
}

struct Sets<'a> {
    typed: &'a Typed,
    scope: &'a Scope,
    functions: BTreeMap<String, &'a Block>,
    done: BTreeMap<String, ErrorSet>,
    visiting: Vec<String>,
}
// The exits of one function: the constants and the codes it returns itself, the functions whose
// errors it returns, and whether an exit is not understood.
#[derive(Default)]
struct Found {
    constants: Vec<(String, Exit)>,
    codes: Vec<(String, Exit)>,
    calls: Vec<(String, At)>,
    open: bool,
}
impl<'a> Sets<'a> {
    fn of(&mut self, name: &str) -> ErrorSet {
        if let Some(set) = self.done.get(name) {
            return set.clone();
        }
        // A cycle of calls is refused before the warnings; should one be met, the set is open.
        if self.visiting.iter().any(|v| v == name) {
            return ErrorSet::default();
        }
        let Some(body) = self.functions.get(name).copied() else {
            return ErrorSet::default();
        };
        self.visiting.push(name.to_owned());
        let mut found = Found::default();
        self.block(body, &mut found);
        if body.end == End::Value {
            self.value(&body.tail, &mut found, None);
        }
        let mut set = ErrorSet {
            constants: BTreeMap::new(),
            codes: BTreeMap::new(),
            complete: !found.open,
        };
        for (constant, exit) in found.constants {
            set.constants.entry(constant).or_insert(exit);
        }
        for (code, exit) in found.codes {
            set.codes.entry(code).or_insert(exit);
        }
        for (callee, at) in found.calls {
            let inner = self.of(&callee);
            set.complete &= inner.complete;
            let through = || Exit {
                at,
                through: Some(callee.clone()),
            };
            for constant in inner.constants.into_keys() {
                set.constants.entry(constant).or_insert_with(through);
            }
            for code in inner.codes.into_keys() {
                set.codes.entry(code).or_insert_with(through);
            }
        }
        self.visiting.pop();
        self.done.insert(name.to_owned(), set.clone());
        set
    }
    // Whether a value of this type may be an error: a response, or a type the checker does not
    // know.
    fn may_fail(&self, e: &Expr) -> bool {
        matches!(self.typed.of(e).shape().0, Ty::Response(..) | Ty::Unknown)
    }
    // A function of the contract that a call names.
    fn function(&self, target: &Expr) -> Option<String> {
        match &target.kind {
            ExprKind::Name(n) if !n.exact && self.functions.contains_key(&n.text) => {
                Some(n.text.clone())
            }
            _ => None,
        }
    }
    // The errors that `e`, a value that leaves the function, can be: an exit value, the value of
    // the body, or the response that `?` propagates. `exit`: where the form that leaves starts,
    // when it is not `e` itself (`require(…)`, `x ?? return e`).
    fn value(&self, e: &Expr, found: &mut Found, exit: Option<At>) {
        use ExprKind::*;
        let at = exit.unwrap_or(e.at);
        match &e.kind {
            Name(n) if !n.exact && self.scope.error(&n.text).is_some() => {
                if self.scope.error(&n.text) == Some(true) {
                    let exit = Exit { at, through: None };
                    found.constants.push((n.text.clone(), exit));
                }
            }
            Branch(_, then, other) => {
                self.tail(then, found);
                self.tail(other, found);
            }
            Match(_, arms, _) => match arms.as_ref() {
                MatchArms::Optional { some, none } => {
                    self.tail(&some.body, found);
                    self.tail(none, found);
                }
                MatchArms::Response { ok, err } => {
                    self.tail(&ok.body, found);
                    self.tail(&err.body, found);
                }
            },
            Call(target, args) => {
                if let Some(g) = self.function(target) {
                    found.calls.push((g, at));
                    return;
                }
                match &target.kind {
                    Name(n) if !n.exact && matches!(n.text.as_str(), "ok" | "some") => {}
                    // `err(C)`, `C` a constant that holds an integer: an error code (v0.21).
                    Name(n) if !n.exact && n.text == "err" => match args.as_slice() {
                        [Expr { kind: Name(c), .. }] if !c.exact && self.scope.code(&c.text) => {
                            let exit = Exit { at, through: None };
                            found.codes.push((c.text.clone(), exit));
                        }
                        // An error that no constant names.
                        _ => found.open = true,
                    },
                    // `xs.fold(g, initial)`: the last response of `g`, or the initial value.
                    Member(_, method) if method.text == "fold" && args.len() == 2 => {
                        match self.function(&args[0]) {
                            Some(g) => found.calls.push((g, at)),
                            None => found.open |= self.may_fail(e),
                        }
                        self.value(&args[1], found, exit);
                    }
                    // Native operations, the functions of other contracts and of traits: their
                    // errors are no constants of this contract.
                    Member(..) | Intrinsic(_) | Path(_) | Namespace(_) => {}
                    _ => found.open |= self.may_fail(e),
                }
            }
            // `x ?? d`: the content of `x`, or `d`.
            Binary(op, _, fallback) if op == "??" => self.value(fallback, found, exit),
            // `?`, `!` or `?? return e` on an asset block whose body ends with a response
            // (v0.18): that response.
            Try(_) | Force(_) | Unwrap(..) if self.typed.carrier(e).is_some() => {
                let scope = self.typed.carrier(e).unwrap();
                self.value(&scope.body.tail, found, exit);
            }
            // An asset block gives the value of its body in `ok`, a response included, or an
            // error code of Clarity.
            Assets(_) | Literal(_) | List(_) | Tuple(_) | Spread(..) | Decode(..) => {}
            _ => found.open |= self.may_fail(e),
        }
    }
    // The value of a branch: its final value, unless it ends with `return` (an exit of its own)
    // or holds instructions only.
    fn tail(&self, b: &Block, found: &mut Found) {
        if b.end == End::Value {
            self.value(&b.tail, found, None);
        }
    }
    // The exits of a block, at any depth: `return`, `require`, `?? return`, `?`.
    fn block(&self, b: &Block, found: &mut Found) {
        for s in &b.stmts {
            match s {
                Stmt::Let(_, _, _, e) | Stmt::Eval(e) => self.expr(e, found),
                Stmt::Store(_, place, _, e) => {
                    self.expr(place, found);
                    self.expr(e, found);
                }
                Stmt::Require(at, test, e) => {
                    self.expr(test, found);
                    self.expr(e, found);
                    self.value(e, found, Some(*at));
                }
                Stmt::If(cond) => self.conditional(cond, found),
                Stmt::Check(_, _, test) => self.expr(test, found),
            }
        }
        if let Some(at) = b.returns {
            self.value(&b.tail, found, Some(at));
        }
        self.expr(&b.tail, found);
    }
    fn conditional(&self, cond: &Cond, found: &mut Found) {
        match &cond.test {
            Test::Bool(test) => self.expr(test, found),
            Test::Let { subject, .. } => self.expr(subject, found),
        }
        self.block(&cond.then, found);
        match &cond.otherwise {
            None => {}
            Some(Else::Block(b)) => self.block(b, found),
            Some(Else::If(next)) => self.conditional(next, found),
        }
    }
    fn expr(&self, e: &Expr, found: &mut Found) {
        use ExprKind::*;
        match &e.kind {
            Namespace(_) | Literal(_) | Path(_) | Intrinsic(_) | Name(_) | Native(..) => {}
            Try(x) => {
                self.value(x, found, Some(e.at));
                self.expr(x, found);
            }
            Unwrap(x, exit) => {
                self.value(exit, found, Some(e.at));
                self.expr(x, found);
                self.expr(exit, found);
            }
            Decode(_, x) | Unary(_, x) | Force(x) | Member(x, _) => self.expr(x, found),
            Index(x, y) | Binary(_, x, y) => {
                self.expr(x, found);
                self.expr(y, found);
            }
            Call(target, args) => {
                self.expr(target, found);
                args.iter().for_each(|x| self.expr(x, found));
            }
            List(items) => items.iter().for_each(|x| self.expr(x, found)),
            Tuple(fields) => fields.iter().for_each(|(_, x)| self.expr(x, found)),
            Spread(base, fields, last) => {
                for x in spread_parts(base, fields, *last) {
                    self.expr(x, found);
                }
            }
            Branch(test, then, other) => {
                self.expr(test, found);
                self.block(then, found);
                self.block(other, found);
            }
            Match(subject, arms, _) => {
                self.expr(subject, found);
                match arms.as_ref() {
                    MatchArms::Optional { some, none } => {
                        self.block(&some.body, found);
                        self.block(none, found);
                    }
                    MatchArms::Response { ok, err } => {
                        self.block(&ok.body, found);
                        self.block(&err.body, found);
                    }
                }
            }
            Assets(asset) => {
                if let Some(owner) = &asset.owner {
                    self.expr(owner, found);
                }
                for a in &asset.allowances {
                    a.args.iter().flatten().for_each(|x| self.expr(x, found));
                }
                self.block(&asset.body, found);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;

    // The error set of each function of a contract body: its constants, with the function they
    // come through, and whether it is complete.
    fn sets_of(body: &str) -> BTreeMap<String, (Vec<String>, bool)> {
        let src = crate::ast::example(body);
        let module = Parser::parse(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let typed = crate::typer::check(&module, None);
        assert!(
            typed.errors.is_empty(),
            "{src}: {}",
            typed.errors[0].message
        );
        sets(&module, &typed, &crate::docs::Scope::of(&module))
            .into_iter()
            .map(|(f, set)| {
                let constants = set
                    .constants
                    .iter()
                    .map(|(c, exit)| match &exit.through {
                        Some(g) => format!("{c} through {g}"),
                        None => c.clone(),
                    })
                    .collect();
                (f, (constants, set.complete))
            })
            .collect()
    }
    fn set(body: &str, function: &str) -> (Vec<String>, bool) {
        sets_of(body)
            .remove(function)
            .unwrap_or_else(|| panic!("no function {function}"))
    }
    const ERRORS: &str = "const ERR_A = err(1); const ERR_B = err(2); const ERR_C = err(3); \
        const ERR_D = err(4); const ERR_SAME = ERR_A; const LIMIT = 10u; \
        state paused: bool = false; map m: Map<uint, uint>; token coin: Fungible;";
    fn with(body: &str) -> String {
        format!("{ERRORS} {body}")
    }
    #[test]
    fn the_exits_of_a_function_give_its_error_constants() {
        // `require`, `?? return`, `return` in a statement `if`, the branches of the final value;
        // a constant that is not an error, and `ok(…)`, are none; another name for an error
        // constant counts under its own name.
        let body = with(
            "public fn f(k: uint, c: bool): Result<uint, uint> {
                require(!paused, ERR_A);
                let v = m[k] ?? return ERR_B;
                if v > LIMIT { return ERR_SAME; }
                return if c { ERR_C } else { ok(v) };
            }",
        );
        assert_eq!(
            set(&body, "f"),
            (
                vec![
                    "ERR_A".into(),
                    "ERR_B".into(),
                    "ERR_C".into(),
                    "ERR_SAME".into()
                ],
                true
            )
        );
        // A `match` of values, the exits in an asset block, `x ?? d` as the final value.
        let body = with(
            "public fn f(o: uint?): Result<uint, uint> {
                as contract with stx(1) { require(!paused, ERR_D); }?;
                return match o { some(v) => ok(v), none => ERR_A };
            }
            public fn g(o: Result<uint, uint>?): Result<uint, uint> { return o ?? ERR_B; }",
        );
        assert_eq!(
            set(&body, "f"),
            (vec!["ERR_A".into(), "ERR_D".into()], true)
        );
        assert_eq!(set(&body, "g").0, ["ERR_B"]);
    }
    #[test]
    fn the_errors_of_another_function_of_the_contract_are_returned_through_it() {
        let body = with(
            "private fn check(who: principal): Result<bool, uint> {
                require(who == tx.sender, ERR_A);
                return ok(true);
            }
            private fn step(x: uint, acc: Result<bool, uint>): Result<bool, uint> {
                require(x > 0, ERR_D);
                return acc;
            }
            public fn propagated(): Result<bool, uint> { check(tx.sender)?; return ok(true); }
            public fn returned(): Result<bool, uint> { return check(tx.sender); }
            public fn folded(xs: List<uint, 3>): Result<bool, uint> {
                return xs.fold(step, ok(true));
            }
            public fn swallowed(): Result<bool, uint> {
                check(tx.sender) ?? return ERR_B;
                let fine = check(tx.sender).is_ok();
                return ok(fine);
            }",
        );
        let sets = sets_of(&body);
        assert_eq!(
            sets["propagated"],
            (vec!["ERR_A through check".into()], true)
        );
        assert_eq!(sets["returned"], (vec!["ERR_A through check".into()], true));
        // The result of `fold` is the last response of `step`, or the initial value.
        assert_eq!(sets["folded"].0, ["ERR_D through step"]);
        assert_eq!(sets["swallowed"], (vec!["ERR_B".into()], true));
        // An asset block whose body ends with a response (v0.18): `?`, `!` and `?? return e`
        // give that response; the block itself, its own error only.
        let body = with(
            "private fn check(): Result<bool, uint> { require(!paused, ERR_A); return ok(true); }
            public fn tried(): Result<bool, uint> { return as contract { check() }?; }
            @allow(unwrap-panic) public fn forced(): Result<bool, uint> {
                return as contract { if paused { ERR_C } else { check() } }!;
            }
            public fn unwrapped(): Result<bool, uint> { return as contract { check() } ?? return ERR_B; }
            public fn whole(): Result<Result<bool, uint>, uint> { return as contract { check() }; }",
        );
        let sets = sets_of(&body);
        assert_eq!(sets["tried"], (vec!["ERR_A through check".into()], true));
        assert_eq!(
            sets["forced"],
            (vec!["ERR_A through check".into(), "ERR_C".into()], true)
        );
        assert_eq!(
            sets["unwrapped"],
            (vec!["ERR_A through check".into(), "ERR_B".into()], true)
        );
        assert_eq!(sets["whole"], (vec![], true));
    }
    #[test]
    fn an_error_that_no_constant_names_leaves_the_set_open() {
        // Native operations and other contracts: their errors are not constants of the
        // contract, and the set stays complete.
        let body = with(
            "public fn native(amount: uint): Result<bool, uint> {
                stx.transfer(amount, tx.sender, contract.self)?;
                coin.transfer(amount, tx.sender, contract.self)?;
                return coin.mint(amount, tx.sender);
            }
            public fn rebuilt(r: Result<uint, uint>): Result<uint, uint> {
                return match r { ok(v) => ok(v), err(e) => err(e) };
            }
            public fn held(r: Result<uint, uint>): Result<uint, uint> {
                let v = r?;
                require(v > 0, ERR_A);
                return ok(v);
            }
            public fn literal(): Result<bool, uint> { return err(7); }
            public fn raw(): Result<bool, uint> { return clarity<Result<bool, uint>> { (err u1) }; }",
        );
        let sets = sets_of(&body);
        assert_eq!(sets["native"], (vec![], true));
        assert_eq!(sets["rebuilt"], (vec![], false));
        assert_eq!(sets["held"], (vec!["ERR_A".into()], false));
        assert_eq!(sets["literal"], (vec![], false));
        assert_eq!(sets["raw"], (vec![], false));
    }
    #[test]
    fn err_of_a_constant_that_holds_an_integer_is_an_error_code() {
        // `err(C)`, `C` a constant that holds an integer or names one: an error code, also
        // through a function of the contract, and the set stays complete; `doc-errors` reads it
        // as an error that no constant names. `err(x)` of anything else leaves the set open.
        let src = crate::ast::example(&with(
            "const CODE = 100; const SAME = CODE; const NAME = \"x\";
            private fn check(n: uint): Result<bool, uint> { require(n > LIMIT, err(SAME)); return ok(true); }
            public fn coded(n: uint): Result<bool, uint> {
                require(n > 0, err(CODE));
                check(n)?;
                return ERR_A;
            }
            public fn named(n: uint): Result<bool, Ascii<1>> { require(n > 0, err(NAME)); return ok(true); }
            public fn local(n: uint): Result<bool, uint> { require(n > 0, err(n)); return ok(true); }",
        ));
        let module = Parser::parse(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let typed = crate::typer::check(&module, None);
        assert!(
            typed.errors.is_empty(),
            "{src}: {}",
            typed.errors[0].message
        );
        let sets = sets(&module, &typed, &crate::docs::Scope::of(&module));
        let codes = |f: &str| sets[f].codes.keys().cloned().collect::<Vec<_>>();
        assert_eq!(codes("coded"), ["CODE", "SAME"]);
        assert_eq!(
            sets["coded"].codes["SAME"].through.as_deref(),
            Some("check")
        );
        assert_eq!(
            sets["coded"].constants.keys().collect::<Vec<_>>(),
            ["ERR_A"]
        );
        assert!(sets["coded"].complete && !sets["coded"].named());
        assert!(codes("named").is_empty() && !sets["named"].complete);
        assert!(codes("local").is_empty() && !sets["local"].complete);
    }
}
