//! Data model for a finite sequence of immutable fields and guarded results.
//! Only earlier fields are addressable. There is no call stack or name lookup
//! outside a single row. Expressions have fixed depth, even on rejected inputs.
use super::{identifier, pattern, text::Label, UNSUPPORTED};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::fmt;

enum Term {
    Field(usize),
    Constant(Value),
}

fn number(value: &Value) -> Result<f64> {
    value
        .as_f64()
        .filter(|n| n.abs() <= 1e12)
        .context("Expected a small number.")
}

// Maximum serialized size of one value in the reference checker. Account
// for its ASCII escapes and spaces after commas, before cloning any inputs.
fn bounded_size(v: &Value, depth: usize) -> Result<usize> {
    ensure!(depth <= 5, "Excessive value nesting.");
    let size = match v {
        Value::Array(a) => {
            ensure!(a.len() <= 64, "Too many list elements.");
            let mut size = 2 + 2 * a.len().saturating_sub(1);
            for item in a {
                size += bounded_size(item, depth + 1)?;
                ensure!(size <= 8192, "List value too large.");
            }
            size
        }
        Value::String(s) => {
            ensure!(s.len() <= 4096, "Text value too large.");
            crate::dump(s).len()
        }
        Value::Object(_) => bail!(UNSUPPORTED),
        _ => v.to_string().len(),
    };
    ensure!(size <= 8192, "Value too large.");
    Ok(size)
}

fn integer(s: &str) -> Result<i64> {
    ensure!(
        pattern!(r"^-?(?:0|[1-9][0-9]{0,12})$").is_match(s),
        UNSUPPORTED
    );
    let n = s.parse::<i64>().ok().context(UNSUPPORTED)?;
    ensure!(n.abs() <= 1_000_000_000_000, UNSUPPORTED);
    Ok(n)
}

impl Term {
    fn parse(s: &str, fields: &[&str]) -> Result<Self> {
        if let Some(i) = fields.iter().position(|name| *name == s) {
            return Ok(Term::Field(i));
        }
        let value = match s {
            "True" | "False" => Value::Bool(s == "True"),
            _ if s.starts_with('[') && s.ends_with(']') => {
                let list = s[1..s.len() - 1]
                    .split(',')
                    .map(|x| integer(x.trim()).map(Value::from))
                    .collect::<Result<Vec<_>>>()?;
                ensure!(list.len() <= 16, "Too many list elements.");
                Value::Array(list)
            }
            _ => Value::from(integer(s)?),
        };
        Ok(Term::Constant(value))
    }

    fn get<'a>(&'a self, row: &'a [Value]) -> &'a Value {
        match self {
            Self::Field(i) => &row[*i],
            Self::Constant(value) => value,
        }
    }

    fn render(&self, fields: &[&str]) -> String {
        match self {
            Self::Field(i) => fields[*i].to_owned(),
            Self::Constant(Value::Bool(b)) => if *b { "True" } else { "False" }.to_owned(),
            Self::Constant(v) => v.to_string().replace(',', ", "),
        }
    }
}

#[derive(Clone, Copy)]
enum Op {
    Less(bool),
    Greater(bool),
    Equal,
    Different,
    In,
    Min,
    Max,
    Multiply,
}

impl Op {
    fn apply(self, a: &Value, b: &Value) -> Result<Value> {
        let x = number(a)?;
        if matches!(self, Self::In) {
            let items = b.as_array().context(UNSUPPORTED)?;
            ensure!(items.len() <= 64, UNSUPPORTED);
            let mut found = false;
            for item in items {
                found |= x == number(item)?;
            }
            return Ok(found.into());
        }
        let y = number(b)?;
        Ok(match self {
            Self::Less(inclusive) => (x < y || (inclusive && x == y)).into(),
            Self::Greater(inclusive) => (x > y || (inclusive && x == y)).into(),
            Self::Equal => (x == y).into(),
            Self::Different => (x != y).into(),
            Self::Min | Self::Max => {
                let use_b = if matches!(self, Self::Min) {
                    y < x
                } else {
                    y > x
                };
                if use_b { b } else { a }.clone()
            }
            Self::Multiply => {
                let n = a.as_i64().context(UNSUPPORTED)?;
                let by = b.as_i64().context(UNSUPPORTED)?;
                let value = n.checked_mul(by).context("Product too large.")?;
                ensure!(
                    value.unsigned_abs() < 1_000_000_000_000_000_000,
                    "Product too large."
                );
                value.into()
            }
            Self::In => unreachable!(),
        })
    }
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Less(false) => "<",
            Self::Less(true) => "<=",
            Self::Greater(false) => ">",
            Self::Greater(true) => ">=",
            Self::Equal => "==",
            Self::Different => "!=",
            Self::In => "in",
            Self::Min => "min",
            Self::Max => "max",
            Self::Multiply => "*",
        })
    }
}

enum Expr<'a> {
    Single(Term),
    Not(Term),
    Pair(Op, Term, Term),
    Label(usize, Label<'a>),
}

impl<'a> Expr<'a> {
    fn parse(s: &'a str, fields: &[&str]) -> Result<Self> {
        let term = |t: &str| Term::parse(t.trim(), fields);
        if s.contains('.') {
            let label = Label::parse(s)?;
            let index = fields
                .iter()
                .position(|&name| name == label.receiver)
                .context(UNSUPPORTED)?;
            return Ok(Self::Label(index, label));
        }
        if let Some(x) = s.strip_prefix("not ") {
            return Ok(Self::Not(term(x)?));
        }
        if let Some(c) = pattern!(r"^(min|max)\(([^,]+),([^,]+)\)$").captures(s) {
            ensure!(!fields.contains(&&c[1]), "Shadowed built-in.");
            let op = if &c[1] == "min" { Op::Min } else { Op::Max };
            return Ok(Self::Pair(op, term(&c[2])?, term(&c[3])?));
        }
        for (token, op) in [
            ("<=", Op::Less(true)),
            (">=", Op::Greater(true)),
            ("<", Op::Less(false)),
            (">", Op::Greater(false)),
            ("==", Op::Equal),
            ("!=", Op::Different),
            (" in ", Op::In),
            ("*", Op::Multiply),
        ] {
            if let Some((a, b)) = s.split_once(token) {
                return Ok(Self::Pair(op, term(a)?, term(b)?));
            }
        }
        Ok(Self::Single(term(s)?))
    }

    fn render(&self, fields: &[&str]) -> String {
        match self {
            Self::Single(x) => x.render(fields),
            Self::Not(x) => format!("not {}", x.render(fields)),
            Self::Pair(op @ (Op::Min | Op::Max), a, b) => {
                format!("{op}({}, {})", a.render(fields), b.render(fields))
            }
            Self::Pair(op, a, b) => format!("{} {op} {}", a.render(fields), b.render(fields)),
            Self::Label(_, label) => label.to_string(),
        }
    }

    fn value(&self, row: &[Value]) -> Result<Value> {
        match self {
            Self::Single(x) => Ok(x.get(row).clone()),
            Self::Not(x) => Ok((!x.get(row).as_bool().context(UNSUPPORTED)?).into()),
            Self::Pair(op, a, b) => op.apply(a.get(row), b.get(row)),
            Self::Label(index, label) => Ok(label
                .transform(row[*index].as_str().context("Expected text.")?)?
                .into()),
        }
    }
}

enum Step {
    Bind(usize),
    Guard(Term),
    Output,
}

pub(super) struct Model<'a> {
    name: &'a str,
    fields: Vec<&'a str>,
    arity: usize,
    steps: Vec<(Step, Expr<'a>)>,
}

impl<'a> Model<'a> {
    pub fn parse(source: &'a str) -> Result<Self> {
        crate::clean(source, 4096, false)?;
        ensure!(
            source.is_ascii()
                && !source.contains('\t')
                && !source.replace("\r\n", "\n").contains('\r'),
            UNSUPPORTED
        );
        let mut lines = source.lines().map(str::trim_end).filter(|s| !s.is_empty());
        let header = lines.next().context(UNSUPPORTED)?;
        let (name, args) = header
            .strip_prefix("def ")
            .and_then(|h| h.strip_suffix("):"))
            .and_then(|h| h.split_once('('))
            .context(UNSUPPORTED)?;
        identifier(name)?;
        let mut fields = Vec::new();
        for arg in args.split(',').map(str::trim) {
            identifier(arg)?;
            ensure!(
                name != arg && !fields.contains(&arg) && fields.len() < 6,
                "Invalid parameters."
            );
            fields.push(arg);
        }
        let arity = fields.len();
        let mut steps = Vec::new();
        while let Some(line) = lines.next() {
            ensure!(steps.len() < 16, "Too many fields or guards.");
            let line = line.strip_prefix("    ").context(UNSUPPORTED)?;
            if let Some(x) = line.strip_prefix("return ") {
                let expr = Expr::parse(x.trim(), &fields)?;
                ensure!(lines.next().is_none(), "Unexpected statement after return.");
                steps.push((Step::Output, expr));
                return Ok(Self {
                    name,
                    fields,
                    arity,
                    steps,
                });
            }
            if let Some(test) = line.strip_prefix("if ").and_then(|s| s.strip_suffix(':')) {
                let result = lines
                    .next()
                    .and_then(|s| s.strip_prefix("        return "))
                    .context(UNSUPPORTED)?;
                steps.push((
                    Step::Guard(Term::parse(result.trim(), &fields)?),
                    Expr::parse(test.trim(), &fields)?,
                ));
            } else {
                let (key, rhs) = line.split_once(" = ").context(UNSUPPORTED)?;
                identifier(key)?;
                ensure!(!fields.contains(&key), "Cannot redefine a field.");
                steps.push((Step::Bind(fields.len()), Expr::parse(rhs.trim(), &fields)?));
                fields.push(key);
            }
        }
        bail!("A final return is required.")
    }

    pub fn signature(&self) -> Vec<String> {
        std::iter::once(self.name)
            .chain(self.fields[..self.arity].iter().copied())
            .map(str::to_owned)
            .collect()
    }

    pub fn render(&self) -> Result<String> {
        let mut text = format!(
            "def {}({}):\n",
            self.name,
            self.fields[..self.arity].join(", ")
        );
        for (step, expr) in &self.steps {
            let value = expr.render(&self.fields);
            text += &match step {
                Step::Bind(i) => format!("    {} = {value}\n", self.fields[*i]),
                Step::Guard(out) => format!(
                    "    if {value}:\n        return {}\n",
                    out.render(&self.fields)
                ),
                Step::Output => format!("    return {value}\n"),
            };
        }
        crate::clean(&text, 4096, false)?;
        Ok(text)
    }

    pub fn rewrite(&mut self, backend: &str, tactics: &[&str]) -> Result<()> {
        match backend {
            "repair" => {}
            "fixture" => {
                let mut changed = false;
                for (_, expr) in &mut self.steps {
                    if let Expr::Label(_, label) = expr {
                        changed |= label.add_fixture_trim();
                    }
                }
                ensure!(changed, "The fixture requires a plain lowercase label.");
            }
            _ => bail!("Unavailable offline backend."),
        }
        for &tactic in tactics {
            ensure!(
                matches!(
                    tactic,
                    "advice" | "inclusive" | "exclusive" | "whitespace" | "compact" | "casefold"
                ),
                "Unknown tactic."
            );
            for (_, expr) in &mut self.steps {
                match expr {
                    Expr::Pair(Op::Less(include) | Op::Greater(include), _, _)
                        if matches!(tactic, "inclusive" | "exclusive") =>
                    {
                        *include = tactic == "inclusive"
                    }
                    Expr::Label(_, label) => label.rewrite(tactic),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub fn result(&self, args: &[Value]) -> Result<Value> {
        ensure!(args.len() == self.arity, "Check arity mismatch.");
        for arg in args {
            bounded_size(arg, 0)?;
        }
        let mut row = args.to_owned();
        for (step, expr) in &self.steps {
            let value = expr.value(&row)?;
            bounded_size(&value, 0)?;
            match step {
                Step::Bind(_) => row.push(value),
                Step::Guard(out) => {
                    if value.as_bool().context("Expected a boolean guard.")? {
                        return Ok(out.get(&row).clone());
                    }
                }
                Step::Output => return Ok(value),
            }
        }
        bail!("Missing result.")
    }
}
