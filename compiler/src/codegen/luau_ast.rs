#[derive(Debug)]
pub enum LuauStmt {
    Local {
        is_export: bool,
        is_const: bool,
        
        name: String,
        type_: Option<String>,
        init: Option<LuauExpr>,
    }
}

#[derive(Debug)]
pub enum LuauExpr {
    Nil,
    True,
    False,
    Number(f64),
    Str(String),
}