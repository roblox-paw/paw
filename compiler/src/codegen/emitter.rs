#![allow(dead_code)]
use std::io::{self, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tok {
    Word, Op
}

pub struct Emitter<'e> {
    out: &'e mut dyn Write,
    indent: usize,
    start_line: bool,
    error: Option<io::Error>,
}

impl<'e> Emitter<'e> {
    pub fn new(out: &'e mut dyn Write) -> Self {
        Self {
            out,
            indent: 0,
            start_line: true,
            error: None
        }
    }

    pub fn finish(self) -> io::Result<()> {
        match self.error {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn write_raw(&mut self, bytes: &[u8]) {
        if self.error.is_none() {
            if let Err(e) = self.out.write_all(bytes) {
                self.error = Some(e);
            }
        }
    }

    pub fn token(&mut self, kind: Tok, text: &str) {
        if self.start_line {
            self.emit_indent();
        }
        else if self.needs_space(kind) {
            self.write_raw(b" ");
        }
        self.write_raw(text.as_bytes());
    }

    pub fn word(&mut self, text: &str) {
        self.token(Tok::Word, text);
    }

    pub fn op(&mut self, text: &str) {
        self.token(Tok::Op, text);
    }

    fn needs_space(&self, kind: Tok) -> bool {
        match kind {
            Tok::Word | Tok::Op => true,
        }
    }

    pub fn write(&mut self, s: &str) {
        self.write_raw(s.as_bytes());
        self.start_line = false;
    }

    pub fn write_spaced(&mut self, s: &str) {
        self.write_raw(b" ");
        self.write_raw(s.as_bytes());
        self.write_raw(b" ");

        self.start_line = false;
    }

    pub fn writeln(&mut self, s: &str) {
        self.emit_indent();
        self.write_raw(s.as_bytes());
        self.newline();
    }

    pub fn newline(&mut self) {
        self.write_raw(b"\n");
        self.start_line = true;
    }

    pub fn emit_indent(&mut self) {
        for _ in 0..self.indent {
            self.write_raw(b"\t");
        }
        self.start_line = false;
    }

    pub fn indent(&mut self) {
        self.indent += 1;
    }

    pub fn dedent(&mut self) {
        self.indent = self.indent.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(f: impl FnOnce(&mut Emitter)) -> String {
        let mut buf = Vec::new();
        let mut e = Emitter::new(&mut buf);
        f(&mut e);

        e.finish().expect("unexpected error in test");
        String::from_utf8(buf).expect("emitter produced invalid utf-8")
    }

    #[test]
    fn writeln_no_indent() {
        let out = collect(|e| e.writeln("local x = 1"));
        assert_eq!(out, "local x = 1\n");
    }

    #[test]
    fn writeln_one_indent() {
        let out = collect(|e| {
            e.indent();
            e.writeln("local x = 1");
        });
        assert_eq!(out, "\tlocal x = 1\n");
    }

    #[test]
    fn writeln_two_indent() {
        let out = collect(|e| {
            e.indent();
            e.indent();
            e.writeln("local x = 1");
        });
        assert_eq!(out, "\t\tlocal x = 1\n");
    }

    #[test]
    fn dedent_no_underflow() {
        let out = collect(|e| {
            e.dedent();
            e.dedent();
            e.writeln("x");
        });
        assert_eq!(out, "x\n");
    }

    #[test]
    fn indent_dedent_balance() {
        let out = collect(|e| {
            e.writeln("if true then");
            e.indent();
            e.writeln("local x = 1");
            e.dedent();
            e.writeln("end");
        });
        assert_eq!(out, "if true then\n\tlocal x = 1\nend\n");
    }

    #[test]
    fn continues_line() {
        let out = collect(|e| {
            e.emit_indent();
            e.write("local x");
            e.write(" = ");
            e.write("1");
            e.newline();
        });
        assert_eq!(out, "local x = 1\n");
    }

    #[test]
    fn newline_no_indent() {
        let out = collect(|e| {
            e.indent();
            e.writeln("local x = 1");
            e.newline();
            e.writeln("local y = 2");
        });
        assert_eq!(out, "\tlocal x = 1\n\n\tlocal y = 2\n");
    }

    #[test]
    fn write_spaced_wraps_in_single_spaces() {
        let out = collect(|e| {
            e.write("1");
            e.write_spaced("+");
            e.write("2");
        });
        assert_eq!(out, "1 + 2");
    }

    #[test]
    fn tokens_seperated() {
        let out = collect(|e| {
            e.word("local");
            e.word("x");
            e.op("=");
            e.word("1");
            e.newline();
        });
        assert_eq!(out, "local x = 1\n");
    }

    #[test]
    #[should_panic]
    fn write_to_failing_sink_panics() {
        struct FailWrite;
        impl io::Write for FailWrite {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "fail"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut sink = FailWrite;
        let mut e = Emitter::new(&mut sink);
        e.writeln("x");
        e.finish().expect("io should have failed");
    }
}