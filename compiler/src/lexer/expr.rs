use super::*;

#[derive(Debug)]
pub enum TableKey {
    Ident(Token),    // name = value
    Computed(Expr),  // [expr]: value
    None,            // value or [index]: value
}

#[derive(Debug)]
pub struct TableField {
    pub key: TableKey,
    pub value: Expr,
}

#[derive(Debug)]
pub enum Expr {
    Literal(LiteralValue),
    Grouping(Box<Expr>),
    Variable(Token),

    Assign {
        target: Box<Expr>,
        operator: Token,
        value: Box<Expr>,
    },
    Field {
        name: Token,
        object: Box<Expr>,
    },
    Table {
        fields: Vec<TableField>,
        multiline: bool,
    },
    Binary {
        left: Box<Expr>,
        operator: Token,
        right: Box<Expr>,
    },
    Unary {
        operator: Token,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    IfExpr {
        predicate: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
}

impl Expr {
    pub fn as_number_literal(&self) -> Option<f64> {
        match self {
            Expr::Literal(LiteralValue::NumberValue(n)) => Some(*n),
            Expr::Unary { operator, right } if operator.token_type == TokenType::Minus => {
                match right.as_ref() {
                    Expr::Literal(LiteralValue::NumberValue(n)) => Some(-n),
                    _ => None,
                }
            },
            _ => None,
        }
    }

    pub fn is_range(&self) -> bool {
        matches!(
            self,
            Expr::Binary { operator, .. } if matches!(
                operator.token_type,
                TokenType::DotDot | TokenType::DotDotEqual
            )
        )
    }
}

impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Expr::Literal(v) => write!(f, "{v}"),
            Expr::Grouping(e) => write!(f, "(group {e})"),
            Expr::Variable(n) => write!(f, "(var {})", n.lexeme),
            
            Expr::Assign { target, operator, value } => match target.as_ref() {
                Expr::Variable(name) => write!(
                    f, "({} {} {value})", 
                    operator.lexeme,
                    name.lexeme,
                ),
                other => write!(f, "({} {other} {value})", operator.lexeme),
            },
            Expr::Field { name, object} => write!(f, "(. {object} {})", name.lexeme),

            Expr::Table { fields, .. } => {
                write!(f, "(table")?;
                for field in fields {
                    match &field.key {
                        TableKey::Ident(k) => write!(f, " {}={}", k.lexeme, field.value)?,
                        TableKey::Computed(e) => write!(f, " [{e}]={}", field.value)?,
                        TableKey::None => write!(f, " {}", field.value)?,
                    }
                }
                write!(f, ")")
            },
            Expr::Binary { left, operator, right } => {
                write!(f, "({} {left} {right})", operator.lexeme)
            },
            Expr::Unary { operator, right } => {
                write!(f, "({} {right})", operator.lexeme)
            },
            Expr::Call { callee, args } => {
                write!(f, "(call {callee}")?;
                for arg in args {
                    write!(f, " {arg}")?;
                }
                write!(f, ")")
            },
            Expr::IfExpr { predicate, then_expr, else_expr } => {
                write!(f, "(if-expr {predicate} {then_expr} {else_expr})")
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::lexer::scanner::Scanner;
    use crate::lexer::parser::Parser;

    fn ast(src: &str) -> String {
        let tokens = Scanner::new(src).scan_tokens().expect("scan failed");
        Parser::new(tokens).expression().expect("parse failed").to_string()
    }

    #[test]
    fn literal_num() {
        assert_eq!(ast("42"), "42");
    }

    #[test]
    fn binary_add() {
        assert_eq!(ast("1 + 2"), "(+ 1 2)");
    }

    #[test]
    fn binary_neq() {
        assert_eq!(ast("1 != 2"), "(!= 1 2)");
    }

    #[test]
    fn unary_bang() {
        assert_eq!(ast("!true"), "(! true)");
    }

    #[test]
    fn grouping() {
        assert_eq!(ast("(1 + 2)"), "(group (+ 1 2))");
    }

    #[test]
    fn variable_ref() {
        assert_eq!(ast("x"), "(var x)");
    }

    #[test]
    fn variable_underscore() {
        assert_eq!(ast("_internal"), "(var _internal)");
    }

    #[test]
    fn assign_literal() {
        assert_eq!(ast("x = 5"), "(= x 5)");
    }

    #[test]
    fn assign_expr() {
        assert_eq!(ast("x = 1 + 2"), "(= x (+ 1 2))");
    }

    #[test]
    fn variable_in_binary() {
        assert_eq!(ast("x + 1"), "(+ (var x) 1)");
    }

    #[test]
    fn logical_and() {
        assert_eq!(ast("true && false"), "(&& true false)");
    }

    #[test]
    fn logical_or() {
        assert_eq!(ast("true || false"), "(|| true false)");
    }

    #[test]
    fn or_binds_lower_than_and() {
        assert_eq!(
            ast("true || false && true"),
            "(|| true (&& false true))"
        );
    }

    #[test]
    fn and_binds_lower_than_equality() {
        assert_eq!(
            ast("1 == 1 && 2 == 2"),
            "(&& (== 1 1) (== 2 2))"
        );
    }

    #[test]
    #[should_panic]
    fn assign_chained() {
        ast("x = y = 3 = 4");
    }
}
