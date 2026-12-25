use super::Token;

#[derive(Debug)]
pub enum TypeExpr {
    // () or void
    Unit,
    // T?
    Optional(Box<TypeExpr>),
    // [T]
    Array(Box<TypeExpr>),
    // A | B | C
    Union(Vec<TypeExpr>),
    // (T, T)
    Tuple(Vec<TypeExpr>),
    // { x: T, y: T }
    Table(Vec<(Token, TypeExpr)>),
    // any (num, str, nil)
    Named {
        name: Token,
        args: Vec<TypeExpr>,
    },
    // |T, T| -> T
    Function {
        params: Vec<TypeExpr>,
        ret: Box<TypeExpr>,
    },
}