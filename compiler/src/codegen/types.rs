use crate::lexer::type_expr::TypeExpr;

impl TypeExpr {
    pub fn to_luau(&self) -> String {
        match self {
            TypeExpr::Unit => "()".to_string(),
            TypeExpr::Optional(inner) => format!("{}?", inner.to_operand()),
			TypeExpr::Array(inner) => format!("{{{}}}", inner.to_luau()),

			TypeExpr::Union(parts) => parts
                .iter()
				.map(Self::to_operand)
				.collect::<Vec<_>>()
				.join(" | "),
                
            TypeExpr::Tuple(parts) => format!("({})", Self::list(parts)),
            TypeExpr::Table(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(name, ty)| format!("{}: {}", name.lexeme, ty.to_luau()))
                    .collect();

                format!("{{ {} }}", fields.join(", "))
			},

            TypeExpr::Named { name, args } => {
                let name = name.lexeme.as_str();
                if name == "Option" && args.len() == 1 {
                    return format!("{}?", args[0].to_operand());
                }

                let base = Self::luau_name(name);
                if args.is_empty() {
                    base.to_string()
                }
                else {
                    format!("{base}<{}>", Self::list(args))
                }
            },
            TypeExpr::Function { params, ret } => {
                format!("({}) -> {}", Self::list(params), ret.to_luau())
            }
        }
    }

	fn to_operand(&self) -> String {
		match self {
			TypeExpr::Union(_) | TypeExpr::Function { .. } => format!("({})", self.to_luau()),
			_ => self.to_luau(),
		}
	}

    fn list(types: &[Self]) -> String {
        types
            .iter()
            .map(Self::to_luau)
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn luau_name(name: &str) -> &str {
		match name {
			"num" => "number",
			"str" => "string",
			"bool" => "boolean",
			_ => name,
		}
	}
}

#[cfg(test)]
mod tests {
    use crate::{
        lexer::{parser::Parser, scanner::Scanner},
        codegen::statements::Statement,
    };

    fn luau(type_: &str) -> String {
        let src = format!("let x: {type_}");
        let tokens = Scanner::new(&src)
            .scan_tokens()
            .expect("scan failed");

        match Parser::new(tokens)
            .parse()
            .expect("parse failed")
            .remove(0)
        {
            Statement::Variable { mut names, .. } => names
                .remove(0)
                .type_
                .expect("no type")
                .to_luau(),
            other => panic!("expected a typed variable, got {other:?}"),
        }
    }

    #[test]
    fn primitives_ok() {
        assert_eq!(luau("num"), "number");
        assert_eq!(luau("str"), "string");
        assert_eq!(luau("bool"), "boolean");
        assert_eq!(luau("nil"), "nil");
    }

    #[test]
    fn optional_ok() {
        assert_eq!(luau("num?"), "number?");
        assert_eq!(luau("Option<str>"), "string?");
        assert_eq!(luau("(num | str)?"), "(number | string)?");
    }

    #[test]
    fn compound_ok() {
        assert_eq!(luau("[num]"), "{number}");
        assert_eq!(luau("{ x: num, y: num }"), "{ x: number, y: number }");
        assert_eq!(luau("|num, str| -> bool"), "(number, string) -> boolean");
        assert_eq!(luau("|_, bool| -> str"), "(_, boolean) -> string");
        assert_eq!(luau("(|| -> ()) | nil"), "(() -> ()) | nil");
    }

    #[test]
    #[should_panic]
    fn integer_type_panic() {
        luau("50");
    }
}