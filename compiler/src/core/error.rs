use miette::{Diagnostic, SourceSpan};
use thiserror::Error;

use crate::lexer::TokenType;

#[derive(Debug, Error, Diagnostic)]
#[error("compilation failed with {} error(s)", errors.len())]
pub struct CompileErrors<E>
where
    E: Diagnostic + Send + Sync + 'static,
{
    #[related]
    pub errors: Vec<E>,
}

impl<E: Diagnostic + Send + Sync + 'static> CompileErrors<E> {
    pub fn new(errors: Vec<E>) -> Self {
        Self { errors }
    }
}

#[derive(Debug, Error, Diagnostic)]
#[diagnostic(severity(Warning))]
pub enum LexWarning {
    #[error("number '{text}' has no digit before the '.'")]
    #[diagnostic(
        code(paw::lexer::missing_leading_zero),
        help("write it as '0{text}'")
    )]
    MissingLeadingZero {
        text: String,
        #[label("add a '0' before the dot")]
        span: SourceSpan,
    }
}

#[derive(Debug, Error, Diagnostic)]
#[diagnostic(severity(Error))]
pub enum LexError {
    #[error("unexpected character '{ch}'")]
    #[diagnostic(code(paw::lexer::unexpected_char))]
    UnexpectedChar {
        ch: char,
        #[label("not valid here")]
        span: SourceSpan,
    },

    #[error("unexpected '&', did you mean '&&'?")]
    #[diagnostic(
        code(paw::lexer::single_ampersand),
        help("paw uses '&&' for logical and; there is no single '&' operator")
    )]
    SingleAmpersand {
        #[label("expected another '&' here")]
        span: SourceSpan,
    },

    #[error("unterminated string")]
    #[diagnostic(
        code(paw::lexer::unterminated_string),
        help("add a closing '\"' to end the string")
    )]
    UnterminatedString {
        #[label("string starts here")]
        span: SourceSpan,
    },

    #[error("identifier '{name}' is not ASCII")]
    #[diagnostic(
        code(paw::lexer::non_ascii_identifier),
        help("Luau only allows ASCII letters, digits and '_' in names")
    )]
    NonAsciiIdentifier {
        name: String,
        #[label("not allowed in a name")]
        span: SourceSpan,
    },

    #[error("invalid escape sequence '\\{ch}'")]
    #[diagnostic(
        code(paw::lexer::invalid_escape),
        help("valid escapes are \\n, \\r, \\t, \\0, \\\\ and \\\"")
    )]
    InvalidEscape {
        ch: char,
        #[label("unknown escape")]
        span: SourceSpan,
    },

    #[error("could not parse number '{text}'")]
    #[diagnostic(code(paw::lexer::invalid_number))]
    InvalidNumber {
        text: String,
        #[label("not a valid number")]
        span: SourceSpan,
    },

    #[error("expected an identifier after '@'")]
    #[diagnostic(code(paw::lexer::expected_ident_after_at))]
    ExpectedIdentAfterAt {
        #[label("expected a decorator name here")]
        span: SourceSpan,
    },

    #[error("unterminated block comment")]
    #[diagnostic(
        code(paw::lexer::unterminated_block_comment),
        help("close the comment with ']#'")
    )]
    UnterminatedBlockComment {
        #[label("comment starts here")]
        span: SourceSpan,
    },
}

#[derive(Debug, Error, Diagnostic)]
#[diagnostic(severity(Error))]
pub enum ParseError {
    #[error("expected ',' or '}}' in table")]
    #[diagnostic(
        code(paw::parser::table_expected_comma),
        help("separate table fields with ',' and close the table with '}}'")
    )]
    TableExpectedComma {
        #[label("expected ',' or '}}' after this field")]
        span: SourceSpan,
    },

    #[error("table fields use colon not equals")]
    #[diagnostic(
        code(paw::parser::table_field_equals),
        help("assign key using colon")
    )]
    TableFieldEquals {
        #[label("use ':' here")]
        span: SourceSpan,
    },

    #[error("constant variable requires an initializer")]
    #[diagnostic(code(paw::parser::const_requires_initializer))]
    ConstRequiresInitializer {
        #[label("this 'const' has no '= value'")]
        span: SourceSpan,
    },

    #[error("chained assignment is not allowed")]
    #[diagnostic(
        code(paw::parser::chained_assignment),
        help("assign one value at a time")
    )]
    ChainedAssignment {
        #[label("unexpected second assignment")]
        span: SourceSpan,
    },

    // todo: suggest closest defined name on assignment to unknown variable
    #[error("invalid assignment target")]
    #[diagnostic(
        code(paw::parser::invalid_assign_target),
        help("the left side of '=' must be a field or a variable")
    )]
    InvalidAssignTarget {
        #[label("cannot assign to this")]
        span: SourceSpan,
    },

    #[error("'{name}' variable expects a type or a value")]
    #[diagnostic(
        code(paw::parser::expected_type_or_value),
        help("annotate a type or set a value to that variable")
    )]
    ExpectedTypeOrValue {
        name: String,
        #[label("no type or no value")]
        span: SourceSpan,
    },

    #[error("expected a type")]
    #[diagnostic(
        code(paw::parser::expected_type),
        help("todo help comment") // todo
    )]
    ExpectedType {
        #[label("not a type")]
        span: SourceSpan,
    },

    #[error("expected an expression")]
    #[diagnostic(code(paw::parser::expected_expression))]
    ExpectedExpression {
        #[label("expected an expression here")]
        span: SourceSpan,
    },

    #[error("expected {expected}, found {found}")]
    #[diagnostic(code(paw::parser::expected_token))]
    ExpectedToken {
        expected: TokenType,
        found: TokenType,
        #[label("unexpected token")]
        span: SourceSpan,
        #[help]
        advice: Option<String>,
    },

    #[error("expected {what}")]
    #[diagnostic(code(paw::parser::expected_construct))]
    #[allow(unused)] // remove that later
    ExpectedConstruct {
        what: &'static str,
        #[label("here")]
        span: SourceSpan,
        #[help]
        advice: Option<String>,
    },

    #[error("'if' requires a condition before the body")]
    #[diagnostic(
        code(paw::parser::if_missing_condition),
        help("write a condition before '{{'")
    )]
    IfMissingCondition {
        #[label("condition expected here, found '{{'")]
        span: SourceSpan,
    },

    #[error("if expression requires an 'else' branch")]
    #[diagnostic(
        code(paw::parser::if_expr_requires_else),
        help("'if' used as a value must always produce one - add '}} else {{ ... }}'")
    )]
    IfExprRequiresElse {
        #[label("this 'if' has no 'else' statement")]
        span: SourceSpan,
    },

    #[error("'while' requires a condition before the body")]
    #[diagnostic(
        code(paw::parser::while_missing_condition),
        help("write a condition before '{{'")
    )]
    WhileMissingCondition {
        #[label("condition expected here, found '{{'")]
        span: SourceSpan,
    },

    #[error("for loop requires at least one binding")]
    #[diagnostic(
        code(paw::parser::for_invalid_syntax),
        help("expected 'for <var(s)> in <expr> ...'")
    )]
    ForMissingVars {
        #[label("expected an identifier here")]
        span: SourceSpan,
    },

    #[error("a range loop has exactly one variable")]
    #[diagnostic(
        code(paw::parser::for_range_too_many_vars),
        help("write 'for i in a..b'; only collection loops take several variables")
    )]
    ForRangeTooManyVars {
        #[label("extra variable")]
        span: SourceSpan,
    },

    #[error("a step is only allowed on a range")]
    #[diagnostic(
        code(paw::parser::for_step_without_range),
        help("remove ', step', or loop over a rande like 'a..b, step'")
    )]
    ForStepWithoutRange {
        #[label("this step has no range to apply")]
        span: SourceSpan,
    },

    #[error("an exclusive range needs a literal step")]
    #[diagnostic(
        code(paw::parser::for_exclusive_range_step),
        help("the sign of the step decides which end to exclude; use '..=' with a computed step")
    )]
    ForExclusiveRangeStep {
        #[label("step is not a number literal")]
        span: SourceSpan,
    },

    #[error("loop step cannot be zero")]
    #[diagnostic(code(paw::parser::for_zero_step))]
    ForZeroStep {
        #[label("this loop would never end")]
        span: SourceSpan,
    },

    #[error("a range is only allowed in a for loop header")]
    #[diagnostic(
        code(paw::parser::range_outside_for),
        help("ranges currently supported only in for loop headers")
    )]
    RangeOutsideFor {
        #[label("not inside a for header")]
        span: SourceSpan,
    },

    #[error("cannot return an assignment")]
    #[diagnostic(
        code(paw::parser::return_assignment),
        help("assign on its own line, then return the variable")
    )]
    ReturnAssignment {
        #[label("assignment is a statement, not a value")]
        span: SourceSpan,
    },

    #[error("expression has no effect")]
    #[diagnostic(
        code(paw::parser::expression_has_no_effect),
        help("only assignments and function calls can be used as statements")
    )]
    ExpressionHasNoEffect {
        #[label("this expression does nothing")]
        span: SourceSpan,
    },

    #[error("unreachable code")]
    #[diagnostic(
        code(paw::parser::unreachable_code),
        help("'return', 'break' and 'continue' must be the last statement in a block")
    )]
    UnreachableCode {
        #[label("this never runs")]
        span: SourceSpan,
        #[label("the block ends here")]
        ended_by: SourceSpan,
    },

    #[error("this block is never closed")]
    #[diagnostic(
        code(paw::parser::unclosed_block),
        help("add a closing '}}' to end the block")
    )]
    UnclosedBlock {
        #[label("opened here")]
        span: SourceSpan,
    },

    #[error("a call can't have more than {max} arguments")]
    #[diagnostic(
        code(paw::parser::too_many_arguments),
        help("pass a table instead of separate values")
    )]
    TooManyArguments {
        max: usize,
        #[label("one argument too many")]
        span: SourceSpan,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lex_error_message_includes_char() {
        let err = LexError::UnexpectedChar {
            ch: '$',
            span: (8, 1).into(),
        };
        assert_eq!(err.to_string(), "unexpected character '$'");
    }

    #[test]
    fn lex_error_unterminated_string_message() {
        let err = LexError::UnterminatedString {
            span: (10, 6).into(),
        };
        assert_eq!(err.to_string(), "unterminated string");
    }

    #[test]
    fn lex_error_carries_help_text() {
        let err = LexError::SingleAmpersand {
            span: (3, 1).into(),
        };
        let help = err.help().map(|h| h.to_string());
        assert_eq!(
            help.as_deref(),
            Some("paw uses '&&' for logical and; there is no single '&' operator")
        );
    }

    #[test]
    fn lex_error_has_diagnostic_code() {
        let err = LexError::UnexpectedChar {
            ch: '#',
            span: (0, 1).into(),
        };
        let code = err.code().map(|c| c.to_string());
        assert_eq!(code.as_deref(), Some("paw::lexer::unexpected_char"));
    }

    #[test]
    fn parse_error_expected_token_message() {
        let err = ParseError::ExpectedToken {
            expected: TokenType::RightParen,
            found: TokenType::Eof,
            span: (12, 1).into(),
            advice: None,
        };
        assert_eq!(err.to_string(), "expected ')', found end of file");
    }

    #[test]
    fn parse_error_expected_token_with_advice() {
        let err = ParseError::ExpectedToken {
            expected: TokenType::RightParen,
            found: TokenType::Eof,
            span: (12, 1).into(),
            advice: Some("did you forget to close the parenthesis?".to_string()),
        };
        assert_eq!(
            err.help().map(|h| h.to_string()).as_deref(),
            Some("did you forget to close the parenthesis?")
        );
    }

    #[test]
    fn parse_error_const_no_help() {
        let err = ParseError::ConstRequiresInitializer {
            span: (0, 5).into(),
        };
        assert!(err.help().is_none());
    }

    #[test]
    fn compile_errors_message() {
        let errs: CompileErrors<LexError> = CompileErrors::new(vec![
            LexError::UnterminatedString { span: (0, 1).into() },
            LexError::SingleAmpersand { span: (5, 1).into() },
        ]);
        assert_eq!(errs.to_string(), "compilation failed with 2 error(s)");
    }

    #[test]
    #[should_panic]
    fn unwrap_missing_help_panics() {
        let err = ParseError::ExpectedExpression {
            span: (4, 1).into(),
        };
        err.help().expect("no help text on this variant");
    }
}
