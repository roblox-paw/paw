use super::{
	number::{has_radix_prefix, parse_number},
	LiteralValue::*,
	TokenType::*, 
	*
};
use crate::core::{CompileErrors, LexWarning, LexError};

use miette::SourceSpan;
use std::collections::HashMap;
use std::str::FromStr;

type LexResult<T> = Result<T, LexError>;

pub struct Scanner<'src> {
	src: &'src str,
	chars: Vec<char>,
	byte_offsets: Vec<usize>,
	escapes: HashMap<char, char>,

	tokens: Vec<Token>,
	warnings: Vec<LexWarning>,

	start: usize,
	current: usize,
	line: usize,
}

impl<'src> Scanner<'src> {
	pub fn new(src: &'src str) -> Self {
		let chars: Vec<char> = src.chars().collect();
		let mut byte_offsets = Vec::with_capacity(chars.len() + 1);
		let mut off = 0;

		for c in &chars {
			byte_offsets.push(off);
			off += c.len_utf8();
		}
		byte_offsets.push(off);

		Self {
			src,
			chars,
			byte_offsets,
			escapes: escape_sequences(),

			tokens: vec![],
			warnings: vec![],

			start: 0,
			current: 0,
			line: 1,
		}
	}

	pub fn scan_tokens(self) -> Result<Vec<Token>, CompileErrors<LexError>> {
		self.scan_tokens_w().map(|(tokens, _)| tokens)
	}

	pub fn scan_tokens_w(mut self) -> Result<(Vec<Token>, Vec<LexWarning>), CompileErrors<LexError>> {
		let mut errors: Vec<LexError> = vec![];

		while !self.is_at_end() {
			self.start = self.current;

			if let Err(e) = self.scan_token() {
				errors.push(e);
			}
		}

		self.tokens.push(Token {
			token_type: Eof,
			lexeme: String::new(),
			literal: None,
			offset: self.byte_offset(self.current) as u32,
			line: self.line as u32,
		});

		if !errors.is_empty() {
			return Err(CompileErrors::new(errors));
		}

		Ok((self.tokens, self.warnings))
	}

	fn scan_token(&mut self) -> LexResult<()> {
		let c = self.advance();

		match c {
			'(' => self.add_token(LeftParen),
			')' => self.add_token(RightParen),
			'{' => self.add_token(LeftBrace),
			'}' => self.add_token(RightBrace),
			'[' => self.add_token(LeftBracket),
			']' => self.add_token(RightBracket),
			',' => self.add_token(Comma),
			';' => self.add_token(Semicolon),
            
			'+' => self.match_token('=', PlusEqual, Plus),
			'*' => self.match_token('=', StarEqual, Star),
			'%' => self.match_token('=', PercentEqual, Percent),
			'^' => self.match_token('=', CaretEqual, Caret),
            
			'!' => self.match_token('=', BangEqual, Bang),
			'<' => self.match_token('=', LessEqual, Less),
			'>' => self.match_token('=', GreaterEqual, Greater),
            
			'.' => {
				if self.char_match('.') {
					self.match_token('=', DotDotEqual, DotDot)
				}
				else if self.is_digit() { 
					self.number()?;

					// I personally hate leading dot numbers so we're going to warn it
					// todo: add lint enable/disable for this in toml file
					self.warnings.push(LexWarning::MissingLeadingZero {
						text: self.current_lexeme(),
						span: self.current_span(),
					});
				}
				else {
					self.add_token(Dot)
				}
			}
			':' => self.match_token(':', ColonColon, Colon),
			'|' => self.match_token('|', Or, Pipe),
            
			'-' => self.match_token_t('=', MinusEqual, '>', Arrow, Minus),
			'=' => self.match_token_t('=', EqualEqual, '>', FatArrow, Equal),
			'?' => self.match_token_t('?', QuestionQuestion, '.', QuestionDot, Question),

			'&' => {
				if self.char_match('&') {
					self.add_token(And)
				}
				else {
					return Err(LexError::SingleAmpersand {
						span: self.current_span()
					});
				}
			}
            
			'/' => self.match_token_t('/', SlashSlash, '=', SlashEqual, Slash),
			'#' => self.comment()?,
			
			' ' | '\r' | '\t' => {}
			'\n' => self.line += 1,
			'"' => self.string()?,
			
			c if c.is_ascii_digit() => self.number()?,
			c if c.is_alphabetic() || c == '_' => self.identifier()?,
			'@' => self.decorator()?,

			_ => {
				return Err(LexError::UnexpectedChar {
					ch: c, span: self.current_span()
				});
			}
		}

		Ok(())
	}

	fn add_token(&mut self, token_type: TokenType) {
		self.add_token_lit(token_type, None)
	}

	fn add_token_lit(&mut self, token_type: TokenType, literal: Option<LiteralValue>) {
		let lexeme = self.current_lexeme();
		self.tokens.push(Token {
			token_type,
			lexeme,
			literal,
			offset: self.byte_offset(self.start) as u32,
			line: self.line as u32,
		})
	}

	fn match_token(&mut self, ch: char, yes: TokenType, no: TokenType) {
		let t = if self.char_match(ch) { yes } else { no };
		self.add_token(t)
	}

	fn match_token_t(&mut self, a: char, ya: TokenType, b: char, yb: TokenType, no: TokenType) {
		let t = if self.char_match(a) { ya }
		        else if self.char_match(b) { yb }
		        else { no };
				
		self.add_token(t)
	}

	fn identifier(&mut self) -> LexResult<()> {
		while self.peek().is_alphanumeric() || self.peek() == '_' {
			self.advance();
		}

		let lexeme = self.current_lexeme();
		if !lexeme.is_ascii() {
			return Err(LexError::NonAsciiIdentifier {
				name: lexeme,
				span: self.current_span(),
			});
		}

		let token_type = TokenType::from_str(&lexeme)
			.ok()
			.filter(|t| t.is_keyword())
			.unwrap_or(Identifier);

		self.add_token(token_type);
		Ok(())
	}

	fn number(&mut self) -> LexResult<()> {
		if !has_radix_prefix(&self.src[self.byte_offset(self.start)..]) {
			self.decimal_digits();
		}

		while self.peek().is_alphanumeric() || self.peek() == '_' {
			self.advance();
		}

		let text = self.current_lexeme();
		let Some(value) = parse_number(&text) else {
			return Err(LexError::InvalidNumber {
				text,
				span: self.current_span(),
			});
		};

		self.add_token_lit(Number, Some(NumberValue(value)));
		Ok(())
	}

	fn decimal_digits(&mut self) {
		self.digits();

		if self.peek() == '.' && self.peek_next().is_ascii_digit() {
			self.advance();
			self.digits();
		}

		if matches!(self.peek(), 'e' | 'E') {
			self.advance();
			if matches!(self.peek(), '+' | '-') {
				self.advance();
			}
			self.digits();
		}
	}

	fn digits(&mut self) {
		while self.is_digit() || self.peek() == '_' {
			self.advance();
		}
	}

	fn string(&mut self) -> LexResult<()> {
		let mut value = String::new();
		let mut bad_escape: Option<LexError> = None;

		while self.peek() != '"' && self.peek() != '\n' && !self.is_at_end() {
			let c = self.advance();
			// if c == '\n' {
			// 	self.line += 1;
			// }
			
			if c != '\\' {
				value.push(c);
				continue
			}

			if self.is_at_end() || self.peek() == '\n' {
				break
			}

			let esc_start = self.current - 1;
			let esc = self.advance();

			match self.escapes.get(&esc) {
				Some(&ch) => value.push(ch),
				None => {
					bad_escape.get_or_insert(LexError::InvalidEscape {
						ch: esc,
						span: self.span_between(esc_start, self.current)
					});
				}
			}
		}

		if self.peek() != '"' {
			return Err(LexError::UnterminatedString {
				span: self.current_span()
			});
		}
		self.advance();

		if let Some(e) = bad_escape {
			return Err(e);
		}

		self.add_token_lit(Str, Some(StringValue(value)));
		Ok(())
	}

	fn decorator(&mut self) -> LexResult<()> {
		if !self.peek().is_ascii_alphabetic() && self.peek() != '_' {
			return Err(LexError::ExpectedIdentAfterAt {
				span: self.current_span()
			});
		}
		
		while self.peek().is_ascii_alphanumeric() || self.peek() == '_' {
			self.advance();
		}
		let value: String = self.chars[self.start + 1..self.current]
			.iter()
			.collect();

		self.add_token_lit(Decorator, Some(DecoratorValue(value)));
		Ok(())
	}

	fn comment(&mut self) -> LexResult<()> {
		if self.char_match('[') {
			return self.block_comment()
		}

		// todo: it would be awesome to emit double hashes, sharps, whatever it called for doc comments
		// going to do that prob in a future
		while self.peek() != '\n' && !self.is_at_end() {
			self.advance();
		}
		Ok(())
	}
	
	fn block_comment(&mut self) -> LexResult<()> {
		while !self.is_at_end() {
			let c = self.advance();
			if c == '\n' {
				self.line += 1;
			}
			else if c == ']' && self.char_match('#') {
				return Ok(());
			}
		}

		Err(LexError::UnterminatedBlockComment {
			span: self.span_between(
				self.start, 
				self.start + 2
			)
		})
	}

	fn byte_offset(&self, char_idx: usize) -> usize {
		self.byte_offsets[char_idx]
	}

	fn current_span(&self) -> SourceSpan {
		self.span_between(self.start, self.current)
	}

	fn span_between(&self, start: usize, end: usize) -> SourceSpan {
		let lo = self.byte_offset(start);
		(lo, self.byte_offset(end) - lo).into()
	}

	fn is_at_end(&self) -> bool {
		self.current >= self.chars.len()
	}

	fn is_digit(&self) -> bool {
		self.peek().is_ascii_digit()
	}

	fn current_lexeme(&self) -> String {
		self.chars[self.start..self.current].iter().collect()
	}

	fn peek(&self) -> char {
		if self.is_at_end() {
			'\0'
		} else {
			self.chars[self.current]
		}
	}

	fn peek_next(&self) -> char {
		if self.current + 1 >= self.chars.len() {
			'\0'
		} else {
			self.chars[self.current + 1]
		}
	}

	fn advance(&mut self) -> char {
		let c = self.chars[self.current];
		self.current += 1;
		c
	}

	fn char_match(&mut self, expected: char) -> bool {
		if self.is_at_end() || self.chars[self.current] != expected {
			return false;
		}
		self.current += 1;
		true
	}
}

fn escape_sequences() -> HashMap<char, char> {
	HashMap::from([
		('n', '\n'),
		('r', '\r'),
		('t', '\t'),
		('0', '\0'),
		('\\', '\\'),
		('"', '"'),
	])
}

#[cfg(test)]
mod tests {
	use super::*;

	fn scan(src: &str) -> Vec<Token> {
		Scanner::new(src)
			.scan_tokens()
			.expect("scan failed")
	}

	fn number_value(src: &str) -> f64 {
		match &scan(src)[0].literal {
			Some(NumberValue(n)) => *n,
			other => panic!("expected a number literal, got {other:?}"),
		}
	}

	fn types(src: &str) -> Vec<TokenType> {
		scan(src)
			.iter()
			.map(|t| t.token_type)
			.collect()
	}

	#[test]
	fn numbers_ok() {
		assert_eq!(number_value("42"), 42.0);
		assert_eq!(number_value("1_000_000"), 1_000_000.0);
		assert_eq!(number_value("2.75"), 2.75);
		assert_eq!(number_value("1.5e-3"), 1.5e-3);
		assert_eq!(number_value("0xFF"), 255.0);
		assert_eq!(number_value("0xFF_FF"), 65535.0);
	}

	#[test]
	fn leading_dot_number_warning() {
		let (tokens, warnings) = Scanner::new(".5")
			.scan_tokens_w()
			.expect("scan failed");

		assert!(matches!(tokens[0].literal, Some(NumberValue(n)) if n == 0.5));
		assert_eq!(warnings.len(), 1);
	}

	#[test]
	#[should_panic]
	fn string_raw_newline_panics() {
		scan("\"a\nb\"");
	}

	#[test]
	fn decorator_simple() {
		let tokens = scan("@override");
		assert_eq!(tokens[0].token_type, Decorator);
		assert_eq!(tokens[0].lexeme, "@override");
		assert!(matches!(
			&tokens[0].literal,
			Some(DecoratorValue(n)) if n == "override"
		));
	}

	#[test]
	fn decorator_underscore_prefix() {
		let tokens = scan("@_internal");
		assert_eq!(tokens[0].token_type, Decorator);
		assert!(matches!(
			&tokens[0].literal,
			Some(DecoratorValue(n)) if n == "_internal"
		));
	}

	#[test]
	fn decorator_with_digits() {
		let tokens = scan("@deprecated2");
		assert_eq!(tokens[0].token_type, Decorator);
		assert!(matches!(
			&tokens[0].literal,
			Some(DecoratorValue(n)) if n == "deprecated2"
		));
	}

	#[test]
	fn decorator_stops_at_non_ident() {
		let tokens = scan("@route ");
		assert_eq!(tokens[0].token_type, Decorator);
		assert_eq!(tokens[0].lexeme, "@route");
		assert_eq!(tokens[1].token_type, Eof);
	}

	#[test]
	#[should_panic]
	fn decorator_bare_at_panics() {
		scan("@");
	}

	#[test]
	#[should_panic]
	fn decorator_digit_after_at_panics() {
		scan("@1bad");
	}

	#[test]
	#[should_panic]
	fn decorator_space_after_at_panics() {
		scan("@ name");
	}

	#[test]
	fn dots_ok() {
		let types = |src| scan(src)
			.iter()
			.map(|t| t.token_type)
			.collect::<Vec<_>>();

		assert_eq!(types("a.b"), vec![Identifier, Dot, Identifier, Eof]);
		assert_eq!(types("1..10"), vec![Number, DotDot, Number, Eof]);
		assert_eq!(types("1..=10"), vec![Number, DotDotEqual, Number, Eof]);
	}
}