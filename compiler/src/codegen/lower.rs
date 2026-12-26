use crate::codegen::{luau_ast::{LuauExpr, LuauStmt}, statements::{Statement, VarKind}};
use crate::lexer::{LiteralValue, expr::Expr};

pub fn lower_stmt(stmt: &Statement) -> Option<LuauStmt> {
    match stmt {
        Statement::Variable { names, init, kind, is_public } => {
            let [binding] = names.as_slice() else {
                return None
            };
            
            let init = match init {
                Some(expr) => Some(lower_expr(expr)?),
                None => None,
            };

            Some(LuauStmt::Local {
                is_export: *is_public,
                is_const: match kind {
                    VarKind::Let => false,
                    VarKind::Const => true,
                },
                name: binding.name.lexeme.clone(),
                type_: binding
                    .type_
                    .as_ref()
                    .map(|t| t.to_luau()),
                init,
            })
        }

        Statement::Expression(_)
        | Statement::Block(_)
        | Statement::If { .. }
        | Statement::Loop(_)
        | Statement::While { .. }
        | Statement::For { .. }
        | Statement::Function { .. }
        | Statement::Return(_)
        | Statement::Continue
        | Statement::Break => None,
    }
}

pub fn lower_expr(expr: &Expr) -> Option<LuauExpr> {
    match expr {
        Expr::Literal(value) => lower_literal(value),

        Expr::Grouping(_)
        | Expr::Variable(_)
        | Expr::Assign { .. }
        | Expr::Field { .. }
        | Expr::Table { .. }
        | Expr::Binary { .. }
        | Expr::Unary { .. }
        | Expr::Call { .. }
        | Expr::IfExpr { .. } => None,
    }
}

fn lower_literal(value: &LiteralValue) -> Option<LuauExpr> {
    match value {
        LiteralValue::NumberValue(n) => Some(LuauExpr::Number(*n)),
        LiteralValue::StringValue(s) => Some(LuauExpr::Str(s.clone())),
        LiteralValue::DecoratorValue(_) => None,
        LiteralValue::True => Some(LuauExpr::True),
        LiteralValue::False => Some(LuauExpr::False),
        LiteralValue::Nil => Some(LuauExpr::Nil),
    }
}