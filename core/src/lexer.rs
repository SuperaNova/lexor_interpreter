//! The LEXOR Scanner (Lexical Analyzer).
//!
//! The Lexer (Tokenizer) is the critical first step of the interpreter.
//! It takes the raw source code text (e.g., "DECLARE INT x") and lazily
//! breaks it tightly into categorized `Tokens` utilizing a standard Rust Iterator pattern.
//!
//! # Core Responsibilities
//! 1. **Character Consumption:** Reads the text character by character iteratively matching Lexor grammar.
//! 2. **Categorization:** Groups arbitrary characters accurately into structural `Keywords` or `Identifiers`.
//! 3. **Type Recognition:** Distinguishes purely typed numeric variables natively (`Int` vs `Float`).
//! 4. **Position Tracking:** Precisely records the current source `line` and `col` to produce readable error diagnostics.
//!
//! # Special Specific LEXOR Rules:
//! - Safely structurally ignores any inline user comments prefixed strictly with `%%`.
//! - Identifies `$` accurately as the string evaluation delimiting token.
//! - Effortlessly parses custom code escape characters shielded inside `[ ]` brackets.

use crate::tokens::Token;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Clone)]
pub struct Lexer<'a> {
    // the input is our iterator over the characters of the source code.
    // Peekable so we can look ahead at the next character without losing information.
    input: Peekable<Chars<'a>>,
    /// Current line number (1-indexed).
    pub line: usize,
    /// Current column number (1-indexed).
    pub col: usize,
}

impl<'a> Lexer<'a> {
    /// Creates a new Lexer from a source string, starting at line 1, col 1.
    pub fn new(input: &'a str) -> Self {
        Self {
            input: input.chars().peekable(),
            line: 1,
            col: 1,
        }
    }

    /// Peek at the next character without consuming it.
    fn peek_char(&mut self) -> char {
        *self.input.peek().unwrap_or(&'\0')
    }

    /// Advance by one character, updating line/col tracking.
    fn advance(&mut self) -> Option<char> {
        let ch = self.input.next();
        match ch {
            Some('\n') => {
                self.line += 1;
                self.col = 1;
            }
            Some(_) => {
                self.col += 1;
            }
            None => {}
        }
        ch
    }

    /// Skip spaces and tabs only (not newlines — they are significant tokens).
    fn skip_whitespace(&mut self) {
        while let Some(&ch) = self.input.peek() {
            if ch == ' ' || ch == '\t' || ch == '\r' {
                self.advance();
            } else {
                break;
            }
        }
    }

    pub fn next_token(&mut self) -> Option<Token> {
        // skip whitespace
        self.skip_whitespace();

        // read the next character. if None, we are at End of File.
        let ch = self.advance()?;

        match ch {
            // Terminations & Print Symbols
            '\n' => Some(Token::Newline),
            '\r' => {
                // windows \r\n — advance already counted \r, skip \n manually
                if self.peek_char() == '\n' {
                    self.advance();
                }
                Some(Token::Newline)
            }
            '$' => Some(Token::Dollar), // Used in PRINT

            // Simple Operators
            ',' => Some(Token::Comma),
            ':' => Some(Token::Colon),
            '(' => Some(Token::LParen),
            ')' => Some(Token::RParen),
            '+' => Some(Token::Plus),
            '-' => Some(Token::Minus),
            '*' => Some(Token::Star),
            '/' => Some(Token::Slash),
            '&' => Some(Token::Concat),

            // Operators that need lookahead

            // % -> modulo or comment %%
            '%' => {
                if self.peek_char() == '%' {
                    self.consume_comment();
                    self.next_token() // Recursively get the next real token
                } else {
                    Some(Token::Modulo)
                }
            }

            // = -> assign or equal ==
            '=' => {
                if self.peek_char() == '=' {
                    self.advance();
                    Some(Token::Eq)
                } else {
                    Some(Token::Assign)
                }
            }

            // < -> less than, less than or equal to <=, or not equal to <>
            '<' => match self.peek_char() {
                '=' => {
                    self.advance();
                    Some(Token::Lte)
                }
                '>' => {
                    self.advance();
                    Some(Token::Neq)
                }
                _ => Some(Token::Lt),
            },

            // > -> greater than or greater than or equal to >=
            '>' => {
                if self.peek_char() == '=' {
                    self.advance();
                    Some(Token::Gte)
                } else {
                    Some(Token::Gt)
                }
            }

            // Complex Tokens (Handled by Helpers)
            '[' => self.read_escape_sequence(),
            '"' => self.read_string(),
            '\'' => self.read_char_literal(),

            // Words (Keywords or Variables)
            c if c.is_alphabetic() || c == '_' => Some(self.read_identifier(c)),

            // Numbers (Int or Float)
            c if c.is_ascii_digit() => Some(self.read_number(c)),

            // Unknown Character
            _ => Some(Token::Illegal(ch.to_string())),
        }
    }

    /// Eat comments starting with `%%` until end of line.
    fn consume_comment(&mut self) {
        self.advance(); // Eat second %
        while let Some(&ch) = self.input.peek() {
            if ch == '\n' || ch == '\r' {
                break;
            }
            self.advance();
        }
    }

    fn read_escape_sequence(&mut self) -> Option<Token> {
        let mut content = String::new();
        while let Some(ch) = self.advance() {
            content.push(ch);
            if content == "]" {
                if self.peek_char() == ']' {
                    self.advance(); // Consume the closing ']'
                    break;
                }
            } else if ch == ']' {
                content.pop(); // Remove the closing ']'
                break;
            }
        }
        match content.as_str() {
            "#" => Some(Token::CharLit('#')), // [#]
            "[" => Some(Token::CharLit('[')), // [[]
            "]" => Some(Token::CharLit(']')), // []]
            _ if content.chars().count() == 1 => {
                Some(Token::CharLit(content.chars().next().unwrap()))
            }
            _ => Some(Token::Illegal(format!("[{}]", content))),
        }
    }

    /// Handle identifiers and keywords (all-caps keywords, lowercase identifiers).
    fn read_identifier(&mut self, first: char) -> Token {
        let mut ident = String::new();
        ident.push(first);
        while let Some(&ch) = self.input.peek() {
            if ch.is_alphanumeric() || ch == '_' {
                ident.push(self.advance().unwrap());
            } else {
                break;
            }
        }
        match ident.as_str() {
            "DECLARE" => Token::Declare,
            "PRINT" => Token::Print,
            "SCAN" => Token::Scan,
            "IF" => Token::If,
            "ELSE" => Token::Else,
            "FOR" => Token::For,
            "REPEAT" => Token::Repeat,
            "WHEN" => Token::When,
            "START" => Token::Start,
            "END" => Token::End,
            "SCRIPT" => Token::Script,
            "AREA" => Token::Area,
            "INT" => Token::TypeInt,
            "CHAR" => Token::TypeChar,
            "BOOL" => Token::TypeBool,
            "FLOAT" => Token::TypeFloat,
            "AND" => Token::And,
            "OR" => Token::Or,
            "NOT" => Token::Not,
            "TRUE" => Token::BoolLit(true),
            "FALSE" => Token::BoolLit(false),
            _ => Token::Identifier(ident),
        }
    }

    /// Parses an integer or float literal token.
    fn read_number(&mut self, first: char) -> Token {
        let mut num_str = String::new();
        num_str.push(first);
        let mut has_decimal = false;

        while let Some(&ch) = self.input.peek() {
            if ch.is_ascii_digit() {
                num_str.push(self.advance().unwrap());
            } else if ch == '.' {
                if has_decimal {
                    break;
                }
                has_decimal = true;
                num_str.push(self.advance().unwrap());
            } else {
                break;
            }
        }

        if has_decimal {
            Token::FloatLit(num_str.parse::<f32>().unwrap_or(0.0))
        } else {
            Token::IntLit(num_str.parse::<i32>().unwrap_or(0))
        }
    }

    /// Parses a `"string"` literal.
    fn read_string(&mut self) -> Option<Token> {
        let mut s = String::new();
        while let Some(ch) = self.advance() {
            if ch == '"' {
                break;
            }
            s.push(ch);
        }
        Some(Token::StringLit(s))
    }

    /// Parses a `'c'` character literal.
    fn read_char_literal(&mut self) -> Option<Token> {
        let ch = self.advance()?;
        if self.peek_char() == '\'' {
            self.advance();
        }
        Some(Token::CharLit(ch))
    }
}

// Emulate an iterator for the Lexer so we can easily loop over tokens
impl<'a> Iterator for Lexer<'a> {
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_token()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(input: &str) -> Vec<Token> {
        Lexer::new(input).collect()
    }

    #[test]
    fn test_keywords_and_types() {
        let input =
            "DECLARE PRINT SCAN IF ELSE FOR REPEAT WHEN START END SCRIPT AREA INT CHAR BOOL FLOAT";
        let expected = vec![
            Token::Declare,
            Token::Print,
            Token::Scan,
            Token::If,
            Token::Else,
            Token::For,
            Token::Repeat,
            Token::When,
            Token::Start,
            Token::End,
            Token::Script,
            Token::Area,
            Token::TypeInt,
            Token::TypeChar,
            Token::TypeBool,
            Token::TypeFloat,
        ];
        assert_eq!(lex(input), expected);
    }

    #[test]
    fn test_operators() {
        let input = "+ - * / % == <> < > <= >= & = AND OR NOT :";
        let expected = vec![
            Token::Plus,
            Token::Minus,
            Token::Star,
            Token::Slash,
            Token::Modulo,
            Token::Eq,
            Token::Neq,
            Token::Lt,
            Token::Gt,
            Token::Lte,
            Token::Gte,
            Token::Concat,
            Token::Assign,
            Token::And,
            Token::Or,
            Token::Not,
            Token::Colon,
        ];
        assert_eq!(lex(input), expected);
    }

    #[test]
    fn test_literals() {
        let input = "123 3.14 TRUE FALSE 'a' \"hello world\" my_var";
        let expected = vec![
            Token::IntLit(123),
            Token::FloatLit(3.14),
            Token::BoolLit(true),
            Token::BoolLit(false),
            Token::CharLit('a'),
            Token::StringLit("hello world".to_string()),
            Token::Identifier("my_var".to_string()),
        ];
        assert_eq!(lex(input), expected);
    }

    #[test]
    fn test_escape_sequences() {
        let input = "[#] [[] []]";
        let expected = vec![
            Token::CharLit('#'),
            Token::CharLit('['),
            Token::CharLit(']'),
        ];
        assert_eq!(lex(input), expected);
    }

    #[test]
    fn test_structure_and_comments() {
        let input = "DECLARE INT x = 10 %%\n$\n";
        let expected = vec![
            Token::Declare,
            Token::TypeInt,
            Token::Identifier("x".to_string()),
            Token::Assign,
            Token::IntLit(10),
            Token::Newline,
            Token::Dollar,
            Token::Newline,
        ];
        assert_eq!(lex(input), expected);
    }

    #[test]
    fn test_illegal_characters_and_edges() {
        let input = "DECLARE ^ x = @";
        let expected = vec![
            Token::Declare,
            Token::Illegal("^".to_string()),
            Token::Identifier("x".to_string()),
            Token::Assign,
            Token::Illegal("@".to_string()),
        ];
        assert_eq!(lex(input), expected);

        let empty_input = "   \t   ";
        assert_eq!(lex(empty_input), vec![]);
    }
}
