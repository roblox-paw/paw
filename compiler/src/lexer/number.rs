const RADIX_PREFIXES: &[(&str, u32)] = &[
	("0x", 16),
	("0b", 2),
	("0o", 8),
];

pub(super) fn has_radix_prefix(text: &str) -> bool {
	RADIX_PREFIXES
        .iter()
        .any(|(prefix, _)| text.starts_with(prefix))
}

pub(super) fn parse_number(text: &str) -> Option<f64> {
	let (digits, radix) = RADIX_PREFIXES
		.iter()
		.find_map(|&(prefix, radix)| Some((text.strip_prefix(prefix)?, radix)))
		.unwrap_or((text, 10));

	let is_digit = |c: char| c.is_digit(radix);
	if !digits
		.strip_prefix('.')
		.unwrap_or(digits)
		.split('_')
		.all(|part| part.starts_with(is_digit) && part.ends_with(is_digit))
	{
		return None;
	}

	let digits = digits.replace('_', "");
	let value = match radix {
		10 => digits.parse().ok()?,
		_ => u64::from_str_radix(&digits, radix).ok()? as f64,
	};

	// "1e999" overflows to infinity, so we're going to reject it
	// it's possible to emit for example math.huge, but ehh......
	value.is_finite().then_some(value)
}