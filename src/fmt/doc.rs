// The document the formatter lays out: text, the places where a line may break, and groups,
// printed by the algorithm of Wadler's "prettier printer" as Prettier implements it. A group is
// printed on one line when it fits in the width together with what follows it up to the next
// possible break; otherwise each of its lines breaks. Groups are decided from the outside in.
use std::collections::HashMap;

// The width of a line, in characters, and the indentation of one level.
pub const WIDTH: usize = 100;
pub const INDENT: usize = 4;

#[derive(Clone, Debug)]
pub enum Doc {
    Nil,
    Text(String),
    // Text that holds line breaks, printed as written: a block comment over several lines, a
    // string that holds a line break, a `clarity` block.
    Verbatim(String),
    Concat(Vec<Doc>),
    Indent(Box<Doc>),
    Group(Box<Group>),
    // A space, or a line break when its group breaks.
    Line,
    // Nothing, or a line break when its group breaks.
    SoftLine,
    // Always a line break: the groups around it break.
    HardLine,
    // A line break, unless the line holds nothing yet: before a comment on its own line.
    FreshLine,
    // The first document when the group (named by its id, or the enclosing one) breaks, the
    // second otherwise: a trailing comma, the `{` after a condition that breaks.
    IfBreak(Box<Doc>, Box<Doc>, Option<usize>),
    // A comment that ends its line, printed before the next line break. No text may follow it
    // on its line: a group that would put some there breaks.
    LineSuffix(String),
    // After a group (named by its id) that a closing bracket may end: a space when the group
    // stays on one line, or when it breaks and the current line is that bracket, at the
    // indentation of the line that opened it, with room for what follows; a line break
    // otherwise. The `{` after a condition written between parentheses: `) {`.
    AfterClose(usize),
}
#[derive(Clone, Debug)]
pub struct Group {
    pub id: Option<usize>,
    // Breaks whatever the width: it holds a forced line break.
    pub broken: bool,
    pub contents: Doc,
    // Other layouts, tried in order when `contents` does not fit on one line; the last one is
    // printed broken. For a call whose last argument may break alone: `f(a, {` … `})`.
    pub states: Vec<Doc>,
}
pub fn text(s: impl Into<String>) -> Doc {
    Doc::Text(s.into())
}
pub fn concat(parts: Vec<Doc>) -> Doc {
    Doc::Concat(parts)
}
pub fn indent(d: Doc) -> Doc {
    Doc::Indent(Box::new(d))
}
fn new_group(contents: Doc, id: Option<usize>, states: Vec<Doc>) -> Doc {
    Doc::Group(Box::new(Group {
        id,
        broken: false,
        contents,
        states,
    }))
}
pub fn group(d: Doc) -> Doc {
    new_group(d, None, vec![])
}
pub fn group_id(d: Doc, id: usize) -> Doc {
    new_group(d, Some(id), vec![])
}
// The first layout that fits on one line, else the last one, broken.
pub fn conditional(mut states: Vec<Doc>) -> Doc {
    let contents = states.remove(0);
    new_group(contents, None, states)
}
pub fn if_break(broken: Doc, flat: Doc, id: Option<usize>) -> Doc {
    Doc::IfBreak(Box::new(broken), Box::new(flat), id)
}
// The same document, its outermost group broken.
pub fn broken(d: Doc) -> Doc {
    match d {
        Doc::Group(mut g) => {
            g.broken = true;
            Doc::Group(g)
        }
        // The comments before a token come first; its group is last.
        Doc::Concat(mut parts) if !parts.is_empty() => {
            let last = parts.pop().expect("not empty");
            parts.push(broken(last));
            Doc::Concat(parts)
        }
        other => other,
    }
}
// The document on one line: its groups never break, but a comment that ends its line still
// breaks it.
pub fn flat(d: Doc) -> Doc {
    match d {
        Doc::Group(g) => flat(g.contents),
        Doc::Concat(parts) => concat(parts.into_iter().map(flat).collect()),
        Doc::Indent(d) => indent(flat(*d)),
        Doc::Line | Doc::AfterClose(_) => text(" "),
        Doc::SoftLine => Doc::Nil,
        Doc::IfBreak(_, f, _) => flat(*f),
        other => other,
    }
}
// The width of the document on one line, `None` when it cannot stand on one line.
pub fn flat_width(d: &Doc) -> Option<usize> {
    Some(match d {
        Doc::Nil | Doc::SoftLine => 0,
        Doc::Text(s) => width(s),
        Doc::Line | Doc::AfterClose(_) => 1,
        Doc::Verbatim(s) if !s.contains('\n') => width(s),
        Doc::Concat(parts) => parts.iter().map(flat_width).sum::<Option<usize>>()?,
        Doc::Indent(d) => flat_width(d)?,
        Doc::Group(g) => flat_width(&g.contents)?,
        Doc::IfBreak(_, f, _) => flat_width(f)?,
        Doc::Verbatim(_) | Doc::HardLine | Doc::FreshLine | Doc::LineSuffix(_) => return None,
    })
}
// Whether the document holds a forced line break: a hard line, a text over several lines, or a
// group already broken. A comment that ends its line forces none by itself: it only lets no text
// follow it on its line (`Printer::fits`), so a group whose last token it trails can stay on one
// line.
pub fn will_break(d: &Doc) -> bool {
    match d {
        Doc::HardLine | Doc::FreshLine => true,
        Doc::Verbatim(s) => s.contains('\n'),
        Doc::Concat(parts) => parts.iter().any(will_break),
        Doc::Indent(d) => will_break(d),
        Doc::Group(g) => g.broken || will_break(&g.contents),
        // The broken layout only counts once its group breaks.
        Doc::IfBreak(_, flat, _) => will_break(flat),
        Doc::Nil
        | Doc::Text(_)
        | Doc::Line
        | Doc::SoftLine
        | Doc::LineSuffix(_)
        | Doc::AfterClose(_) => false,
    }
}
// Whether the document holds a comment that ends its line: text after it goes to the next line.
pub fn ends_a_line(d: &Doc) -> bool {
    match d {
        Doc::LineSuffix(_) => true,
        Doc::Concat(parts) => parts.iter().any(ends_a_line),
        Doc::Indent(d) => ends_a_line(d),
        Doc::Group(g) => ends_a_line(&g.contents) || g.states.iter().any(ends_a_line),
        Doc::IfBreak(b, f, _) => ends_a_line(b) || ends_a_line(f),
        _ => false,
    }
}
// Whether the last thing the document prints is a comment that ends its line.
pub fn ends_with_comment(d: &Doc) -> bool {
    match d {
        Doc::LineSuffix(_) => true,
        Doc::Concat(parts) => parts
            .iter()
            .rev()
            .find(|p| !matches!(p, Doc::Nil))
            .is_some_and(ends_with_comment),
        Doc::Indent(d) => ends_with_comment(d),
        Doc::Group(g) => ends_with_comment(&g.contents),
        Doc::IfBreak(b, f, _) => ends_with_comment(b) || ends_with_comment(f),
        _ => false,
    }
}
// Marks broken every group that holds a forced line break. A group with other layouts is not
// marked: one of them may still fit.
fn propagate(d: &mut Doc) -> bool {
    match d {
        Doc::HardLine | Doc::FreshLine => true,
        Doc::Verbatim(s) => s.contains('\n'),
        Doc::Concat(parts) => parts.iter_mut().fold(false, |b, p| propagate(p) | b),
        Doc::Indent(d) => propagate(d),
        Doc::Group(g) => {
            let inner = propagate(&mut g.contents);
            for s in &mut g.states {
                propagate(s);
            }
            if g.states.is_empty() {
                g.broken |= inner;
            }
            g.broken
        }
        Doc::IfBreak(b, flat, _) => {
            propagate(b);
            propagate(flat)
        }
        Doc::Nil
        | Doc::Text(_)
        | Doc::Line
        | Doc::SoftLine
        | Doc::LineSuffix(_)
        | Doc::AfterClose(_) => false,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Flat,
    Break,
}
fn width(s: &str) -> usize {
    s.chars().count()
}
// The text of the document, laid out in `WIDTH` columns.
pub fn print(mut doc: Doc) -> String {
    propagate(&mut doc);
    let mut p = Printer {
        out: String::new(),
        column: 0,
        suffixes: vec![],
        modes: HashMap::new(),
        starts: HashMap::new(),
    };
    p.run(&doc);
    p.out
}
struct Printer {
    out: String,
    column: usize,
    // The comments that end the current line, printed before the next line break.
    suffixes: Vec<String>,
    // How each group with an id was printed.
    modes: HashMap<usize, Mode>,
    // Where each group with an id starts in `out`.
    starts: HashMap<usize, usize>,
}
type Command<'d> = (usize, Mode, &'d Doc);
impl Printer {
    fn trim(&mut self) {
        let kept = self.out.trim_end_matches(' ').len();
        self.out.truncate(kept);
    }
    fn newline(&mut self, indent: usize) {
        self.trim();
        self.out.push('\n');
        self.out.push_str(&" ".repeat(indent));
        self.column = indent;
    }
    // Whether the current line holds only its indentation.
    fn fresh(&self) -> bool {
        let line = self.out.rsplit('\n').next().unwrap_or("");
        line.bytes().all(|b| b == b' ')
    }
    // Whether the group `id` broke over lines and the current line, its last one, stands at the
    // indentation `indent`: a closing bracket, at that of the line that opened it.
    fn closes(&self, id: usize, indent: usize) -> bool {
        let line = self.out.rsplit('\n').next().unwrap_or("");
        let start = self.starts.get(&id).copied().unwrap_or(self.out.len());
        self.modes.get(&id) == Some(&Mode::Break)
            && self.out[start..].contains('\n')
            && line.len() - line.trim_start_matches(' ').len() == indent
    }
    fn flush(&mut self) {
        for s in std::mem::take(&mut self.suffixes) {
            self.trim();
            self.out.push(' ');
            self.out.push_str(&s);
        }
    }
    fn run(&mut self, doc: &Doc) {
        let mut commands: Vec<Command> = vec![(0, Mode::Break, doc)];
        while let Some((ind, mode, d)) = commands.pop() {
            match d {
                Doc::Nil => {}
                Doc::Text(s) => {
                    self.out.push_str(s);
                    self.column += width(s);
                }
                Doc::Verbatim(s) => {
                    self.out.push_str(s);
                    match s.rfind('\n') {
                        Some(i) => self.column = width(&s[i + 1..]),
                        None => self.column += width(s),
                    }
                }
                Doc::Concat(parts) => {
                    commands.extend(parts.iter().rev().map(|p| (ind, mode, p)));
                }
                Doc::Indent(d) => commands.push((ind + INDENT, mode, d)),
                Doc::Group(g) => {
                    let flat = (ind, Mode::Flat, &g.contents);
                    let chosen = if !g.broken && (mode == Mode::Flat || self.fits(flat, &commands))
                    {
                        flat
                    } else if let Some((last, others)) = g.states.split_last() {
                        others
                            .iter()
                            .map(|s| (ind, Mode::Flat, s))
                            .find(|&s| self.fits(s, &commands))
                            .unwrap_or((ind, Mode::Break, last))
                    } else {
                        (ind, Mode::Break, &g.contents)
                    };
                    if let Some(id) = g.id {
                        self.modes.insert(id, chosen.1);
                        self.starts.insert(id, self.out.len());
                    }
                    commands.push(chosen);
                }
                Doc::AfterClose(id) => {
                    let space = text(" ");
                    let broke = self.modes.get(id) == Some(&Mode::Break);
                    let follows =
                        self.closes(*id, ind) && self.fits((ind, Mode::Flat, &space), &commands);
                    if !broke || follows {
                        self.out.push(' ');
                        self.column += 1;
                    } else {
                        self.flush();
                        self.newline(ind);
                    }
                }
                Doc::Line | Doc::SoftLine if mode == Mode::Flat => {
                    if matches!(d, Doc::Line) {
                        self.out.push(' ');
                        self.column += 1;
                    }
                }
                Doc::Line | Doc::SoftLine | Doc::HardLine | Doc::FreshLine => {
                    if matches!(d, Doc::FreshLine) && self.suffixes.is_empty() && self.fresh() {
                        continue;
                    }
                    self.flush();
                    self.newline(ind);
                }
                Doc::IfBreak(b, f, id) => {
                    let m = id
                        .and_then(|id| self.modes.get(&id).copied())
                        .unwrap_or(mode);
                    commands.push((ind, mode, if m == Mode::Break { b } else { f }));
                }
                Doc::LineSuffix(s) => self.suffixes.push(s.clone()),
            }
        }
        self.flush();
    }
    // Whether `next`, then the commands that follow it up to the next line break, fit in the
    // rest of the line. A comment that ends its line, pending or met on the way, lets no text
    // follow it.
    fn fits(&self, next: Command, rest: &[Command]) -> bool {
        let mut left = WIDTH as isize - self.column as isize;
        let mut suffix = !self.suffixes.is_empty();
        let mut stack: Vec<(Mode, &Doc)> = vec![(next.1, next.2)];
        let mut rest = rest.iter().rev();
        while left >= 0 {
            let Some((mode, d)) = stack
                .pop()
                .or_else(|| rest.next().map(|&(_, mode, d)| (mode, d)))
            else {
                return true;
            };
            match d {
                Doc::Nil => {}
                Doc::Text(s) => {
                    if suffix && !s.is_empty() {
                        return false;
                    }
                    left -= width(s) as isize;
                }
                Doc::Verbatim(s) => {
                    if suffix {
                        return false;
                    }
                    match s.find('\n') {
                        Some(i) => return left >= width(&s[..i]) as isize,
                        None => left -= width(s) as isize,
                    }
                }
                Doc::Concat(parts) => stack.extend(parts.iter().rev().map(|p| (mode, p))),
                Doc::Indent(d) => stack.push((mode, d)),
                Doc::Group(g) => {
                    let m = if g.broken { Mode::Break } else { mode };
                    let contents = match g.states.last() {
                        Some(last) if m == Mode::Break => last,
                        _ => &g.contents,
                    };
                    stack.push((m, contents));
                }
                Doc::Line | Doc::SoftLine if mode == Mode::Flat => {
                    if matches!(d, Doc::Line) {
                        left -= 1;
                    }
                }
                Doc::Line | Doc::SoftLine | Doc::HardLine | Doc::FreshLine => return true,
                Doc::IfBreak(b, f, id) => {
                    let m = match id {
                        Some(id) => self.modes.get(id).copied().unwrap_or(Mode::Flat),
                        None => mode,
                    };
                    stack.push((mode, if m == Mode::Break { b } else { f }));
                }
                // As a line break once its group broke, as a space before.
                Doc::AfterClose(id) => match self.modes.get(id) {
                    Some(Mode::Break) => return true,
                    _ => left -= 1,
                },
                Doc::LineSuffix(_) => suffix = true,
            }
        }
        false
    }
}
