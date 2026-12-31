use std::fmt;

#[derive(Clone, Debug, Default)]
pub struct CodeWriter {
    indent: usize,
    text: String,
}

/// The runtime of the game goes by an older Unicode, where U+200B was a space.
pub(crate) fn is_white_space(own: char) -> bool {
    own.is_whitespace() || own == '\u{200b}'
}

pub(crate) fn trimmed(text: &str) -> &str {
    text.trim_matches(|own| is_white_space(own) || own == '\u{feff}')
}

impl CodeWriter {
    pub fn increase_indent(&mut self) {
        self.indent += 1;
    }

    pub fn decrease_indent(&mut self) {
        self.indent -= 1;
    }

    pub fn append(&mut self, code: &str) {
        self.append_trimmed(false, code);
    }

    pub fn append_trimmed(&mut self, trim: bool, code: &str) {
        let code = if trim { trimmed(code) } else { code };
        for (place, line) in code.split('\n').enumerate() {
            if place > 0 {
                self.text.push('\n');
            }
            let is_last = place == code.matches('\n').count();
            let line = if is_last { line } else { line.strip_suffix('\r').unwrap_or(line) };
            if !line.chars().all(is_white_space) {
                self.text.extend(std::iter::repeat_n('\t', self.indent));
                self.text.push_str(line);
            }
        }
    }

    pub fn append_line(&mut self, code: &str) {
        self.append(code);
        self.text.push('\n');
    }

    pub fn append_lines(&mut self, count: usize) {
        self.text.extend(std::iter::repeat_n('\n', count));
    }

    pub fn append_format(&mut self, code: fmt::Arguments) {
        self.append(&code.to_string());
    }

    pub fn append_line_format(&mut self, code: fmt::Arguments) {
        self.append_line(&code.to_string());
    }
}

impl fmt::Display for CodeWriter {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.text)
    }
}
