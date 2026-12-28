use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Comment {
    pub column: usize,
    pub text: String,
}

struct Scanner<'a> {
    bytes: &'a [u8],
    comments: BTreeMap<usize, Comment>,
    index: usize,
    line: usize,
    column: usize,
    block_depth: usize,
    in_string: bool,
}

impl<'a> Scanner<'a> {
    const fn new(source: &'a str) -> Self {
        Self {
            bytes: source.as_bytes(),
            comments: BTreeMap::new(),
            index: 0,
            line: 1,
            column: 0,
            block_depth: 0,
            in_string: false,
        }
    }

    fn step(&mut self, source: &str) {
        if self.bytes[self.index] == b'\n' {
            self.newline();
        } else if self.block_depth > 0 {
            self.scan_block();
        } else if self.in_string {
            self.scan_string();
        } else if let Some(end) = raw_string_end(self.bytes, self.index) {
            self.scan_raw_string(end);
        } else if self.bytes[self.index] == b'"' {
            self.in_string = true;
            self.advance(1);
        } else if let Some(end) = char_literal_end(self.bytes, self.index) {
            self.advance(end - self.index);
        } else if self.starts_with(b"//") {
            self.scan_line_comment(source);
        } else if self.starts_with(b"/*") {
            self.comments.insert(
                self.line,
                Comment {
                    column: self.column,
                    text: "/* block comment */".to_owned(),
                },
            );
            self.block_depth = 1;
            self.advance(2);
        } else {
            self.advance(1);
        }
    }

    fn starts_with(&self, value: &[u8]) -> bool {
        self.bytes.get(self.index..self.index + value.len()) == Some(value)
    }

    const fn advance(&mut self, count: usize) {
        self.index += count;
        self.column += count;
    }

    fn newline(&mut self) {
        if self.block_depth > 0 {
            insert_block_line(&mut self.comments, self.line);
        }
        self.line += 1;
        self.column = 0;
        self.index += 1;
    }

    fn scan_block(&mut self) {
        insert_block_line(&mut self.comments, self.line);
        if self.starts_with(b"/*") {
            self.block_depth += 1;
            self.advance(2);
        } else if self.starts_with(b"*/") {
            self.block_depth -= 1;
            self.advance(2);
        } else {
            self.advance(1);
        }
    }

    const fn scan_string(&mut self) {
        match self.bytes[self.index] {
            b'\\' => {
                self.advance(1);
                if self.index < self.bytes.len() && self.bytes[self.index] != b'\n' {
                    self.advance(1);
                }
            }
            b'"' => {
                self.in_string = false;
                self.advance(1);
            }
            _ => self.advance(1),
        }
    }

    fn scan_raw_string(&mut self, end: usize) {
        for byte in &self.bytes[self.index..end] {
            if *byte == b'\n' {
                self.line += 1;
                self.column = 0;
            } else {
                self.column += 1;
            }
        }
        self.index = end;
    }

    fn scan_line_comment(&mut self, source: &str) {
        let start = self.index;
        let start_column = self.column;
        while self.index < self.bytes.len() && self.bytes[self.index] != b'\n' {
            self.advance(1);
        }
        self.comments.insert(
            self.line,
            Comment {
                column: start_column,
                text: source[start..self.index].to_owned(),
            },
        );
    }
}

pub fn collect(source: &str) -> BTreeMap<usize, Comment> {
    let mut scanner = Scanner::new(source);
    while scanner.index < scanner.bytes.len() {
        scanner.step(source);
    }
    scanner.comments
}

fn insert_block_line(comments: &mut BTreeMap<usize, Comment>, line: usize) {
    comments.entry(line).or_insert_with(|| Comment {
        column: 0,
        text: "/* block comment */".to_owned(),
    });
}

fn raw_string_end(bytes: &[u8], index: usize) -> Option<usize> {
    let raw_start = if bytes.get(index..index + 2) == Some(&b"br"[..]) {
        index + 2
    } else if bytes.get(index) == Some(&b'r') {
        index + 1
    } else {
        return None;
    };
    let mut cursor = raw_start;
    while bytes.get(cursor) == Some(&b'#') {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'"') {
        return None;
    }

    let hash_count = cursor - raw_start;
    let terminator_hashes = &bytes[raw_start..cursor];
    let mut end = cursor + 1;
    while end < bytes.len() {
        if bytes[end] == b'"' && bytes.get(end + 1..end + 1 + hash_count) == Some(terminator_hashes)
        {
            return Some(end + 1 + hash_count);
        }
        end += 1;
    }
    Some(bytes.len())
}

fn char_literal_end(bytes: &[u8], index: usize) -> Option<usize> {
    if bytes.get(index) != Some(&b'\'') {
        return None;
    }
    let start = index + 1;
    let closing = if bytes.get(start) == Some(&b'\\') {
        match bytes.get(start + 1) {
            Some(b'u') if bytes.get(start + 2) == Some(&b'{') => {
                start + 4 + bytes[start + 3..].iter().position(|byte| *byte == b'}')?
            }
            Some(b'x') => start + 4,
            Some(_) => start + 2,
            None => return None,
        }
    } else {
        let first = *bytes.get(start)?;
        let width = if first < 0x80 {
            1
        } else if first < 0xE0 {
            2
        } else if first < 0xF0 {
            3
        } else {
            4
        };
        start + width
    };
    (bytes.get(closing) == Some(&b'\'')).then_some(closing + 1)
}
