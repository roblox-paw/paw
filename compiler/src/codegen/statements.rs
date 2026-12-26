#![allow(dead_code)]
use crate::lexer::{
    Token,
    expr::Expr,
    type_expr::TypeExpr,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VarKind {
    Let,
    Const,
}

#[derive(Debug)]
pub struct Binding {
    pub name: Token,
    pub type_: Option<TypeExpr>,
}

// this thing is for future
#[derive(Debug)]
pub struct Decorator {
    pub name: Token,
    pub args: Vec<(Token, Expr)>,
}

#[derive(Debug)]
pub enum Statement {
    Expression(Expr),
    Block(Vec<Statement>),
    Variable {
        names: Vec<Binding>,
        init: Option<Expr>,
        kind: VarKind,
        is_public: bool,
    },
    If {
        predicate: Expr,
        then: Box<Statement>,
        else_block: Option<Box<Statement>>,
    },
    Loop(Box<Statement>),
    While {
        condition: Expr,
        body: Box<Statement>,
    },
    For {
        ident: Vec<Token>,
        iter: Expr,
        step: Option<Expr>,
        body: Box<Statement>,
    },
    Function {
        name: Token,
        params: Vec<Binding>,

        ret: Option<TypeExpr>,
        body: Vec<Statement>,
        decorators: Vec<Decorator>,

        is_public: bool,
        is_async: bool,
    },
    Return(Vec<Expr>),
    Continue,
    Break,
}

impl Statement {
    // these must be last statement of their block
    pub fn ends_block(&self) -> bool {
        matches!(
            self,
            Statement::Return(_)
            | Statement::Break
            | Statement::Continue
        )
    }
}

impl std::fmt::Display for VarKind {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            VarKind::Let => write!(f, "let"),
            VarKind::Const => write!(f, "const"),
        }
    }
}

impl std::fmt::Display for Statement {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Statement::Expression(e) => write!(f, "(stmt {e})"),
            Statement::Block(statements) => {
                write!(f, "(block")?;
                for s in statements {
                    write!(f, " {s}")?;
                }
                write!(f, ")")
            }

            Statement::Variable { names, init, kind, .. } => {
                let names: Vec<&str> = names
                    .iter()
                    .map(|v| v.name.lexeme.as_str())
                    .collect();
                
                match init {
                    Some(e) => write!(f, "({kind} {} {e})", names.join(",")),
                    None => write!(f, "({kind} {})", names.join(",")),
                }
            }
            
            Statement::If { predicate, then, else_block } => match else_block {
                Some(e) => write!(f, "(if {predicate} {then} {e})"),
                None => write!(f, "(if {predicate} {then})"),
            }
            
            Statement::Loop(b) => write!(f, "(loop {b})"),
            Statement::While { condition, body } => {
                write!(f, "(while {condition} {body})")
            }

            Statement::For { ident, iter, .. } => {
                let names: Vec<&str> = ident
                    .iter()
                    .map(|v| v.lexeme.as_str())
                    .collect();

                write!(f, "(for [{}] in {iter})", names.join(", "))
            }

            Statement::Function { name, params, body, .. } => {
                write!(f, "(fn {}", name.lexeme)?;
                for p in params {
                    write!(f, " {}", p.name.lexeme)?;
                }
                for s in body {
                    write!(f, " {s}")?;
                }
                write!(f, ")")
            }

            Statement::Return(values) => {
                write!(f, "(return")?;
                for v in values {
                    write!(f, " {v}")?;
                }
                write!(f, ")")
            }

            Statement::Continue => write!(f, "(continue)"),
            Statement::Break => write!(f, "(break)"),
        }
    }
}
