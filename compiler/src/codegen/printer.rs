#![allow(dead_code)]
use crate::codegen::{
    emitter::Emitter,
    luau_ast::{LuauExpr, LuauStmt}
};

const STRING_ESCAPES: &[(char, &str)] = &[
    ('\n', "\\n"),
    ('\r', "\\r"),
    ('\t', "\\t"),
    ('\0', "\\0"),
    ('\\', "\\\\"),
    ('"', "\\\""),
];

pub struct Printer<'p, 'e> {
    emitter: &'p mut Emitter<'e>,
}

impl<'p, 'e> Printer<'p, 'e> {
    pub fn new(emitter: &'p mut Emitter<'e>) -> Self {
        Self { emitter }
    }

    pub fn stmt(&mut self, stmt: &LuauStmt) {
        match stmt {
            LuauStmt::Local { is_export, is_const, name, type_, init } => {
                if *is_export {
                    self.emitter.word("export");
                }
                
                let literal = match *is_const {
                    false => "local",
                    true => "const",
                };
                self.emitter.word(literal);
                
                match type_ {
                    Some(t) => self.emitter.word(&format!("{name}: {t}")),
                    None => self.emitter.word(name),
                }

                if let Some(expr) = init {
                    self.emitter.op("=");
                    self.expr(expr);
                }
            }
        }

        self.emitter.newline();
    }

    fn expr(&mut self, expr: &LuauExpr) {
        match expr {
            LuauExpr::Number(n) => self.emitter.word(&n.to_string()),
            LuauExpr::Str(s) => self.emitter.word(&quote_string(s)),
            LuauExpr::True => self.emitter.word("true"),
            LuauExpr::False => self.emitter.word("false"),
            LuauExpr::Nil => self.emitter.word("nil"),
        }
    }
}

pub fn quote_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');

    for ch in value.chars() {
        match STRING_ESCAPES.iter().find(|(c, _)| *c == ch) {
            Some((_, esc)) => out.push_str(esc),
            None if ch.is_control() => out.push_str(&format!("\\u{{{:x}}}", ch as u32)),
            None => out.push(ch),
        }
    }

    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_escapes() {
        assert_eq!(quote_string("a\"b\\c\n"), r#""a\"b\\c\n""#);
    }
}