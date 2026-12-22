#![allow(dead_code)]
use crate::codegen::{
    emitter::Emitter,
    luau_ast::{LuauExpr, LuauStmt}
};

pub struct Printer<'p, 'e> {
    emitter: &'p mut Emitter<'e>,
}

impl<'p, 'e> Printer<'p, 'e> {
    pub fn new(emitter: &'p mut Emitter<'e>) -> Self {
        Self { emitter }
    }

    pub fn stmt(&mut self, stmt: &LuauStmt) {
        match stmt {
            LuauStmt::Local { is_const, name, init } => {
                let literal = match *is_const {
                    false => "local",
                    true => "const",
                };
                self.emitter.word(literal);
                self.emitter.word(name);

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
            LuauExpr::Str(s) => self.emitter.word(&format!("\"{s}\"")),
            LuauExpr::True => self.emitter.word("true"),
            LuauExpr::False => self.emitter.word("false"),
            LuauExpr::Nil => self.emitter.word("nil"),
        }
    }
}