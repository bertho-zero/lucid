// Types of Lucid values, with the rules of the Clarity type checker they compile to
// (stacks-core, `clarity/src/vm/types/signatures.rs`: `admits_type_v2_1` and
// `least_supertype_v2_1`). The checker in typer.rs never refuses what Clarity accepts:
// `admits` and `join` answer "no" only when Clarity is sure to refuse.
use serde_json::{json, Value};
use std::fmt;
use std::rc::Rc;

// A field of a tuple, under its Clarity name. `shown` is the spelling of the source.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub shown: String,
    pub ty: Ty,
}

#[derive(Clone, Debug)]
pub enum Ty {
    // The checker does not know: every rule accepts it, Clarinet decides.
    Unknown,
    // The type Clarity could not determine (`UnknownType`): the content of `none`, the
    // error side of `ok(1u)`, the items of `[]`.
    No,
    Int,
    Uint,
    Bool,
    Principal,
    // A principal known to be a contract literal: `.token`, or a union of several. Clarity
    // lets it stand for a `Trait<I>`. The text is the literal as written, when there is one.
    Contract(Option<Rc<str>>),
    // A trait reference, under the Clarity name of its alias in this contract.
    Trait(Rc<str>),
    Buff(u32),
    Ascii(u32),
    Utf8(u32),
    List(Rc<Ty>, u32),
    Optional(Rc<Ty>),
    Response(Rc<Ty>, Rc<Ty>),
    // Fields sorted by Clarity name.
    Tuple(Rc<Vec<Field>>),
    // Some type that the given one admits: the value of a `clarity<T> { … }` block, or of
    // a function whose body is not known. Lengths are upper bounds, an optional or a
    // response may hold an undetermined side.
    Sub(Rc<Ty>),
}

impl PartialEq for Ty {
    fn eq(&self, other: &Ty) -> bool {
        use Ty::*;
        match (self, other) {
            (Unknown, Unknown)
            | (No, No)
            | (Int, Int)
            | (Uint, Uint)
            | (Bool, Bool)
            | (Principal, Principal) => true,
            (Contract(a), Contract(b)) => a == b,
            (Trait(a), Trait(b)) => a == b,
            (Buff(a), Buff(b)) | (Ascii(a), Ascii(b)) | (Utf8(a), Utf8(b)) => a == b,
            (List(a, n), List(b, m)) => n == m && a == b,
            (Optional(a), Optional(b)) | (Sub(a), Sub(b)) => a == b,
            (Response(a, b), Response(c, d)) => a == c && b == d,
            (Tuple(a), Tuple(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(x, y)| x.name == y.name && x.ty == y.ty)
            }
            _ => false,
        }
    }
}

pub fn optional(inner: Ty) -> Ty {
    Ty::Optional(Rc::new(inner))
}
pub fn response(ok: Ty, err: Ty) -> Ty {
    Ty::Response(Rc::new(ok), Rc::new(err))
}
pub fn list(item: Ty, len: u32) -> Ty {
    Ty::List(Rc::new(item), len)
}
pub fn tuple(mut fields: Vec<Field>) -> Ty {
    fields.sort_by(|a, b| a.name.cmp(&b.name));
    Ty::Tuple(Rc::new(fields))
}
pub fn field(name: &str, ty: Ty) -> Field {
    Field {
        name: name.to_owned(),
        shown: name.to_owned(),
        ty,
    }
}
// A field read from Clarity, a source or an interface: shown in its Lucid spelling (v0.15).
pub fn clarity_field(name: &str, ty: Ty) -> Field {
    Field {
        name: name.to_owned(),
        shown: crate::names::writing(name),
        ty,
    }
}

impl Ty {
    // "Some type admitted by `bound`". A type without a subtype of its own stays itself. A
    // `Trait<I>` has one, a contract literal, which `principal` admits (v0.17).
    pub fn sub(bound: Ty) -> Ty {
        match bound {
            Ty::Unknown | Ty::No | Ty::Int | Ty::Uint | Ty::Bool | Ty::Sub(_) => bound,
            other => Ty::Sub(Rc::new(other)),
        }
    }
    // The known shape of the type, and whether it is only an upper bound.
    pub fn shape(&self) -> (&Ty, bool) {
        match self {
            Ty::Sub(bound) => (bound, true),
            other => (other, false),
        }
    }
    // A type derived from a part of this one: an upper bound when this one is.
    pub fn part(&self, part: Ty) -> Ty {
        if matches!(self, Ty::Sub(_)) {
            Ty::sub(part)
        } else {
            part
        }
    }
    pub fn is_unknown(&self) -> bool {
        matches!(self, Ty::Unknown)
    }
    pub fn is_response(&self) -> bool {
        matches!(self.shape().0, Ty::Response(..))
    }
    fn principal_like(&self) -> bool {
        matches!(self, Ty::Principal | Ty::Contract(_) | Ty::Trait(_))
    }
    pub fn field(&self, name: &str) -> Option<&Field> {
        match self {
            Ty::Tuple(fields) => fields.iter().find(|f| f.name == name),
            _ => None,
        }
    }
}

// No value can have both types, whatever is undetermined or bounded in them.
fn disjoint(a: &Ty, b: &Ty) -> bool {
    use Ty::*;
    match (a.shape().0, b.shape().0) {
        (Unknown | No, _) | (_, Unknown | No) => false,
        (Int, Int) | (Uint, Uint) | (Bool, Bool) => false,
        (x, y) if x.principal_like() && y.principal_like() => false,
        (Buff(_), Buff(_)) | (Ascii(_), Ascii(_)) | (Utf8(_), Utf8(_)) => false,
        // An empty list, `none` and a response with one side built belong to every such type.
        (List(..), List(..)) | (Optional(_), Optional(_)) | (Response(..), Response(..)) => false,
        (Tuple(x), Tuple(y)) => {
            x.len() != y.len()
                || x.iter()
                    .zip(y.iter())
                    .any(|(f, g)| f.name != g.name || disjoint(&f.ty, &g.ty))
        }
        _ => true,
    }
}

// Whether a value of type `actual` is accepted where `expected` is declared. `false`
// only when Clarity is sure to refuse it (`admits_type`).
pub fn admits(expected: &Ty, actual: &Ty) -> bool {
    use Ty::*;
    match (expected, actual) {
        (Unknown | No, _) | (_, Unknown | No) => true,
        (Sub(_), _) | (_, Sub(_)) => !disjoint(expected, actual),
        (Int, Int) | (Uint, Uint) | (Bool, Bool) => true,
        // Clarinet checks that a contract implements a trait, and compares traits. A trait
        // reference is not a principal (v0.17): `principal` admits no `Trait<I>` value, nor
        // `Trait<I>` a principal that is not a contract literal (stacks-core,
        // `admits_type_v2_1`); `contract.of(t)` gives its principal.
        (x, y) if x.principal_like() && y.principal_like() => {
            !matches!((x, y), (Trait(_), Principal) | (Principal, Trait(_)))
        }
        (Buff(n), Buff(m)) | (Ascii(n), Ascii(m)) | (Utf8(n), Utf8(m)) => n >= m,
        (List(item, n), List(other, m)) => n >= m && admits(item, other),
        (Optional(inner), Optional(other)) => admits(inner, other),
        (Response(ok, err), Response(o, e)) => admits(ok, o) && admits(err, e),
        (Tuple(fields), Tuple(others)) => {
            fields.len() == others.len()
                && fields
                    .iter()
                    .zip(others.iter())
                    .all(|(f, g)| f.name == g.name && admits(&f.ty, &g.ty))
        }
        _ => false,
    }
}

// The least type that admits both (`least_supertype`): the type of an `if`, of a `match`,
// of a list literal, of the two sides of `==`. `None` when Clarity finds none.
pub fn join(a: &Ty, b: &Ty) -> Option<Ty> {
    use Ty::*;
    Some(match (a, b) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (No, other) | (other, No) => other.clone(),
        (Sub(_), _) | (_, Sub(_)) => {
            if disjoint(a, b) {
                return None;
            }
            // The supertype of the bounds, when there is one, bounds the result.
            match join(a.shape().0, b.shape().0) {
                Some(bound) => Ty::sub(bound),
                None => Unknown,
            }
        }
        (Int, Int) => Int,
        (Uint, Uint) => Uint,
        (Bool, Bool) => Bool,
        (Principal, Principal) => Principal,
        (Contract(x), Contract(y)) => Contract(if x == y { x.clone() } else { None }),
        (Principal, Contract(_)) | (Contract(_), Principal) => Principal,
        (Trait(x), Trait(y)) if x == y => a.clone(),
        // A trait against another one, a contract or a principal: left to Clarinet.
        (x, y) if x.principal_like() && y.principal_like() => Unknown,
        (Buff(n), Buff(m)) => Buff(*n.max(m)),
        (Ascii(n), Ascii(m)) => Ascii(*n.max(m)),
        (Utf8(n), Utf8(m)) => Utf8(*n.max(m)),
        (List(x, n), List(y, m)) => list(join(x, y)?, *n.max(m)),
        (Optional(x), Optional(y)) => optional(join(x, y)?),
        (Response(o, e), Response(p, f)) => response(join(o, p)?, join(e, f)?),
        (Tuple(x), Tuple(y)) => {
            if x.len() != y.len() {
                return None;
            }
            let mut fields = Vec::with_capacity(x.len());
            for (f, g) in x.iter().zip(y.iter()) {
                if f.name != g.name {
                    return None;
                }
                fields.push(Field {
                    name: f.name.clone(),
                    shown: f.shown.clone(),
                    ty: join(&f.ty, &g.ty)?,
                });
            }
            Tuple(Rc::new(fields))
        }
        _ => return None,
    })
}

// Two types that have no common type, or a type that does not admit another, only because
// tuples in them have other fields, one the fields of the other and more: Clarity 2 joined such
// tuples on the fewer fields, dropping the others; Clarity 7 asks the same fields
// (stacks-core 4.1, `least_supertype_v2_1_impl`, `exact_tuple_fields` from epoch 4.1).
pub fn fields_apart(a: &Ty, b: &Ty) -> bool {
    join(a, b).is_none() && {
        let (x, y) = narrowed(a, b);
        join(&x, &y).is_some()
    }
}
pub fn fields_apart_admits(expected: &Ty, actual: &Ty) -> bool {
    !admits(expected, actual) && {
        let (x, y) = narrowed(expected, actual);
        admits(&x, &y)
    }
}
// `a` and `b`, each tuple in them that has the fields of the other and more cut to the other's.
fn narrowed(a: &Ty, b: &Ty) -> (Ty, Ty) {
    use Ty::*;
    let pair = |x: &Ty, y: &Ty, f: &dyn Fn(Ty, Ty) -> (Ty, Ty)| {
        let (p, q) = narrowed(x, y);
        f(p, q)
    };
    match (a, b) {
        (Sub(x), Sub(y)) => pair(x, y, &|p, q| (Ty::sub(p), Ty::sub(q))),
        (Sub(x), _) => pair(x, b, &|p, q| (Ty::sub(p), q)),
        (_, Sub(y)) => pair(a, y, &|p, q| (p, Ty::sub(q))),
        (List(x, n), List(y, m)) => pair(x, y, &|p, q| (list(p, *n), list(q, *m))),
        (Optional(x), Optional(y)) => pair(x, y, &|p, q| (optional(p), optional(q))),
        (Response(o, e), Response(p, f)) => {
            let (o, p) = narrowed(o, p);
            let (e, f) = narrowed(e, f);
            (response(o, e), response(p, f))
        }
        (Tuple(x), Tuple(y)) => {
            let within =
                |x: &[Field], y: &[Field]| x.iter().all(|f| y.iter().any(|g| g.name == f.name));
            if !within(x, y) && !within(y, x) {
                return (a.clone(), b.clone());
            }
            let (mut p, mut q) = (vec![], vec![]);
            for f in x.iter() {
                if let Some(g) = y.iter().find(|g| g.name == f.name) {
                    let (s, t) = narrowed(&f.ty, &g.ty);
                    p.push(Field { ty: s, ..f.clone() });
                    q.push(Field { ty: t, ..g.clone() });
                }
            }
            (Tuple(Rc::new(p)), Tuple(Rc::new(q)))
        }
        _ => (a.clone(), b.clone()),
    }
}

// The largest buffer that `to-consensus-buff?` returns: Clarity types the result
// `(optional (buff N))`, and an optional value takes one byte more than its content, at most
// 1,048,576 bytes (`MAX_VALUE_SIZE`): N is at most 1,048,571.
pub const MAX_ENCODING: u64 = 1_048_571;
// Why the size of an encoding is not known: Clarity cannot determine it (an undetermined type,
// `NoType`, where it is not one side of an optional or a response), or this checker does not
// know the type.
#[derive(Debug, PartialEq)]
pub enum Unsized {
    Undetermined,
    Unknown,
}
// The largest consensus serialization (SIP-005) of a value of type `ty`, in bytes: the bound N
// of `(to-consensus-buff? x)`, of type `Buff<N>?` (stacks-core,
// `TypeSignature::max_serialized_size`). One byte of type prefix, then the content: 16 for an
// integer, none for a bool, 150 for a principal (version, hash160, length and a 128-byte
// contract name), 4 for a length then 1 byte per byte or ASCII character and 4 per UTF-8
// character, the largest side of a response. `loose` is set when a part of `ty` is only an
// upper bound: N then bounds the real size.
pub fn max_serialized_size(ty: &Ty, loose: &mut bool) -> Result<u64, Unsized> {
    use Ty::*;
    let content = match ty {
        Unknown => return Err(Unsized::Unknown),
        No => return Err(Unsized::Undetermined),
        Sub(bound) => {
            *loose = true;
            return max_serialized_size(bound, loose);
        }
        Int | Uint => 16,
        Bool => 0,
        Principal | Trait(_) | Contract(Some(_)) => 150,
        // Several contract literals: Clarity gives a list of them a union type, whose encoding it
        // does not size. Left to Clarinet.
        Contract(None) => return Err(Unsized::Unknown),
        Buff(n) | Ascii(n) => 4 + u64::from(*n),
        Utf8(n) => 4 + 4 * u64::from(*n),
        List(item, n) => u64::from(*n)
            .saturating_mul(max_serialized_size(item, loose)?)
            .saturating_add(4),
        Tuple(fields) => {
            let mut total: u64 = 4;
            for f in fields.iter() {
                let size = max_serialized_size(&f.ty, loose)?;
                total = total
                    .saturating_add(1 + f.name.len() as u64)
                    .saturating_add(size);
            }
            total
        }
        // `none` alone is the type prefix.
        Optional(inner) => match max_serialized_size(inner, loose) {
            Err(Unsized::Undetermined) => 0,
            other => other?,
        },
        Response(ok, err) => {
            let ok = max_serialized_size(ok, loose);
            let err = max_serialized_size(err, loose);
            match (ok, err) {
                (Err(Unsized::Unknown), _) | (_, Err(Unsized::Unknown)) => {
                    return Err(Unsized::Unknown)
                }
                (Err(_), Err(_)) => return Err(Unsized::Undetermined),
                (Ok(n), Err(_)) | (Err(_), Ok(n)) => n,
                (Ok(a), Ok(b)) => a.max(b),
            }
        }
    };
    Ok(content.saturating_add(1))
}

// Types are shown as they are written in Lucid. `_` stands for a type Clarity could not
// determine, `…` for one this checker leaves to Clarinet.
impl fmt::Display for Ty {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Unknown => out.write_str("…"),
            Ty::No => out.write_str("_"),
            Ty::Int => out.write_str("int"),
            Ty::Uint => out.write_str("uint"),
            Ty::Bool => out.write_str("bool"),
            Ty::Principal | Ty::Contract(_) => out.write_str("principal"),
            Ty::Trait(alias) => write!(out, "Trait<{alias}>"),
            Ty::Buff(n) => write!(out, "Buff<{n}>"),
            Ty::Ascii(n) => write!(out, "Ascii<{n}>"),
            Ty::Utf8(n) => write!(out, "Utf8<{n}>"),
            Ty::List(item, n) => write!(out, "List<{item}, {n}>"),
            Ty::Optional(inner) => write!(out, "{inner}?"),
            Ty::Response(ok, err) => write!(out, "Result<{ok}, {err}>"),
            Ty::Tuple(fields) => {
                out.write_str("{ ")?;
                for (i, f) in fields.iter().enumerate() {
                    if i > 0 {
                        out.write_str(", ")?;
                    }
                    write!(out, "{}: {}", f.shown, f.ty)?;
                }
                out.write_str(" }")
            }
            Ty::Sub(bound) => bound.fmt(out),
        }
    }
}

// The type as Clarinet writes it in a contract interface. What the checker leaves to
// Clarinet is written `{"unknown": bound}`, the bound being `null` or the type that
// admits the real one.
pub fn interface(ty: &Ty) -> Value {
    match ty {
        Ty::Unknown => json!({ "unknown": null }),
        Ty::Sub(bound) => json!({ "unknown": interface(bound) }),
        Ty::No => json!("none"),
        Ty::Int => json!("int128"),
        Ty::Uint => json!("uint128"),
        Ty::Bool => json!("bool"),
        Ty::Principal | Ty::Contract(_) => json!("principal"),
        Ty::Trait(_) => json!("trait_reference"),
        Ty::Buff(n) => json!({ "buffer": { "length": n } }),
        Ty::Ascii(n) => json!({ "string-ascii": { "length": n } }),
        Ty::Utf8(n) => json!({ "string-utf8": { "length": n } }),
        Ty::List(item, n) => json!({ "list": { "type": interface(item), "length": n } }),
        Ty::Optional(inner) => json!({ "optional": interface(inner) }),
        Ty::Response(ok, err) => {
            json!({ "response": { "ok": interface(ok), "error": interface(err) } })
        }
        Ty::Tuple(fields) => {
            let fields: Vec<Value> = fields
                .iter()
                .map(|f| json!({ "name": f.name, "type": interface(&f.ty) }))
                .collect();
            json!({ "tuple": fields })
        }
    }
}

// Whether two types of a parameter are the same, as a source and an interface give them (v0.15):
// a trait reference matches any trait, the interface not naming it, and a type that Lucid cannot
// read from the source matches anything.
pub fn same_shape(a: &Ty, b: &Ty) -> bool {
    use Ty::*;
    match (a, b) {
        (Unknown, _) | (_, Unknown) | (Trait(_), Trait(_)) => true,
        (List(x, n), List(y, m)) => n == m && same_shape(x, y),
        (Optional(x), Optional(y)) => same_shape(x, y),
        (Response(o, e), Response(p, f)) => same_shape(o, p) && same_shape(e, f),
        (Tuple(fs), Tuple(gs)) => {
            fs.len() == gs.len()
                && fs
                    .iter()
                    .zip(gs.iter())
                    .all(|(f, g)| f.name == g.name && same_shape(&f.ty, &g.ty))
        }
        _ => a == b,
    }
}

// A type of a contract interface, as Clarinet writes it (v0.15): the inverse of `interface`. A
// field keeps its Clarity name and is shown in Lucid spelling; a trait reference does not say
// which trait, `Trait<_>`. Any other form is refused, with what was found.
pub fn from_interface(v: &Value) -> Result<Ty, String> {
    read_interface(v, false)
}
// A type as `interface` writes it, for the run panel of the playground (v0.16, step 16c): what
// the checker leaves to Clarinet, `{"unknown": bound}`, is read as unknown, or as some type that
// its bound admits; a form that is not Clarinet's is unknown too.
pub fn from_written(v: &Value) -> Ty {
    read_interface(v, true).unwrap_or(Ty::Unknown)
}
fn read_interface(v: &Value, written: bool) -> Result<Ty, String> {
    if let Some(bound) = v.get("unknown").filter(|_| written) {
        return Ok(match bound {
            Value::Null => Ty::Unknown,
            bound => Ty::sub(read_interface(bound, true)?),
        });
    }
    let from_interface = |v: &Value| read_interface(v, written);
    let unknown = || {
        let mut found = v.to_string();
        if found.chars().count() > 60 {
            found = found.chars().take(60).collect::<String>() + "…";
        }
        format!("unknown type `{found}`")
    };
    if let Some(atom) = v.as_str() {
        return match atom {
            "int128" => Ok(Ty::Int),
            "uint128" => Ok(Ty::Uint),
            "bool" => Ok(Ty::Bool),
            "principal" => Ok(Ty::Principal),
            "none" => Ok(Ty::No),
            "trait_reference" => Ok(Ty::Trait("_".into())),
            _ => Err(unknown()),
        };
    }
    let Some((kind, body)) = v
        .as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.iter().next())
    else {
        return Err(unknown());
    };
    let length = || {
        body.get("length")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(unknown)
    };
    match kind.as_str() {
        "buffer" => Ok(Ty::Buff(length()?)),
        "string-ascii" => Ok(Ty::Ascii(length()?)),
        "string-utf8" => Ok(Ty::Utf8(length()?)),
        "optional" => Ok(optional(from_interface(body)?)),
        "response" => Ok(response(
            from_interface(&body["ok"])?,
            from_interface(&body["error"])?,
        )),
        "list" => Ok(list(from_interface(&body["type"])?, length()?)),
        "tuple" => {
            let mut fields = vec![];
            for f in body.as_array().ok_or_else(unknown)? {
                let name = f["name"]
                    .as_str()
                    .filter(|n| !n.is_empty())
                    .ok_or_else(unknown)?;
                fields.push(clarity_field(name, from_interface(&f["type"])?));
            }
            Ok(tuple(fields))
        }
        _ => Err(unknown()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ty::*;
    fn opt(t: Ty) -> Ty {
        optional(t)
    }
    fn tup(fields: &[(&str, Ty)]) -> Ty {
        tuple(fields.iter().map(|(n, t)| field(n, t.clone())).collect())
    }
    #[test]
    fn types_are_shown_as_lucid_writes_them() {
        for (ty, shown) in [
            (Uint, "uint"),
            (opt(Uint), "uint?"),
            (opt(opt(Bool)), "bool??"),
            (response(Bool, Uint), "Result<bool, uint>"),
            (response(Uint, No), "Result<uint, _>"),
            (opt(No), "_?"),
            (list(Principal, 20), "List<principal, 20>"),
            (list(No, 0), "List<_, 0>"),
            (Buff(32), "Buff<32>"),
            (Ascii(3), "Ascii<3>"),
            (Utf8(2), "Utf8<2>"),
            (Trait("sip010".into()), "Trait<sip010>"),
            (Contract(None), "principal"),
            (tup(&[("b", Int), ("a", opt(Uint))]), "{ a: uint?, b: int }"),
            (Ty::sub(opt(Buff(1048576))), "Buff<1048576>?"),
            (list(Unknown, 2), "List<…, 2>"),
        ] {
            assert_eq!(ty.to_string(), shown);
        }
    }
    #[test]
    fn admission_follows_clarity() {
        let yes = [
            (Uint, Uint),
            (Buff(4), Buff(3)),
            (Ascii(4), Ascii(4)),
            (Utf8(4), Utf8(0)),
            (list(Uint, 2), list(Uint, 1)),
            (list(Uint, 2), list(No, 0)),
            (opt(Uint), opt(No)),
            (opt(opt(Uint)), opt(opt(No))),
            (response(Bool, Uint), response(Bool, No)),
            (response(Bool, Uint), response(No, Uint)),
            (Principal, Contract(None)),
            (Trait("t".into()), Contract(None)),
            (Trait("t".into()), Trait("u".into())),
            (tup(&[("a", Buff(2))]), tup(&[("a", Buff(1))])),
            (Uint, Unknown),
            (Unknown, Bool),
            (Buff(2), Ty::sub(Buff(40))),
            (opt(Int), Ty::sub(opt(Uint))),
            (list(Uint, 1), Ty::sub(list(Uint, 9))),
        ];
        for (expected, actual) in yes {
            assert!(admits(&expected, &actual), "{expected} ← {actual}");
        }
        let no = [
            (Uint, Int),
            (Bool, Uint),
            (Buff(3), Buff(4)),
            (Ascii(3), Utf8(3)),
            (Buff(3), Ascii(3)),
            (list(Uint, 2), list(Uint, 3)),
            (list(Uint, 2), list(Int, 2)),
            (opt(Uint), Uint),
            (Uint, opt(Uint)),
            (opt(Uint), opt(Int)),
            (response(Bool, Uint), response(Bool, Bool)),
            (response(Bool, Uint), opt(Bool)),
            (Trait("t".into()), Principal),
            (Principal, Trait("t".into())),
            (opt(Principal), opt(Trait("t".into()))),
            (tup(&[("a", Principal)]), tup(&[("a", Trait("t".into()))])),
            (tup(&[("a", Uint)]), tup(&[("a", Uint), ("b", Uint)])),
            (tup(&[("a", Uint)]), tup(&[("b", Uint)])),
            (Uint, Ty::sub(opt(Uint))),
            (tup(&[("a", Uint)]), Ty::sub(tup(&[("a", Int)]))),
        ];
        for (expected, actual) in no {
            assert!(!admits(&expected, &actual), "{expected} ← {actual}");
        }
    }
    #[test]
    fn the_least_supertype_follows_clarity() {
        for (a, b, expected) in [
            (Uint, Uint, Some(Uint)),
            (Uint, Int, None),
            (opt(No), opt(Uint), Some(opt(Uint))),
            (
                response(Uint, No),
                response(No, Bool),
                Some(response(Uint, Bool)),
            ),
            (response(Uint, No), response(Int, No), None),
            (Buff(2), Buff(5), Some(Buff(5))),
            (Ascii(2), Utf8(5), None),
            (list(No, 0), list(Uint, 1), Some(list(Uint, 1))),
            (list(Buff(1), 3), list(Buff(2), 1), Some(list(Buff(2), 3))),
            (
                tup(&[("a", opt(No))]),
                tup(&[("a", opt(Bool))]),
                Some(tup(&[("a", opt(Bool))])),
            ),
            (tup(&[("a", Uint)]), tup(&[("a", Uint), ("b", Uint)]), None),
            (Principal, Contract(None), Some(Principal)),
            (Trait("t".into()), Principal, Some(Unknown)),
            (Uint, Unknown, Some(Unknown)),
            (Ty::sub(Buff(9)), Buff(2), Some(Ty::sub(Buff(9)))),
            (Ty::sub(opt(Uint)), opt(Int), Some(Unknown)),
            (Ty::sub(opt(Uint)), Uint, None),
            (opt(Uint), Uint, None),
        ] {
            assert_eq!(join(&a, &b), expected, "{a} ∨ {b}");
            assert_eq!(join(&b, &a), expected, "{b} ∨ {a}");
        }
    }
    #[test]
    fn the_largest_encoding_is_the_one_clarity_computes() {
        let size = |ty: &Ty| {
            let mut loose = false;
            max_serialized_size(ty, &mut loose).map(|n| (n, loose))
        };
        // Measured with Clarinet 4.3.0: the N of `(to-consensus-buff? x)`, `(optional (buff N))`.
        let point = tup(&[("x", Int), ("y", Int)]);
        let order = tup(&[("user", Principal), ("amount", Uint), ("expiry", Uint)]);
        let nested = list(opt(tup(&[("a", Buff(3)), ("b", list(Bool, 2))])), 2);
        for (ty, n) in [
            (Int, 17),
            (Uint, 17),
            (Bool, 1),
            (Principal, 151),
            (Contract(Some(".a".into())), 151),
            (Trait("t".into()), 151),
            (Buff(10), 15),
            (Ascii(5), 10),
            (Utf8(5), 25),
            (list(Uint, 3), 56),
            (point, 43),
            (order, 209),
            (opt(Uint), 18),
            (opt(No), 1),
            (opt(opt(No)), 2),
            (response(Uint, No), 18),
            (response(No, Int), 18),
            (response(Uint, Ascii(30)), 36),
            (list(opt(No), 2), 7),
            (nested, 55),
            (Buff(1048566), 1048571),
        ] {
            assert_eq!(size(&ty), Ok((n, false)), "{ty}");
        }
        // A bound gives a bound; an undetermined type (an empty list) is not sized by Clarity.
        assert_eq!(size(&Ty::sub(Buff(10))), Ok((15, true)));
        assert_eq!(size(&list(No, 0)), Err(Unsized::Undetermined));
        assert_eq!(
            size(&tup(&[("a", list(No, 0))])),
            Err(Unsized::Undetermined)
        );
        assert_eq!(size(&opt(list(No, 0))), Ok((1, false)));
        assert_eq!(size(&list(Uint, 2).clone()), Ok((39, false)));
        assert_eq!(size(&Unknown), Err(Unsized::Unknown));
        assert_eq!(size(&list(Contract(None), 2)), Err(Unsized::Unknown));
        // Beyond u32, without overflow: Clarinet refuses such a type.
        assert!(
            size(&list(list(Buff(u32::MAX), u32::MAX), u32::MAX))
                .unwrap()
                .0
                > MAX_ENCODING
        );
    }
    #[test]
    fn the_interface_is_written_as_clarinet_does() {
        let ty = tup(&[("who", Principal), ("memo", opt(Buff(34)))]);
        assert_eq!(
            interface(&response(ty, No)).to_string(),
            r#"{"response":{"error":"none","ok":{"tuple":[{"name":"memo","type":{"optional":{"buffer":{"length":34}}}},{"name":"who","type":"principal"}]}}}"#
        );
        assert_eq!(
            interface(&Ty::sub(Ascii(40))).to_string(),
            r#"{"unknown":{"string-ascii":{"length":40}}}"#
        );
    }
    #[test]
    fn a_contract_interface_is_read_as_clarinet_writes_it() {
        let read = |text: &str| from_interface(&serde_json::from_str(text).unwrap());
        // Every form of Clarinet's grammar, its Lucid type, and back.
        for (text, shown) in [
            (r#""int128""#, "int"),
            (r#""uint128""#, "uint"),
            (r#""bool""#, "bool"),
            (r#""principal""#, "principal"),
            (r#""none""#, "_"),
            (r#""trait_reference""#, "Trait<_>"),
            (r#"{"buffer":{"length":32}}"#, "Buff<32>"),
            (r#"{"string-ascii":{"length":2}}"#, "Ascii<2>"),
            (r#"{"string-utf8":{"length":64}}"#, "Utf8<64>"),
            (r#"{"optional":"uint128"}"#, "uint?"),
            (
                r#"{"response":{"ok":"bool","error":"uint128"}}"#,
                "Result<bool, uint>",
            ),
            (
                r#"{"list":{"type":"principal","length":10}}"#,
                "List<principal, 10>",
            ),
            // A field keeps its Clarity name and shows its Lucid spelling.
            (
                r#"{"tuple":[{"name":"amount-ustx","type":"uint128"},{"name":"txid","type":{"buffer":{"length":32}}}]}"#,
                "{ amount_ustx: uint, txid: Buff<32> }",
            ),
        ] {
            let ty = read(text).unwrap();
            assert_eq!(ty.to_string(), shown, "{text}");
            if !matches!(ty, Trait(_)) {
                assert_eq!(interface(&ty), serde_json::from_str::<Value>(text).unwrap());
            }
        }
        let field = read(r#"{"tuple":[{"name":"amount-ustx","type":"uint128"}]}"#).unwrap();
        assert_eq!(field.field("amount-ustx").unwrap().shown, "amount_ustx");
        // Anything else is refused with what was found, a long form cut.
        for (text, error) in [
            (r#""uint256""#, r#"unknown type `"uint256"`"#),
            (r#"{"buffer":{}}"#, r#"unknown type `{"buffer":{}}`"#),
            (
                r#"{"list":{"type":"int","length":2}}"#,
                r#"unknown type `"int"`"#,
            ),
            (r#"{"response":{"ok":"bool"}}"#, "unknown type `null`"),
            (
                r#"{"tuple":[{"type":"bool"}]}"#,
                r#"unknown type `{"tuple":[{"type":"bool"}]}`"#,
            ),
            (
                r#"{"optional":"bool","x":1}"#,
                r#"unknown type `{"optional":"bool","x":1}`"#,
            ),
            // What Lucid writes of a type it leaves to Clarinet is no type of an interface.
            (r#"{"unknown":null}"#, r#"unknown type `{"unknown":null}`"#),
            (
                r#"{"buffer":{"length":4294967296}}"#,
                r#"unknown type `{"buffer":{"length":4294967296}}`"#,
            ),
        ] {
            assert_eq!(read(text), Err(error.to_owned()), "{text}");
        }
        assert!(read(&format!(r#""{}""#, "x".repeat(80)))
            .unwrap_err()
            .ends_with("xxx…`"));
    }
    #[test]
    fn a_parameter_of_a_source_and_of_its_interface_compare_by_shape() {
        let mut a = tup(&[("a", list(Uint, 2))]);
        let b = tup(&[("a", list(Uint, 2))]);
        assert!(same_shape(&a, &b));
        assert!(same_shape(&Trait("sip-010".into()), &Trait("_".into())));
        assert!(same_shape(&Unknown, &Buff(3)));
        a = tup(&[("a", list(Uint, 3))]);
        assert!(!same_shape(&a, &b));
        assert!(!same_shape(&opt(Int), &opt(Uint)));
        assert!(!same_shape(&Buff(2), &Buff(3)));
    }
}
