// A Clarity value in the run panel of the playground (v0.16, step 16c). The SDK gives and takes
// values in the JSON of its library, @stacks/transactions (`{"type": "uint", "value": "100"}`);
// the panel writes them in Lucid, as a source writes a value (`100` where a uint is expected,
// `100u` elsewhere, `some(.token)`, `{ amount_due: 1 }`), or in Clarity, as lucidc writes it
// (`u100`, `(some 'ST1….token)`, `{ amount-due: u1 }`). A Lucid literal becomes a value through
// the compiler (playground.rs, `value`): this module reads the Clarity that the compiler writes
// for it, and the Clarity that a visitor types in, checked against the type of its parameter as
// Clarity checks an argument. A contract of the deployer is `.name` in Lucid.
use crate::names;
use crate::types::{Field, Ty};
#[cfg(test)]
use serde_json::json;
use serde_json::Value as Json;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i128),
    Uint(u128),
    Bool(bool),
    // A principal without its apostrophe: `ADDRESS`, or `ADDRESS.name` for a contract.
    Principal(String),
    Buff(Vec<u8>),
    Ascii(String),
    Utf8(String),
    Optional(Option<Box<Value>>),
    Response(bool, Box<Value>),
    List(Vec<Value>),
    // The fields sorted by name, as Clarity sorts them.
    Tuple(Vec<(String, Value)>),
}

// ---- The JSON of the SDK ----

// A value as @stacks/transactions writes it in JSON, its integers as strings.
pub fn from_sdk(v: &Json) -> Result<Value, String> {
    let wrong = || {
        let mut found = v.to_string();
        if found.chars().count() > 60 {
            found = found.chars().take(60).collect::<String>() + "…";
        }
        format!("not a Clarity value: {found}")
    };
    let inner = &v["value"];
    let text = || inner.as_str().ok_or_else(wrong);
    let number = || match inner {
        Json::Number(n) => Ok(n.to_string()),
        _ => text().map(str::to_owned),
    };
    Ok(match v["type"].as_str().ok_or_else(wrong)? {
        "int" => Value::Int(number()?.parse().map_err(|_| wrong())?),
        "uint" => Value::Uint(number()?.parse().map_err(|_| wrong())?),
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "buffer" => Value::Buff(unhex(text()?).ok_or_else(wrong)?),
        "ascii" => Value::Ascii(text()?.to_owned()),
        "utf8" => Value::Utf8(text()?.to_owned()),
        "address" | "contract" => Value::Principal(text()?.to_owned()),
        "none" => Value::Optional(None),
        "some" => Value::Optional(Some(Box::new(from_sdk(inner)?))),
        kind @ ("ok" | "err") => Value::Response(kind == "ok", Box::new(from_sdk(inner)?)),
        "list" => Value::List(
            (inner.as_array().ok_or_else(wrong)?.iter())
                .map(from_sdk)
                .collect::<Result<_, _>>()?,
        ),
        "tuple" => {
            let fields = inner.as_object().ok_or_else(wrong)?;
            let mut fields: Vec<(String, Value)> = (fields.iter())
                .map(|(name, v)| Ok((name.clone(), from_sdk(v)?)))
                .collect::<Result<_, String>>()?;
            fields.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Tuple(fields)
        }
        _ => return Err(wrong()),
    })
}
// The value in the JSON of the SDK, as text.
pub fn to_sdk(v: &Value) -> String {
    let typed = |kind: &str, value: String| format!(r#"{{"type":"{kind}","value":{value}}}"#);
    let all = |items: Vec<String>| items.join(",");
    match v {
        Value::Int(n) => typed("int", format!("\"{n}\"")),
        Value::Uint(n) => typed("uint", format!("\"{n}\"")),
        Value::Bool(b) => format!(r#"{{"type":"{b}"}}"#),
        Value::Principal(p) if p.contains('.') => typed("contract", text(p)),
        Value::Principal(p) => typed("address", text(p)),
        Value::Buff(bytes) => typed("buffer", format!("\"{}\"", hex(bytes))),
        Value::Ascii(s) => typed("ascii", text(s)),
        Value::Utf8(s) => typed("utf8", text(s)),
        Value::Optional(None) => r#"{"type":"none"}"#.into(),
        Value::Optional(Some(x)) => typed("some", to_sdk(x)),
        Value::Response(true, x) => typed("ok", to_sdk(x)),
        Value::Response(false, x) => typed("err", to_sdk(x)),
        Value::List(xs) => typed(
            "list",
            format!("[{}]", all(xs.iter().map(to_sdk).collect())),
        ),
        Value::Tuple(fields) => {
            let fields = fields
                .iter()
                .map(|(n, x)| format!("{}:{}", text(n), to_sdk(x)));
            typed("tuple", format!("{{{}}}", all(fields.collect())))
        }
    }
}
// A string as JSON writes it, between its double quotes.
pub fn text(s: &str) -> String {
    Json::from(s).to_string()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.strip_prefix("0x").unwrap_or(text);
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

// ---- Written in Lucid and in Clarity ----

// The type of a part of a value of type `ty`, when it is known.
fn part<'a>(ty: &'a Ty, which: Part<'_>) -> &'a Ty {
    const UNKNOWN: &Ty = &Ty::Unknown;
    match (ty.shape().0, which) {
        (Ty::Optional(inner), Part::Inner) => inner,
        (Ty::Response(ok, _), Part::Side(true)) => ok,
        (Ty::Response(_, err), Part::Side(false)) => err,
        (Ty::List(item, _), Part::Inner) => item,
        (Ty::Tuple(fields), Part::Field(name)) => fields
            .iter()
            .find(|f| f.name == name)
            .map_or(UNKNOWN, |f| &f.ty),
        _ => UNKNOWN,
    }
}
#[derive(Clone, Copy)]
enum Part<'a> {
    Inner,
    Side(bool),
    Field(&'a str),
}
// The value as a Lucid source writes it where a value of type `ty` is expected: an integer
// without its suffix where a uint is expected, with it elsewhere; a field in its Lucid spelling;
// a contract of `deployer` as `.name`.
pub fn lucid(v: &Value, ty: &Ty, deployer: Option<&str>) -> String {
    let inner = |x: &Value, which| lucid(x, part(ty, which), deployer);
    match v {
        Value::Int(n) => n.to_string(),
        Value::Uint(n) if matches!(ty.shape().0, Ty::Uint) => n.to_string(),
        Value::Uint(n) => format!("{n}u"),
        Value::Bool(b) => b.to_string(),
        Value::Principal(p) => match p.split_once('.') {
            Some((address, name)) if Some(address) == deployer => format!(".{}", contract(name)),
            Some((address, name)) => format!("'{address}.{}", contract(name)),
            None => format!("'{p}"),
        },
        Value::Buff(bytes) => format!("0x{}", hex(bytes)),
        Value::Ascii(s) => format!("\"{}\"", escaped(s, false)),
        Value::Utf8(s) => format!("u\"{}\"", escaped(s, true)),
        Value::Optional(None) => "none".into(),
        Value::Optional(Some(x)) => format!("some({})", inner(x, Part::Inner)),
        Value::Response(ok, x) => {
            let side = if *ok { "ok" } else { "err" };
            format!("{side}({})", inner(x, Part::Side(*ok)))
        }
        Value::List(xs) => {
            let items: Vec<String> = xs.iter().map(|x| inner(x, Part::Inner)).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Tuple(fields) => {
            let shown = |name: &str| match ty.shape().0 {
                Ty::Tuple(known) => known
                    .iter()
                    .find(|f| f.name == name)
                    .map(|f| f.shown.clone()),
                _ => None,
            };
            let fields: Vec<String> = (fields.iter())
                .map(|(n, x)| {
                    let field = shown(n).unwrap_or_else(|| names::writing(n));
                    format!("{field}: {}", inner(x, Part::Field(n)))
                })
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
    }
}
// A contract name in a Lucid path: its Lucid spelling, as written in Clarity when it has none
// (`BNS-V2`), between backticks when it holds a `_`, which a path would publish as a `-`.
fn contract(name: &str) -> String {
    match names::lucid(name) {
        Some(spelled) => spelled,
        None if name.contains('_') => format!("`{name}`"),
        None => name.to_owned(),
    }
}
// The value as lucidc writes it in Clarity.
pub fn clarity(v: &Value) -> String {
    match v {
        Value::Int(n) => n.to_string(),
        Value::Uint(n) => format!("u{n}"),
        Value::Bool(b) => b.to_string(),
        Value::Principal(p) => format!("'{p}"),
        Value::Buff(bytes) => format!("0x{}", hex(bytes)),
        Value::Ascii(s) => format!("\"{}\"", escaped(s, false)),
        Value::Utf8(s) => format!("u\"{}\"", escaped(s, true)),
        Value::Optional(None) => "none".into(),
        Value::Optional(Some(x)) => format!("(some {})", clarity(x)),
        Value::Response(ok, x) => format!("({} {})", if *ok { "ok" } else { "err" }, clarity(x)),
        Value::List(xs) if xs.is_empty() => "(list)".into(),
        Value::List(xs) => {
            let items: Vec<String> = xs.iter().map(clarity).collect();
            format!("(list {})", items.join(" "))
        }
        Value::Tuple(fields) => {
            let fields: Vec<String> = (fields.iter())
                .map(|(n, x)| format!("{n}: {}", clarity(x)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
    }
}
// The text of a string between its double quotes, with the escapes of Clarity, which Lucid shares:
// `\"`, `\\`, `\n`, `\t`, `\r`, `\0`, and `\u{e9}` for a character outside ASCII in a UTF-8 string.
fn escaped(s: &str, unicode: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c if unicode && !c.is_ascii() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

// A type as Clarity writes it. A trait reference does not say which trait in an interface.
pub fn clarity_type(ty: &Ty) -> String {
    match ty {
        Ty::Unknown => "…".into(),
        Ty::No => "_".into(),
        Ty::Int => "int".into(),
        Ty::Uint => "uint".into(),
        Ty::Bool => "bool".into(),
        Ty::Principal | Ty::Contract(_) => "principal".into(),
        Ty::Trait(_) => "<trait>".into(),
        Ty::Buff(n) => format!("(buff {n})"),
        Ty::Ascii(n) => format!("(string-ascii {n})"),
        Ty::Utf8(n) => format!("(string-utf8 {n})"),
        Ty::List(item, n) => format!("(list {n} {})", clarity_type(item)),
        Ty::Optional(inner) => format!("(optional {})", clarity_type(inner)),
        Ty::Response(ok, err) => {
            format!("(response {} {})", clarity_type(ok), clarity_type(err))
        }
        Ty::Tuple(fields) => {
            let fields: Vec<String> = (fields.iter())
                .map(|f| format!("{}: {}", f.name, clarity_type(&f.ty)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Ty::Sub(bound) => clarity_type(bound),
    }
}
// The type that a constant declares to hold a value of type `ty`: a trait reference is a
// principal, the contract checked apart (`contract_expected`).
pub fn declarable(ty: &Ty) -> Ty {
    use std::rc::Rc;
    let each = |t: &Rc<Ty>| Rc::new(declarable(t));
    match ty {
        Ty::Trait(_) => Ty::Principal,
        Ty::List(item, n) => Ty::List(each(item), *n),
        Ty::Optional(inner) => Ty::Optional(each(inner)),
        Ty::Response(ok, err) => Ty::Response(each(ok), each(err)),
        Ty::Tuple(fields) => Ty::Tuple(Rc::new(
            (fields.iter())
                .map(|f| Field {
                    ty: declarable(&f.ty),
                    ..f.clone()
                })
                .collect(),
        )),
        Ty::Sub(bound) => declarable(bound),
        other => other.clone(),
    }
}

// ---- Read from Clarity, checked against a type ----

// A Clarity value as written in a contract or Clarinet's console: `u100`, `-5`, `true`, `'ST….name`,
// `.name` (a contract of `deployer`), `0x0102`, `"text"`, `u"caf\u{e9}"`, `none`, `(some x)`,
// `(ok x)`, `(err x)`, `(list a b)`, `{ a: x, b: y }` or `(tuple (a x) (b y))`. Anything else is
// refused, with the range of the text where, in characters.
pub fn read(text: &str, deployer: Option<&str>) -> Result<Value, (String, usize, usize)> {
    let mut reader = Reader {
        src: text,
        at: 0,
        deployer,
    };
    let value = reader.value(0)?;
    reader.space();
    if reader.at < text.len() {
        let rest = text.len();
        return Err(reader.refused(
            reader.at,
            rest,
            "one value is expected, and this follows it",
        ));
    }
    Ok(value)
}
struct Reader<'a> {
    src: &'a str,
    at: usize,
    deployer: Option<&'a str>,
}
impl Reader<'_> {
    fn refused(&self, from: usize, to: usize, why: &str) -> (String, usize, usize) {
        let chars = |byte: usize| self.src[..byte.min(self.src.len())].chars().count();
        (
            why.to_owned(),
            chars(from),
            chars(to.max(from + 1).min(self.src.len())),
        )
    }
    fn rest(&self) -> &str {
        &self.src[self.at..]
    }
    fn space(&mut self) {
        let skipped = self.rest().len() - self.rest().trim_start().len();
        self.at += skipped;
    }
    // A run of the characters that `ok` accepts.
    fn run(&mut self, ok: fn(char) -> bool) -> &str {
        let start = self.at;
        let len = self.rest().find(|c| !ok(c)).unwrap_or(self.rest().len());
        self.at += len;
        &self.src[start..self.at]
    }
    fn expect(&mut self, what: char) -> Result<(), (String, usize, usize)> {
        self.space();
        if self.rest().starts_with(what) {
            self.at += 1;
            return Ok(());
        }
        let found = self.at;
        Err(self.refused(found, found + 1, &format!("`{what}` is expected here")))
    }
    fn value(&mut self, depth: usize) -> Result<Value, (String, usize, usize)> {
        self.space();
        let start = self.at;
        if depth > 64 {
            return Err(self.refused(start, start + 1, "too deep"));
        }
        let word = |c: char| c.is_ascii_alphanumeric() || "-_!?".contains(c);
        let Some(first) = self.rest().chars().next() else {
            return Err(self.refused(start, start, "a value is expected"));
        };
        match first {
            '(' => {
                self.at += 1;
                self.space();
                let head = self.run(word).to_owned();
                let value = match head.as_str() {
                    "some" => Value::Optional(Some(Box::new(self.value(depth + 1)?))),
                    "ok" | "err" => Value::Response(head == "ok", Box::new(self.value(depth + 1)?)),
                    "list" => {
                        let mut items = vec![];
                        while !{
                            self.space();
                            self.rest().starts_with(')')
                        } {
                            items.push(self.value(depth + 1)?);
                        }
                        Value::List(items)
                    }
                    "tuple" => {
                        let mut fields = vec![];
                        while !{
                            self.space();
                            self.rest().starts_with(')')
                        } {
                            self.expect('(')?;
                            self.space();
                            let name = self.run(word).to_owned();
                            fields.push((name, self.value(depth + 1)?));
                            self.expect(')')?;
                        }
                        self.tuple(start, fields)?
                    }
                    _ => {
                        let why = "an expression is not a value: write a value, such as `u1`, \
                                   `(some u1)`, `(list u1 u2)` or `{ a: u1 }`";
                        let end = self.src.len();
                        return Err(self.refused(start, end, why));
                    }
                };
                self.expect(')')?;
                Ok(value)
            }
            '{' => {
                self.at += 1;
                let mut fields = vec![];
                loop {
                    self.space();
                    if self.rest().starts_with('}') {
                        self.at += 1;
                        break;
                    }
                    let name = self.run(word).to_owned();
                    if name.is_empty() {
                        let at = self.at;
                        return Err(self.refused(at, at + 1, "a field name is expected here"));
                    }
                    self.expect(':')?;
                    fields.push((name, self.value(depth + 1)?));
                    self.space();
                    if self.rest().starts_with(',') {
                        self.at += 1;
                    }
                }
                self.tuple(start, fields)
            }
            '\'' | '.' => {
                self.at += first.len_utf8();
                let address = if first == '\'' {
                    self.run(|c| c.is_ascii_alphanumeric()).to_owned()
                } else {
                    match self.deployer {
                        Some(deployer) => deployer.to_owned(),
                        None => return Err(self.refused(start, start + 1, "no deployer here")),
                    }
                };
                let name = if first == '.' || self.rest().starts_with('.') {
                    if first == '\'' {
                        self.at += 1;
                    }
                    Some(
                        self.run(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                            .to_owned(),
                    )
                } else {
                    None
                };
                let end = self.at;
                if address.is_empty() || name.as_ref().is_some_and(String::is_empty) {
                    return Err(self.refused(
                        start,
                        end,
                        "a principal is `'ADDRESS` or `'ADDRESS.name`",
                    ));
                }
                Ok(Value::Principal(match name {
                    Some(name) => format!("{address}.{name}"),
                    None => address,
                }))
            }
            '"' => self.string(false).map(Value::Ascii),
            'u' if self.rest().starts_with("u\"") => {
                self.at += 1;
                self.string(true).map(Value::Utf8)
            }
            _ => {
                let token = self.run(word).to_owned();
                let end = self.at;
                let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
                let out_of_range = || self.refused(start, end, "out of range");
                if let Some(hex) = token.strip_prefix("0x") {
                    return unhex(hex).map(Value::Buff).ok_or_else(|| {
                        self.refused(
                            start,
                            end,
                            "a buffer is `0x` and pairs of hexadecimal digits",
                        )
                    });
                }
                match token.as_str() {
                    "true" | "false" => return Ok(Value::Bool(token == "true")),
                    "none" => return Ok(Value::Optional(None)),
                    _ => {}
                }
                if let Some(n) = token.strip_prefix('u').filter(|n| digits(n)) {
                    return n.parse().map(Value::Uint).map_err(|_| out_of_range());
                }
                let magnitude = token.strip_prefix('-').unwrap_or(&token);
                if digits(magnitude) {
                    return token.parse().map(Value::Int).map_err(|_| out_of_range());
                }
                let why = if token.is_empty() {
                    "a value is expected here".to_owned()
                } else {
                    format!("`{token}` is not a value")
                };
                Err(self.refused(start, end.max(start + 1), &why))
            }
        }
    }
    fn tuple(
        &self,
        start: usize,
        mut fields: Vec<(String, Value)>,
    ) -> Result<Value, (String, usize, usize)> {
        fields.sort_by(|a, b| a.0.cmp(&b.0));
        if fields.is_empty() || fields.windows(2).any(|w| w[0].0 == w[1].0) {
            let why = "a tuple has at least one field, each once";
            return Err(self.refused(start, self.at, why));
        }
        Ok(Value::Tuple(fields))
    }
    // A string from its opening quote, its escapes read.
    fn string(&mut self, unicode: bool) -> Result<String, (String, usize, usize)> {
        let start = self.at;
        self.at += 1;
        let mut out = String::new();
        let mut chars = self.rest().char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    self.at += i + 1;
                    return Ok(out);
                }
                '\\' => {
                    let escape = match chars.next() {
                        Some((_, '"')) => '"',
                        Some((_, '\\')) => '\\',
                        Some((_, 'n')) => '\n',
                        Some((_, 't')) => '\t',
                        Some((_, 'r')) => '\r',
                        Some((_, '0')) => '\0',
                        Some((_, 'u')) if unicode => {
                            let rest: String = chars
                                .by_ref()
                                .map(|(_, c)| c)
                                .take_while(|c| *c != '}')
                                .collect();
                            let code = rest
                                .strip_prefix('{')
                                .and_then(|h| u32::from_str_radix(h, 16).ok());
                            match code.and_then(char::from_u32) {
                                Some(c) => c,
                                None => {
                                    let at = self.at + i;
                                    return Err(self.refused(
                                        at,
                                        at + 2,
                                        "a character is written `\\u{e9}`",
                                    ));
                                }
                            }
                        }
                        _ => {
                            let at = self.at + i;
                            return Err(self.refused(at, at + 2, "unknown escape"));
                        }
                    };
                    out.push(escape);
                }
                c if !unicode && !c.is_ascii() => {
                    let at = self.at + i;
                    return Err(self.refused(at, at + c.len_utf8(), NOT_ASCII));
                }
                c => out.push(c),
            }
        }
        let end = self.src.len();
        Err(self.refused(start, end, "unterminated string"))
    }
}

// Whether `v` is a value of type `ty`, as Clarity checks an argument: why not, in Clarity terms.
pub fn fits(v: &Value, ty: &Ty) -> Result<(), String> {
    let (shape, _) = ty.shape();
    let longer = |what: &str, n: usize, max: u32| {
        if n > max as usize {
            Err(format!(
                "{} holds at most {max} {what}, and this one has {n}",
                clarity_type(shape)
            ))
        } else {
            Ok(())
        }
    };
    match (v, shape) {
        (_, Ty::Unknown | Ty::No) => Ok(()),
        (Value::Int(_), Ty::Int) | (Value::Uint(_), Ty::Uint) | (Value::Bool(_), Ty::Bool) => {
            Ok(())
        }
        (Value::Principal(_), Ty::Principal | Ty::Contract(_)) => Ok(()),
        (Value::Principal(p), Ty::Trait(_)) if p.contains('.') => Ok(()),
        (Value::Principal(_), Ty::Trait(_)) => Err(CONTRACT_EXPECTED.into()),
        (Value::Buff(b), Ty::Buff(n)) => longer("bytes", b.len(), *n),
        (Value::Ascii(s), Ty::Ascii(n)) => longer("characters", s.len(), *n),
        (Value::Utf8(s), Ty::Utf8(n)) => longer("characters", s.chars().count(), *n),
        (Value::Optional(None), Ty::Optional(_)) => Ok(()),
        (Value::Optional(Some(x)), Ty::Optional(inner)) => fits(x, inner),
        (Value::Response(ok, x), Ty::Response(o, e)) => fits(x, if *ok { o } else { e }),
        (Value::List(xs), Ty::List(item, n)) => {
            longer("items", xs.len(), *n)?;
            xs.iter().try_for_each(|x| fits(x, item))
        }
        (Value::Tuple(fields), Ty::Tuple(known)) => {
            for f in known.iter() {
                let Some((_, x)) = fields.iter().find(|(n, _)| *n == f.name) else {
                    return Err(format!("the field `{}` is missing", f.name));
                };
                fits(x, &f.ty)?;
            }
            match fields
                .iter()
                .find(|(n, _)| !known.iter().any(|f| f.name == *n))
            {
                Some((n, _)) => Err(format!("{} has no field `{n}`", clarity_type(shape))),
                None => Ok(()),
            }
        }
        _ => Err(format!(
            "{} is expected, not {}",
            clarity_type(shape),
            kind(v)
        )),
    }
}
pub const NOT_ASCII: &str = "a character outside ASCII: a string-ascii cannot hold it";
pub const CONTRACT_EXPECTED: &str =
    "a contract is expected: `.name`, a contract of the deployer, or `'ADDRESS.name`";
fn kind(v: &Value) -> &'static str {
    match v {
        Value::Int(_) => "an int",
        Value::Uint(_) => "a uint",
        Value::Bool(_) => "a bool",
        Value::Principal(_) => "a principal",
        Value::Buff(_) => "a buffer",
        Value::Ascii(_) => "a string-ascii",
        Value::Utf8(_) => "a string-utf8",
        Value::Optional(_) => "an optional",
        Value::Response(..) => "a response",
        Value::List(_) => "a list",
        Value::Tuple(_) => "a tuple",
    }
}

// A value to start from for a parameter of type `ty`: 1, false, the deployer, empty, `none`.
pub fn sample(ty: &Ty, deployer: &str) -> Value {
    match ty.shape().0 {
        Ty::Int => Value::Int(1),
        Ty::Bool => Value::Bool(false),
        Ty::Principal | Ty::Contract(_) | Ty::Trait(_) => Value::Principal(deployer.to_owned()),
        Ty::Buff(_) => Value::Buff(vec![]),
        Ty::Ascii(_) => Value::Ascii(String::new()),
        Ty::Utf8(_) => Value::Utf8(String::new()),
        Ty::Optional(_) => Value::Optional(None),
        Ty::Response(ok, _) => Value::Response(true, Box::new(sample(ok, deployer))),
        Ty::List(..) => Value::List(vec![]),
        Ty::Tuple(fields) => Value::Tuple(
            (fields.iter())
                .map(|f| (f.name.clone(), sample(&f.ty, deployer)))
                .collect(),
        ),
        _ => Value::Uint(1),
    }
}

// ---- Events ----

// An event of a call, as the SDK gives it (`{"event": "ft_mint_event", "data": {…}}`), written as
// the operation that emits it: `clarity_coin.mint(100, 'ST1…)` and `(ft-mint? clarity-coin u100
// 'ST1…)`. `None` for an event of another kind.
pub fn event(e: &Json, deployer: Option<&str>) -> Option<(String, String)> {
    let data = &e["data"];
    let principal = |key: &str| data[key].as_str().map(|p| Value::Principal(p.to_owned()));
    let amount = || data["amount"].as_str()?.parse().ok().map(Value::Uint);
    let value = || from_sdk(&data["value"]).ok();
    let token = || {
        data["asset_identifier"]
            .as_str()?
            .split_once("::")
            .map(|(_, t)| t.to_owned())
    };
    let kind = e["event"].as_str()?;
    // The operation on STX or on a token, in each language, and its arguments, each typed.
    let (lucid_op, clarity_op, args): (String, String, Vec<Option<(Value, Ty)>>) = match kind {
        "stx_transfer_event" => {
            let memo = data["memo"]
                .as_str()
                .and_then(unhex)
                .filter(|m| !m.is_empty());
            let mut args = vec![
                amount().map(|a| (a, Ty::Uint)),
                principal("sender").map(|p| (p, Ty::Principal)),
                principal("recipient").map(|p| (p, Ty::Principal)),
            ];
            match memo {
                Some(memo) => {
                    args.push(Some((Value::Buff(memo), Ty::Unknown)));
                    (
                        "stx.transfer_memo".into(),
                        "stx-transfer-memo?".into(),
                        args,
                    )
                }
                None => ("stx.transfer".into(), "stx-transfer?".into(), args),
            }
        }
        "stx_burn_event" => (
            "stx.burn".into(),
            "stx-burn?".into(),
            vec![
                amount().map(|a| (a, Ty::Uint)),
                principal("sender").map(|p| (p, Ty::Principal)),
            ],
        ),
        "print_event" => (
            "print".into(),
            "print".into(),
            vec![value().map(|v| (v, Ty::Unknown))],
        ),
        _ => {
            let (asset, operation) = kind.strip_suffix("_event")?.split_once('_')?;
            let token = token()?;
            let what = match asset {
                "ft" => amount().map(|a| (a, Ty::Uint)),
                "nft" => value().map(|v| (v, Ty::Unknown)),
                _ => return None,
            };
            let owner = |key| principal(key).map(|p| (p, Ty::Principal));
            let args = match operation {
                "mint" => vec![what, owner("recipient")],
                "transfer" => vec![what, owner("sender"), owner("recipient")],
                "burn" => vec![what, owner("sender")],
                _ => return None,
            };
            let lucid_op = format!("{}.{operation}", names::writing(&token));
            (lucid_op, format!("{asset}-{operation}? {token}"), args)
        }
    };
    let args: Vec<(Value, Ty)> = args.into_iter().collect::<Option<_>>()?;
    let lucid_args: Vec<String> = args.iter().map(|(v, t)| lucid(v, t, deployer)).collect();
    let clarity_args: Vec<String> = args.iter().map(|(v, _)| clarity(v)).collect();
    Some((
        format!("{lucid_op}({})", lucid_args.join(", ")),
        format!("({clarity_op} {})", clarity_args.join(" ")),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{self, list, optional, response, tuple};

    const DEPLOYER: &str = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM";
    fn ty(abi: Json) -> Ty {
        types::from_written(&abi)
    }

    // Each kind of value, read from the JSON of the SDK and written back, in Lucid where its type is
    // known and where it is not, and in Clarity: the escapes of a string, a field in its Lucid
    // spelling, a contract of the deployer, an integer at its bounds.
    #[test]
    fn a_value_is_written_in_lucid_and_in_clarity() {
        let quote = tuple(vec![
            types::clarity_field("amount-due", Ty::Uint),
            types::clarity_field("Raw", optional(Ty::Buff(2))),
            types::clarity_field("seller", Ty::Principal),
        ]);
        let cases: Vec<(Json, Ty, &str, &str, &str)> = vec![
            (json!({"type": "uint", "value": "100"}), Ty::Uint, "100", "100u", "u100"),
            (json!({"type": "int", "value": "-170141183460469231731687303715884105728"}), Ty::Int,
             "-170141183460469231731687303715884105728", "-170141183460469231731687303715884105728",
             "-170141183460469231731687303715884105728"),
            (json!({"type": "uint", "value": "340282366920938463463374607431768211455"}), Ty::Uint,
             "340282366920938463463374607431768211455", "340282366920938463463374607431768211455u",
             "u340282366920938463463374607431768211455"),
            (json!({"type": "true"}), Ty::Bool, "true", "true", "true"),
            (json!({"type": "ascii", "value": "a \"b\"\\\n"}), Ty::Ascii(9), r#""a \"b\"\\\n""#, r#""a \"b\"\\\n""#, r#""a \"b\"\\\n""#),
            (json!({"type": "utf8", "value": "café 😀"}), Ty::Utf8(6), r#"u"caf\u{e9} \u{1f600}""#, r#"u"caf\u{e9} \u{1f600}""#, r#"u"caf\u{e9} \u{1f600}""#),
            (json!({"type": "buffer", "value": "00ff"}), Ty::Buff(2), "0x00ff", "0x00ff", "0x00ff"),
            (json!({"type": "contract", "value": format!("{DEPLOYER}.clarity-coin")}), Ty::Principal,
             ".clarity_coin", ".clarity_coin", "'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.clarity-coin"),
            (json!({"type": "contract", "value": "SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2"}), Ty::Principal,
             "'SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2", "'SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2",
             "'SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2"),
            (json!({"type": "ok", "value": {"type": "some", "value": {"type": "uint", "value": "1"}}}),
             response(optional(Ty::Uint), Ty::Uint), "ok(some(1))", "ok(some(1u))", "(ok (some u1))"),
            (json!({"type": "err", "value": {"type": "uint", "value": "7"}}), response(Ty::Bool, Ty::Uint), "err(7)", "err(7u)", "(err u7)"),
            (json!({"type": "list", "value": []}), list(Ty::Uint, 3), "[]", "[]", "(list)"),
            (json!({"type": "list", "value": [{"type": "some", "value": {"type": "uint", "value": "1"}}, {"type": "none"}]}),
             list(optional(Ty::Uint), 3), "[some(1), none]", "[some(1u), none]", "(list (some u1) none)"),
            (json!({"type": "tuple", "value": {"seller": {"type": "address", "value": "ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5"},
                "amount-due": {"type": "uint", "value": "5"}, "Raw": {"type": "none"}}}), quote,
             "{ `Raw`: none, amount_due: 5, seller: 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5 }",
             "{ `Raw`: none, amount_due: 5u, seller: 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5 }",
             "{ Raw: none, amount-due: u5, seller: 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5 }"),
        ];
        for (sdk, ty, typed, untyped, written) in cases {
            let v = from_sdk(&sdk).unwrap();
            assert_eq!(lucid(&v, &ty, Some(DEPLOYER)), typed, "{sdk}");
            assert_eq!(lucid(&v, &Ty::Unknown, Some(DEPLOYER)), untyped, "{sdk}");
            assert_eq!(clarity(&v), written, "{sdk}");
            assert_eq!(read(written, Some(DEPLOYER)), Ok(v.clone()), "{written}");
            let sdk: Json = serde_json::from_str(&to_sdk(&v)).unwrap();
            assert_eq!(from_sdk(&sdk), Ok(v.clone()));
            assert_eq!(fits(&v, &ty), Ok(()), "{written}");
        }
        assert_eq!(
            from_sdk(&json!({"type": "uint", "value": "-1"})),
            Err(r#"not a Clarity value: {"type":"uint","value":"-1"}"#.into())
        );
        assert_eq!(contract("my_token"), "`my_token`");
    }

    // Clarity typed in, as in Clarinet's console: the forms of a tuple, a contract of the deployer,
    // and what is refused, at its place; a value checked against its type.
    #[test]
    fn clarity_is_read_and_checked_against_a_type() {
        let pair = read("(tuple (b u2) (a 0x))", None).unwrap();
        assert_eq!(pair, read("{ a: 0x, b: u2 }", None).unwrap());
        assert_eq!(
            read("  .token ", Some(DEPLOYER)),
            Ok(Value::Principal(format!("{DEPLOYER}.token")))
        );
        let refused = |text: &str| read(text, Some(DEPLOYER)).unwrap_err();
        assert_eq!(refused("(+ u1 u2)").0, "an expression is not a value: write a value, such as `u1`, `(some u1)`, `(list u1 u2)` or `{ a: u1 }`");
        assert_eq!(
            refused("u1 u2"),
            ("one value is expected, and this follows it".into(), 3, 5)
        );
        assert_eq!(
            refused("tx-sender"),
            ("`tx-sender` is not a value".into(), 0, 9)
        );
        assert_eq!(
            refused("u340282366920938463463374607431768211456").0,
            "out of range"
        );
        assert_eq!(
            refused("\"café\"").0,
            "a character outside ASCII: a string-ascii cannot hold it"
        );
        assert_eq!(refused("(some u1").0, "`)` is expected here");
        assert_eq!(
            refused("{ a: u1, a: u2 }").0,
            "a tuple has at least one field, each once"
        );
        assert_eq!(
            refused("0x0"),
            (
                "a buffer is `0x` and pairs of hexadecimal digits".into(),
                0,
                3
            )
        );
        assert_eq!(refused(""), ("a value is expected".into(), 0, 0));
        assert_eq!(read(".token", None).unwrap_err().0, "no deployer here");

        let checked = |text: &str, abi: Json| fits(&read(text, Some(DEPLOYER)).unwrap(), &ty(abi));
        assert_eq!(
            checked("-1", json!("uint128")),
            Err("uint is expected, not an int".into())
        );
        assert_eq!(
            checked("0x0102", json!({"buffer": {"length": 1}})),
            Err("(buff 1) holds at most 1 bytes, and this one has 2".into())
        );
        assert_eq!(
            checked(
                "{ a: u1 }",
                json!({"tuple": [{"name": "a", "type": "uint128"}, {"name": "b", "type": "bool"}]})
            ),
            Err("the field `b` is missing".into())
        );
        assert_eq!(
            checked(
                "'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5",
                json!("trait_reference")
            ),
            Err(CONTRACT_EXPECTED.into())
        );
        assert_eq!(checked(".token", json!("trait_reference")), Ok(()));
        assert_eq!(
            checked(
                "(err u1)",
                json!({"response": {"ok": "bool", "error": "uint128"}})
            ),
            Ok(())
        );
    }

    // Types in both spellings, what a constant declares for a trait reference, what is left to
    // Clarinet read as unknown or bounded, a value to start from, and the events of a call.
    #[test]
    fn types_samples_and_events_are_written_in_both_languages() {
        let abi = json!({"response": {"ok": {"tuple": [{"name": "amount-due", "type": {"list": {"type": "int128", "length": 2}}}]}, "error": {"optional": {"string-utf8": {"length": 4}}}}});
        assert_eq!(
            ty(abi.clone()).to_string(),
            "Result<{ amount_due: List<int, 2> }, Utf8<4>?>"
        );
        assert_eq!(
            clarity_type(&ty(abi.clone())),
            "(response { amount-due: (list 2 int) } (optional (string-utf8 4)))"
        );
        assert_eq!(
            clarity(&sample(&ty(abi), DEPLOYER)),
            "(ok { amount-due: (list) })"
        );
        assert_eq!(
            declarable(&ty(json!({"optional": "trait_reference"}))).to_string(),
            "principal?"
        );
        assert_eq!(ty(json!({"unknown": null})), Ty::Unknown);
        assert_eq!(ty(json!({"unknown": "uint128"})).to_string(), "uint");
        assert_eq!(
            ty(json!({"response": {"ok": {"unknown": null}, "error": "uint128"}})).to_string(),
            "Result<…, uint>"
        );
        let wallet = "ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5";
        let events = [
            (
                json!({"event": "ft_mint_event", "data": {"asset_identifier": format!("{DEPLOYER}.clarity-coin::clarity-coin"), "recipient": wallet, "amount": "100"}}),
                format!("clarity_coin.mint(100, '{wallet})"),
                format!("(ft-mint? clarity-coin u100 '{wallet})"),
            ),
            (
                json!({"event": "nft_transfer_event", "data": {"asset_identifier": format!("{DEPLOYER}.collectible::Collectible"), "sender": DEPLOYER, "recipient": format!("{DEPLOYER}.market"), "value": {"type": "uint", "value": "1"}, "raw_value": "0x01"}}),
                format!("`Collectible`.transfer(1u, '{DEPLOYER}, .market)"),
                format!("(nft-transfer? Collectible u1 '{DEPLOYER} '{DEPLOYER}.market)"),
            ),
            (
                json!({"event": "stx_transfer_event", "data": {"amount": "5", "sender": wallet, "recipient": DEPLOYER, "memo": ""}}),
                format!("stx.transfer(5, '{wallet}, '{DEPLOYER})"),
                format!("(stx-transfer? u5 '{wallet} '{DEPLOYER})"),
            ),
            (
                json!({"event": "stx_transfer_event", "data": {"amount": "5", "sender": wallet, "recipient": DEPLOYER, "memo": "0x0102"}}),
                format!("stx.transfer_memo(5, '{wallet}, '{DEPLOYER}, 0x0102)"),
                format!("(stx-transfer-memo? u5 '{wallet} '{DEPLOYER} 0x0102)"),
            ),
            (
                json!({"event": "print_event", "data": {"contract_identifier": format!("{DEPLOYER}.token"), "topic": "print", "value": {"type": "tuple", "value": {"total-due": {"type": "uint", "value": "2"}}}}}),
                "print({ total_due: 2u })".into(),
                "(print { total-due: u2 })".into(),
            ),
        ];
        for (e, lucid, clarity) in events {
            assert_eq!(event(&e, Some(DEPLOYER)), Some((lucid, clarity)));
        }
        assert_eq!(
            event(&json!({"event": "stx_lock_event", "data": {}}), None),
            None
        );
    }
}
