#![allow(dead_code)]
use crate::codegen::statements::{Binding, Statement, VarKind, Decorator};
use crate::core::{CompileErrors, ParseError};

use super::{
	TokenType, TokenType::*,
	Token, LiteralValue,
	expr::{Expr, Expr::*, TableField, TableKey},
	type_expr::TypeExpr,
};

type ParseResult<T> = Result<T, ParseError>;
const MAX_ARGUMENTS: usize = 255;

pub struct Parser {
	tokens: Vec<Token>,
	current: usize,
	errors: Vec<ParseError>,
}

impl Parser {
	pub fn new(tokens: Vec<Token>) -> Self {
		Self {
			tokens,
			current: 0,
			errors: vec![],
		}
	}

	pub fn parse(&mut self) -> Result<Vec<Statement>, CompileErrors<ParseError>> {
		let mut statements = vec![];

		while !self.is_at_end() {
			self.declaration_info(
				&mut statements,
				Self::declaration
			)
		}

		if self.errors.is_empty() {
			Ok(statements)
		} 
		else {
			Err(CompileErrors::new(
				std::mem::take(&mut self.errors)
			))
		}
	}

	pub fn expression(&mut self) -> ParseResult<Expr> {
		let expr = self.assignment()?;

		if matches!(
			self.peek().token_type, 
			DotDot | DotDotEqual
		) {
			return Err(ParseError::RangeOutsideFor {
				span: self.peek().span()
			});
		}

		Ok(expr)
	}

	fn tail_expression(&mut self) -> Option<Expr> {
		let start = self.current;
		match self.expression() {
			Ok(expr) if self.peek().token_type == RightBrace 
				&& !matches!(expr, Assign { .. }) => Some(expr),

			_ => {
				self.current = start;
				None
			}
		}
	}

	fn tail_or_declaration(&mut self) -> ParseResult<Statement> {
		match self.tail_expression() {
			Some(value) => Ok(Statement::Return(vec![value])),
			None => self.declaration(),
		}
	}

	fn declaration(&mut self) -> ParseResult<Statement> {
		let is_public = self.peek().token_type == Pub
			&& matches!(self.peek_next().token_type, Let | Const);

		if is_public {
			self.advance();
		}
		
		if matches!(self.peek().token_type, Fn | Decorator | Pub | Async) {
			self.function_declaration()
		}
		else if self.match_token(Let) {
			self.var_declaration(VarKind::Let, is_public)
		} 
		else if self.match_token(Const) {
			self.var_declaration(VarKind::Const, is_public)
		} 
		else {
			self.statement()
		}
	}

	fn var_declaration(&mut self, kind: VarKind, is_public: bool) -> ParseResult<Statement> {
		let mut names = vec![self.binding()?];

		while self.match_token(Comma) {
			names.push(self.binding()?);
		}

		let init = if self.match_token(Equal) {
			Some(self.expression()?)
		} 
		else if kind == VarKind::Const {
			return Err(ParseError::ConstRequiresInitializer {
				span: self.previous().span(),
			})
		}
		else if let Some(untyped) = names
			.iter()
			.find(|b| b.type_.is_none()) 
		{
			return Err(ParseError::ExpectedTypeOrValue {
				name: untyped.name.lexeme.clone(),
				span: untyped.name.span(),
			});
		}
		else {
			None
		};

		Ok(Statement::Variable { names, init, kind, is_public })
	}

	fn function_declaration(&mut self) -> ParseResult<Statement> {
		let mut decorators = vec![];
		while self.peek().token_type == Decorator {
			decorators.push(self.decorator()?);
		}

		let (is_public, is_async) = (
			self.match_token(Pub), 
			self.match_token(Async)
		);
		self.consume_with(Fn, "only functions can be declared here")?;

		let name = self.consume_with(Identifier, "write the function name")?;
		self.consume(LeftParen)?;

		let params = self.comma_list(RightParen, Self::param)?;
		let ret = self.type_optional(Arrow)?;

		let returns = ret
			.as_ref()
			.is_some_and(|t| !matches!(t, TypeExpr::Unit));

		let body = self.function_body(returns)?;
		Ok(Statement::Function { name, params, ret, body, decorators, is_public, is_async })
	}

	fn declaration_info(
		&mut self, 
		stmts: &mut Vec<Statement>,
		parse: fn(&mut Self) -> ParseResult<Statement>,
	) {
		let start = self.peek().span();
		let ended_by = stmts
			.last()
			.is_some_and(Statement::ends_block)
			.then(|| self.previous().span());

		match parse(self) {
			Ok(stmt) => {
				if let Some(ended_by) = ended_by {
					self.errors.push(ParseError::UnreachableCode {
						span: start,
						ended_by
					});
				}
				stmts.push(stmt);
			},
			Err(e) => {
				self.errors.push(e);
				self.synchronize();
			}
		}
	}

	fn statement(&mut self) -> ParseResult<Statement> {
		if self.match_token(If) {
			self.if_statement()
		}
		else if self.match_token(While) {
			self.while_statement()
		}
		else if self.match_token(Loop) {
			self.loop_statement()
		}
		else if self.match_token(For) {
			self.for_statement()
		}
		else if self.match_token(Return) {
			self.return_statement()
		}
		else if self.match_token(Continue) {
			Ok(Statement::Continue)
		}
		else if self.match_token(Break) {
			Ok(Statement::Break)
		}
		else {
			self.expression_statement()
		}
	}

	fn statements(
		&mut self,
		parse: fn(&mut Self) -> ParseResult<Statement>,

	) -> ParseResult<Vec<Statement>> {
		let open = self.consume(LeftBrace)?;
		let mut statements = vec![];

		while !self.is_at_end() && self.peek().token_type != RightBrace {
			self.declaration_info(&mut statements, parse);
		}

		if self.is_at_end() {
			return Err(ParseError::UnclosedBlock {
				span: open.span()
			});
		}

		self.consume(RightBrace)?;
		Ok(statements)
	}

	fn block(&mut self) -> ParseResult<Statement> {
		Ok(Statement::Block(
			self.statements(Self::declaration)?
		))
	}
	
	fn if_statement(&mut self) -> ParseResult<Statement> {
		if self.peek().token_type == LeftBrace || self.is_at_end() {
			return Err(ParseError::IfMissingCondition {
				span: self.peek().span(),
			});
		}

		// condition for 'if' statement
		let predicate = self.expression()?;

		let (then, else_block) = if self.match_token(Do) {
			(Box::new(self.statement()?), None)
		}
		else {
			let then = Box::new(self.block()?);
			let else_block = self.else_statement()?;
			(then, else_block)
		};

		Ok(Statement::If { predicate, then, else_block })
	}

	fn else_statement(&mut self) -> ParseResult<Option<Box<Statement>>> {
		if !self.match_token(Else) {
			return Ok(None)
		}

		let stmt = if self.match_token(If) {
			self.if_statement()?
		} else {
			self.block()?
		};

		Ok(Some(Box::new(stmt)))
	}

	fn while_statement(&mut self) -> ParseResult<Statement> {
		if self.peek().token_type == LeftBrace || self.is_at_end() {
			return Err(ParseError::WhileMissingCondition {
				span: self.peek().span()
			});
		}

		let condition = self.expression()?;
		let body = Box::from(self.block()?);
		Ok(Statement::While { condition, body })
	}

	// basically translates loop { ... } -> 'while true do ... end' that is wrapped in task.spawn()
	fn loop_statement(&mut self) -> ParseResult<Statement> {
		let body = Box::from(self.block()?);
		Ok(Statement::Loop(body))
	}

	fn for_statement(&mut self) -> ParseResult<Statement> {
		let mut ident = vec![self.expect_for_var()?];
		while self.match_token(Comma) {
			ident.push(self.expect_for_var()?);
		}

		self.consume(In)?;
		let iter = self.range()?;

		let step_span = self.peek_next().span();
		let step = self.match_token(Comma)
			.then(|| self.expression())
			.transpose()?;

		self.check_for_header(&ident, &iter, step.as_ref(), step_span)?;

		let body = Box::from(self.block()?);
		Ok(Statement::For { ident, iter, step, body })
	}

	fn return_statement(&mut self) -> ParseResult<Statement> {
		// the grammar ignores newlines, so a value counts only when it starts on the same line
		// otherwise one-line return statement would swallow the next line
		let return_line = self.previous().line;
		let has_value = !self.is_at_end() 
			&& self.peek().token_type != RightBrace
			&& self.peek().line == return_line;
		
		let mut values = vec![];
		if has_value {
			values.push(self.return_field()?);

			while self.match_token(Comma) {
				values.push(self.return_field()?);
			}
		}
		
		Ok(Statement::Return(values))
	}
	
	fn expression_statement(&mut self) -> ParseResult<Statement> {
		let expr = self.expression()?;
		match &expr {
			Assign { .. } | Call { .. } => Ok(Statement::Expression(expr)),
			_ => Err(ParseError::ExpressionHasNoEffect {
				span: self.previous().span()
			}),
		}
	}

	fn binding(&mut self) -> ParseResult<Binding> {
		let name = self.consume(Identifier)?;
		let type_: Option<TypeExpr> = self.type_optional(Colon)?;

		Ok(Binding { name, type_ })
	}

	fn assignment(&mut self) -> ParseResult<Expr> {
		let expr = self.or()?;

		if self.peek().token_type.is_assignment() {
			let operator = self.advance();
			let value = self.or()?;

			if self.peek().token_type.is_assignment() {
				return Err(ParseError::ChainedAssignment {
					span: self.peek().span()
				});
			}

			match expr {
				Variable(_) | Field { .. } => Ok(Assign {
					target: Box::from(expr),
					operator,
					value: Box::from(value),
				}),
				_ => Err(ParseError::InvalidAssignTarget { span: operator.span() }),
			}
		}
		else {
			Ok(expr)
		}
	}

	fn range(&mut self) -> ParseResult<Expr> {
		let expr = self.assignment()?;

		if self.match_tokens(&[DotDot, DotDotEqual]) {
			let operator = self.previous();
			let end = self.expression()?;

			Ok(Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(end),
			})
		}
		else {
			Ok(expr)
		}
	}

	fn or(&mut self) -> ParseResult<Expr> {
		let mut expr = self.and()?;

		while self.match_token(Or) {
			let operator = self.previous();
			let right = self.and()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(right),
			}
		}

		Ok(expr)
	}

	fn and(&mut self) -> ParseResult<Expr> {
		let mut expr = self.equality()?;

		while self.match_token(And) {
			let operator = self.previous();
			let right = self.equality()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(right),
			}
		}

		Ok(expr)
	}

	fn equality(&mut self) -> ParseResult<Expr> {
		let mut expr = self.comparison()?;

		while self.match_tokens(&[BangEqual, EqualEqual]) {
			let operator = self.previous();
			let rhs = self.comparison()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(rhs),
			}
		}

		Ok(expr)
	}

	fn comparison(&mut self) -> ParseResult<Expr> {
		let mut expr = self.term()?;

		while self.match_tokens(&[
			Greater, GreaterEqual,
			Less, LessEqual
		]) {
			let operator = self.previous();
			let rhs = self.term()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(rhs),
			}
		}

		Ok(expr)
	}

	fn term(&mut self) -> ParseResult<Expr> {
		let mut expr = self.factor()?;

		while self.match_tokens(&[Minus, Plus]) {
			let operator = self.previous();
			let rhs = self.factor()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(rhs),
			}
		}

		Ok(expr)
	}

	fn factor(&mut self) -> ParseResult<Expr> {
		let mut expr = self.unary()?;

		while self.match_tokens(&[Slash, SlashSlash, Star, Percent]) {
			let operator = self.previous();
			let rhs = self.unary()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(rhs),
			}
		}

		Ok(expr)
	}

	fn unary(&mut self) -> ParseResult<Expr> {
		if self.match_tokens(&[Bang, Minus]) {
			let operator = self.previous();
			let rhs = self.unary()?;

			Ok(Unary {
				operator,
				right: Box::from(rhs),
			})
		}
		else {
			self.power()
		}
	}

	fn power(&mut self) -> ParseResult<Expr> {
		let mut expr = self.call()?;

		if self.match_token(Caret) {
			let operator = self.previous();
			let rhs = self.unary()?;

			expr = Binary {
				left: Box::from(expr),
				operator,
				right: Box::from(rhs),
			}
		}

		Ok(expr)
	}

	fn call(&mut self) -> ParseResult<Expr> {
		let mut expr = self.primary()?;

		loop {
			let same_line = self.peek().line == self.previous().line;
			if same_line && self.match_token(LeftParen) {
				expr = self.finish_call(expr)?;
			}
			else if self.match_token(Dot) {
				let name = self.consume_with(
					Identifier, 
					"expected a field name"
				)?;
				expr = Field { name, object: Box::from(expr) };
			}
			else {
				break;
			}
		}

		Ok(expr)
	}
	
	fn finish_call(&mut self, callee: Expr) -> ParseResult<Expr> {
		let mut args = vec![];

		if self.peek().token_type != RightParen {
			loop {
				if args.len() >= MAX_ARGUMENTS {
					return Err(ParseError::TooManyArguments {
						max: MAX_ARGUMENTS,
						span: self.peek().span(),
					});
				}
				
				args.push(self.expression()?);
				if !self.match_token(Comma) {
					break;
				}
			}
		}

		self.consume(RightParen)?;
		Ok(Call { callee: Box::from(callee), args })
	}

	fn primary(&mut self) -> ParseResult<Expr> {
		let token = self.peek();

		let result;
		match token.token_type {
			If => {
				self.advance();
				let predicate = Box::from(self.expression()?);

				self.consume(LeftBrace)?;
				let then_expr = Box::from(self.expression()?);
				self.consume(RightBrace)?;

				if !self.match_token(Else) {
					return Err(ParseError::IfExprRequiresElse {
						span: self.previous().span()
					});
				}

				self.consume(LeftBrace)?;
				let else_expr = Box::from(self.expression()?);
				self.consume(RightBrace)?;

				result = IfExpr { predicate, then_expr, else_expr }
			},

			LeftBrace => {
				self.advance();
				let brace_line = self.previous().line;

				let mut fields = vec![];
				let mut multiline = false;

				while !self.is_at_end() && self.peek().token_type != RightBrace {
					if self.peek().line != brace_line {
						multiline = true;
					}
					fields.push(self.table_field()?);

					if self.match_token(Comma) {
						continue
					}

					if self.peek().token_type != RightBrace {
						return Err(ParseError::TableExpectedComma {
							span: self.previous().span()
						});
					}
				}

				self.consume(RightBrace)?;
				result = Table { fields, multiline }
			},

			LeftParen => {
				self.advance();

				let expr = self.expression()?;
				self.consume(RightParen)?;
				result = Grouping(Box::from(expr))
			},

			Str | Number | True | False | Nil => {
				self.advance();
				result = Literal(LiteralValue::from_token(token))
			},

			Identifier => {
				self.advance();
				result = Variable(self.previous())
			},

			_ => return Err(ParseError::ExpectedExpression {
				span: self.peek().span()
			}),
		}

		Ok(result)
	}

	fn function_body(&mut self, returns: bool) -> ParseResult<Vec<Statement>> {
		let parse = if returns {
			Self::tail_or_declaration
		}
		else {
			Self::declaration
		};
		self.statements(parse)
	}

	fn param(&mut self) -> ParseResult<Binding> {
		let name = self.consume_with(Identifier, "write a parameter name")?;
		self.consume_with(Colon, "function parameters need a type")?;

		let type_ = Some(self.type_expr()?);
		Ok(Binding { name, type_ })
	}

	fn decorator(&mut self) -> ParseResult<Decorator> {
		let name = self.advance();
		let mut args = vec![];

		if self.peek().line == name.line && self.match_token(LeftParen) {
			while self.peek().token_type != RightParen && !self.is_at_end() {
				let key = self.consume(Identifier)?;

				self.consume(Colon)?;
				args.push((key, self.expression()?));

				if !self.match_token(Comma) {
					break;
				}
			}

			self.consume(RightParen)?;
		}

		Ok(Decorator { name, args })
	}

	fn table_field(&mut self) -> ParseResult<TableField> {
		// !!! todo: table must have a great typechecker
		// to verify that all keys share the same type.
		// wrote this for myself, so I won't forget

		// name: value
		if self.peek().token_type == Identifier {
			match self.peek_next().token_type {
				Colon => {
					let name = self.advance();
					self.advance(); // consume '='

					return Ok(TableField {
						key: TableKey::Ident(name),
						value: self.expression()?,
					});
				},
				Equal => {
					return Err(ParseError::TableFieldEquals {
						span: self.peek_next().span() 
					});
				},
				_ => {},
			}
		}

		// [expr]: value
		if self.peek().token_type == LeftBracket {
			self.advance();

			let key_expr = self.expression()?;
			self.consume(RightBracket)?;
			
			if self.peek().token_type == Equal {
				return Err(ParseError::TableFieldEquals {
					span: self.peek().span()
				});
			}
			self.consume(Colon)?;

			return Ok(TableField {
				key: TableKey::Computed(key_expr),
				value: self.expression()?,
			});
		}

		// value or [index]: value
		let value = self.expression()?;
		Ok(TableField { key: TableKey::None, value })
	}

	fn return_field(&mut self) -> ParseResult<Expr> {
		let span = self.peek().span();
		match self.expression()? {
			Assign { .. } => Err(ParseError::ReturnAssignment {
				span,
			}),
			value => Ok(value),
		}
	}

	fn type_expr(&mut self) -> ParseResult<TypeExpr> {
		let first = self.type_postfix()?;
		if self.peek().token_type != Pipe {
			return Ok(first);
		}

		let mut parts = vec![first];
		while self.match_token(Pipe) {
			parts.push(
				self.type_postfix()?
			);
		}

		Ok(TypeExpr::Union(parts))
	}

	fn type_postfix(&mut self) -> ParseResult<TypeExpr> {
		let mut type_ = self.type_atom()?;

		while self.match_token(Question) {
			type_ = TypeExpr::Optional(
				Box::from(type_)
			);
		}

		Ok(type_)
	}

	fn type_atom(&mut self) -> ParseResult<TypeExpr> {
		let token = self.advance();

		match token.token_type {
			Identifier | Nil => {
				let args = if self.match_token(Less) {
					self.type_list(Greater)?
				}
				else {
					vec![]
				};
				Ok(TypeExpr::Named { name: token, args })
			},

			LeftBracket => {
				let inner = self.type_expr()?;
				self.consume(RightBracket)?;

				Ok(TypeExpr::Array(Box::from(inner)))
			},

			LeftParen => {
				let mut parts = self.type_list(RightParen)?;
				match parts.len() {
					0 => Ok(TypeExpr::Unit),
					1 => Ok(parts.remove(0)),
					_ => Ok(TypeExpr::Tuple(parts)),
				}
			},

			Pipe => {
				let params = self.type_list(Pipe)?;
				self.function_type(params)
			},

			LeftBrace => self.table_type(),
			Or => self.function_type(vec![]),

			_ => Err(ParseError::ExpectedType {
				span: token.span()
			}),
		}
	}

	fn type_list(&mut self, close: TokenType) -> ParseResult<Vec<TypeExpr>> {
		let item = if close == Pipe {
			Self::type_postfix
		}
		else {
			Self::type_expr
		};
		self.comma_list(close, item)
	}

	fn type_optional(&mut self, start: TokenType) -> ParseResult<Option<TypeExpr>> {
		if !self.match_token(start) {
			return Ok(None);
		}
		Ok(Some(self.type_expr()?))
	}

	fn table_type(&mut self) -> ParseResult<TypeExpr> {
		let mut fields = vec![];

		while self.peek().token_type != RightBrace && !self.is_at_end() {
			let name = self.consume_with(Identifier, "write a field name")?;
			self.consume(Colon)?;
			
			fields.push((name, self.type_expr()?));
			if !self.match_token(Comma) {
				break;
			}
		}

		self.consume(RightBrace)?;
		Ok(TypeExpr::Table(fields))
	}

	fn function_type(&mut self, params: Vec<TypeExpr>) -> ParseResult<TypeExpr> {
		self.consume(Arrow)?;
		let ret = self.type_expr()?;

		Ok(TypeExpr::Function {
			params,
			ret: Box::from(ret),
		})
	}

	fn comma_list<T>(
		&mut self,
		close: TokenType,
		item: fn(&mut Self) -> ParseResult<T>,

	) -> ParseResult<Vec<T>> {
		let mut items = vec![];

		while self.peek().token_type != close && !self.is_at_end() {
			items.push(item(self)?);

			if !self.match_token(Comma) {
				break;
			}
		}

		self.consume(close)?;
		Ok(items)
	}

	fn expect_for_var(&mut self) -> ParseResult<Token> {
		if self.is_at_end() || self.peek().token_type == In {
			return Err(ParseError::ForMissingVars {
				span: self.peek().span()
			});
		}

		self.consume_with(
			Identifier, 
			"for loop variables must be identifiers"
		)
	}

	fn check_for_header(
		&self, 
		ident: &[Token], 
		iter: &Expr,
		step: Option<&Expr>,
		step_span: miette::SourceSpan,

	) -> ParseResult<()> {
		if !iter.is_range() {
			return match step {
				Some(_) => Err(ParseError::ForStepWithoutRange {
					span: step_span
				}),
				None => Ok(()),
			};
		}

		if ident.len() > 1 {
			return Err(ParseError::ForRangeTooManyVars {
				span: ident[1].span() 
			});
		}

		let Some(step) = step else { return Ok(()) };
		match step.as_number_literal() {
			Some(0.0) => Err(ParseError::ForZeroStep {
				span: step_span
			}),
			Some(_) => Ok(()),
			None => {
				let exclusive = matches!(
					iter, 
					Binary { operator, .. } if operator.token_type == DotDot
				);

				if exclusive {
					Err(ParseError::ForExclusiveRangeStep {
						span: step_span
					})
				}
				else {
					Ok(())
				}
			},
		}
	}

	fn synchronize(&mut self) {
		let mut depth = 0usize;
		
		while !self.is_at_end() { 
			match self.advance().token_type {
				LeftBrace => depth += 1,
				RightBrace => depth = depth.saturating_sub(1),
				_ => (),
			}
			
			match self.peek().token_type {
				RightBrace if depth == 0 => return,

				Let | Const | If | While | Loop | For |
				Fn | Decorator | Pub | Async |
				Return | Continue | Break if depth == 0 => return,

				_ => ()
			}
		}
	}

	fn consume(&mut self, token_type: TokenType) -> ParseResult<Token> {
		self.consume_with(token_type, "")
	}

	fn consume_with(&mut self, token_type: TokenType, advice: impl Into<String>) -> ParseResult<Token> {
		if self.peek().token_type == token_type {
			Ok(self.advance())
		} 
		else {
			Err(ParseError::ExpectedToken {
				expected: token_type,
				found: self.peek().token_type,
				span: self.peek().span(),
				
				advice: {
					let s = advice.into();
					if s.is_empty() { None } else { Some(s) }
				},
			})
		}
	}

	fn match_token(&mut self, token_type: TokenType) -> bool {
		let matched = self.peek().token_type == token_type;
		if matched {
			self.advance();
		}
		matched
	}

	fn match_tokens(&mut self, types: &[TokenType]) -> bool {
		for token_type in types {
			if self.match_token(*token_type) {
				return true;
			}
		}
		false
	}

	fn advance(&mut self) -> Token {
		if !self.is_at_end() {
			self.current += 1;
		}
		self.previous()
	}

	fn peek(&self) -> Token {
		self.tokens[self.current].clone()
	}

	fn peek_next(&self) -> Token {
		self.tokens[(self.current + 1).min(self.tokens.len() - 1)].clone()
	}

	fn previous(&self) -> Token {
		self.tokens[self.current - 1].clone()
	}

	fn is_at_end(&self) -> bool {
		self.peek().token_type == Eof
	}
}

#[cfg(test)]
mod tests {
	use crate::{
		lexer::scanner::Scanner,
		lexer::parser::Parser,
		core::{CompileErrors, ParseError},
		codegen::statements::Statement,
		lexer::expr::Expr,
	};

	fn parse_str(src: &str) -> Result<Vec<Statement>, CompileErrors<ParseError>> {
		let tokens = Scanner::new(src).scan_tokens().expect("scan failed");
		let result = Parser::new(tokens).parse();
		// println!("{:?}", result);
		result
	}

	fn init_of(src: &str) -> Expr {
		match parse_str(src)
			.expect("parse failed")
			.remove(0)
		{
			Statement::Variable { init: Some(expr), .. } => expr,
			other => panic!("expected a let with a value, got {other:?}"),
		}
	}

	fn function_body(src: &str) -> Vec<Statement> {
		match parse_str(src)
			.expect("parse failed")
			.remove(0)
		{
			Statement::Function { body, .. } => body,
			other => panic!("expected a function, got {other:?}"),
		}
	}

	fn error_count(src: &str) -> usize {
		parse_str(src)
			.err()
			.map_or(0, |e| e.errors.len())
	}

	#[test]
	fn test_arithmetic() {
		assert!(parse_str("let x = 1 + 2 * 3").is_ok());
	}

	#[test]
	fn number_literal_ok() {
		assert!(parse_str("let x = 42").is_ok());
	}

	#[test]
	fn grouped_expr_ok() {
		assert!(parse_str("let x = (1 + 2)").is_ok());
	}

	#[test]
	fn unary_ok() {
		assert!(parse_str("let x = -5").is_ok());
		assert!(parse_str("let x = !true").is_ok());
	}

	#[test]
	fn comparison_ok() {
		assert!(parse_str("let x = 3 > 2").is_ok());
		assert!(parse_str("let x = 1 <= 1").is_ok());
	}

	#[test]
	#[should_panic]
	fn bare_expr_panics() {
		parse_str("1 + 2").unwrap();
	}

	#[test]
	fn declare_var_ok() {
		assert!(parse_str("let x = 1").is_ok());
		assert!(parse_str("const y = 2").is_ok());
	}

	#[test]
	fn declare_var_fallback_ok() {
		assert!(parse_str("let x: num").is_ok());
	}

	#[test]
	#[should_panic]
	fn declare_var_without_type_panics() {
		assert!(parse_str("let x").is_ok());
	}

	#[test]
	#[should_panic]
	fn declare_var_fallback_const_panics() {
		assert!(parse_str("const y").is_ok());
	}

	#[test]
	fn declare_var_multiple_idents_ok() {
		assert!(parse_str("let result, err = add(5, 10)").is_ok());
	}

	#[test]
	#[should_panic]
	fn declare_var_trailing_comma_panics() {
		parse_str("let result, = add(5, 10)").unwrap();
	}

	#[test]
	#[should_panic]
	fn unclosed_paren_panics() {
		parse_str("(1 + 2").unwrap();
	}

	#[test]
	#[should_panic]
	fn incomplete_binary_panics() {
		parse_str("1 +").unwrap();
	}
	
	#[test]
	fn and_ok() {
		assert!(parse_str("let x = true && false").is_ok());
	}

	#[test]
	fn or_ok() {
		assert!(parse_str("let x = true || false").is_ok());
	}

	#[test]
	fn and_chained_ok() {
		assert!(parse_str("let x = true && false && true").is_ok());
	}

	#[test]
	fn or_chained_ok() {
		assert!(parse_str("let x = true || false || true").is_ok());
	}

	#[test]
	fn or_and_precedence_ok() {
		assert!(parse_str("let x = true || false && true").is_ok());
	}

	#[test]
	fn logical_with_comparison_ok() {
		assert!(parse_str("let x = 1 < 2 && 3 > 2").is_ok());
	}

	#[test]
	#[should_panic]
	fn incomplete_and_panics() {
		parse_str("true &&").unwrap();
	}

	#[test]
	#[should_panic]
	fn incomplete_or_panics() {
		parse_str("true ||").unwrap();
	}

	#[test]
	fn if_ok() {
		assert!(parse_str("if true { x = 1 }").is_ok());
	}

	#[test]
	fn if_else_ok() {
		assert!(parse_str("if true { x = 1 } else { x = 2 }").is_ok());
	}

	#[test]
	fn if_nested_ok() {
		assert!(parse_str("if true { if false { x = 1 } }").is_ok());
	}

	#[test]
	#[should_panic]
	fn bare_block_panics() {
		parse_str("{ 1 }").unwrap();
	}

	#[test]
	#[should_panic]
	fn if_missing_brace_panics() {
		parse_str("if true 1").unwrap();
	}

	#[test]
	fn continue_in_while_ok() {
		assert!(parse_str("while true { continue }").is_ok());
	}

	#[test]
	fn if_do_single_stmt_ok() {
		assert!(parse_str("if x > 0 do return x").is_ok());
	}

	#[test]
	#[should_panic]
	fn if_do_with_else_panics() {
		parse_str("if x > 0 do return x else { return 0 }").unwrap();
	}

	#[test]
	fn for_range_ok() {
		assert!(parse_str("for i in 0..10 { x = i }").is_ok());
	}

	#[test]
	fn for_range_inclusive_ok() {
		assert!(parse_str("for i in 0..=10 { x = i }").is_ok());
	}

	#[test]
	fn for_range_step_ok() {
		assert!(parse_str("for i in 0..10, 2 { x = i }").is_ok());
	}

	#[test]
	fn for_range_inclusive_step_ok() {
		assert!(parse_str("for i in 0..=10, 2 { x = i }").is_ok());
	}

	#[test]
	fn for_range_negative_step_ok() {
		assert!(parse_str("for i in 5..0, -1 { x = i }").is_ok());
	}

	#[test]
	fn for_one_var_ok() {
		assert!(parse_str("for item in inventory { x = item }").is_ok());
	}

	#[test]
	fn for_two_vars_ok() {
		assert!(parse_str("for i, item in inventory { x = item }").is_ok());
	}

	#[test]
	fn for_wildcard_ok() {
		assert!(parse_str("for _, item in inventory { x = item }").is_ok());
	}

	#[test]
	#[should_panic]
	fn for_missing_var_panics() {
		parse_str("for in inventory { x = 1 }").unwrap();
	}

	#[test]
	#[should_panic]
	fn for_missing_in_panics() {
		parse_str("for i inventory { x = 1 }").unwrap();
	}

	#[test]
	#[should_panic]
	fn for_missing_body_panics() {
		parse_str("for i in inventory").unwrap();
	}

	#[test]
	#[should_panic]
	fn for_range_two_vars_panics() {
		parse_str("for i, v in 0..10 { x = 1 }").unwrap();
	}

	#[test]
	#[should_panic]
	fn for_collection_step_panics() {
		parse_str("for i in inventory, 2 { x = 1 }").unwrap();
	}

	#[test]
	#[should_panic]
	fn for_inclusive_computed_step_panics() {
		parse_str("for i in 0..10, s { x = 1 }").unwrap();
	}

	#[test]
	#[should_panic]
	fn for_zero_step_panics() {
		parse_str("for i in 0..10, 0 { x = 1 }").unwrap();
	}

	#[test]
	fn errors_inside_blocks_recover() {
		assert_eq!(error_count("if a {\nlet = 1\n x = 2\n}\nlet = 3"), 2);
	}

	#[test]
	#[should_panic]
	fn code_after_break_panics() {
		parse_str("while true {\nbreak\nlet x = 1\n}").unwrap();
	}

	#[test]
	fn power_bind() {
		assert!(matches!(init_of("let x = -2 ^ 2"), Expr::Unary { .. }));
	}

	#[test]
	fn power_is_right_associative() {
		let Expr::Binary { right, .. } = init_of("let x = 2 ^ 3 ^ 2") else {
			panic!("expected a binary expression");
		};
		assert!(matches!(*right, Expr::Binary { .. }));
	}

	#[test]
	fn power_allows_negative_exponent() {
		assert!(parse_str("let x = 2 ^ -1").is_ok());
	}

	#[test]
	#[should_panic]
	fn power_without_exponent_panics() {
		parse_str("let x = 2 ^").expect("parse failed");
	}

	#[test]
	fn range_outside_for_is_an_error() {
		for src in [
			"let x = 0..10",
			"for i in (0..10) { let x = 1 }",
		] {
			assert_eq!(error_count(src), 1, "{src}");
		}
	}

	#[test]
	fn field_then_call() {
		let Expr::Call { callee, .. } = init_of("let f = c.get()") else {
			panic!("expected a call");
		};
		assert!(matches!(*callee, Expr::Field { .. }));
	}

	#[test]
	fn typed_variable_ok() {
		assert!(parse_str("let x: num = 1").is_ok());
	}

	#[test]
	fn complex_types_ok() {
		let src = "let f: |str, num?| -> ()\n\
			let x: num | bool | nil\n\
			let t: { x: num, y: num }";

		assert!(parse_str(src).is_ok());
	}

	#[test]
	#[should_panic]
	fn missing_type_panics() {
		parse_str("let x: = 1").unwrap();
	}

	#[test]
	fn return_multiple_values_ok() {
		let stmts = parse_str("return false, \"error\"")
			.expect("parse failed");

		assert!(matches!(
			&stmts[0], 
			Statement::Return(values)
			if values.len() == 2
		));
	}

	#[test]
	fn function_tail_expression_returned() {
		let body = function_body("fn test(a: num) -> num { a }");
		assert!(matches!(&body[..], [Statement::Return(v)] if v.len() == 1));
	}

	#[test]
	fn function_tail_if_expression() {
		let src = "fn test(a: num) -> num { if a > 0 { a } else { 0 } }";
		let body = function_body(src);

		assert!(matches!(&body[..], [Statement::Return(_)]));
	}

	#[test]
	fn function_with_decorator_ok() {
		let src = "@decorator(test_field: 20)\n\
			pub async fn update(dt: num) { move(dt) }";

		let Statement::Function {
			is_public,
			is_async,
			decorators,
			..
		} = parse_str(src)
			.expect("parse failed")
			.remove(0)
		else {
			panic!("expected a function");
		};

		assert!(is_public && is_async);
		assert_eq!(decorators.len(), 1);
		assert_eq!(decorators[0].args.len(), 1);
	}

	#[test]
	#[should_panic]
	fn param_without_type_panics() {
		parse_str("fn test(a) {}").unwrap();
	}
}
