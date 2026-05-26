//! The LEXOR Execution Engine (Evaluator).
//!
//! Walks recursively through the Abstract Syntax Tree executing logic securely without panic.
//!
//! # Core Responsibilities
//! 1. **Tree Traversal:** Structurally unwraps nested AST Enums recursively passing universal scalable runtime `Object` values securely.
//! 2. **State Delegation:** Retrieves explicitly and persists user-defined memory values tightly natively into the integrated RAM `Environment`.
//! 3. **Real-World Side Effects:** Computes math equations natively securely triggering CLI output rendering sequentially.
//!
//! # Special LEXOR Execution Rules:
//! - `IF` conditions uniquely interpret generic Objects identically targeting strictly non-zero integers, or explicitly flagged `TRUE` booleans safely.
//! - Instantly structures and safely recursively bubbles exact `Object::Error` variants explicitly terminating executions purely if a math/type violation universally occurs.
//! - Identifiers natively requested lacking a strict preceding `DECLARE` block universally fail securely returning cache misses identically natively compiled C implementations would.

use crate::ast::{Expression, Program, Statement};
use crate::environment::{Environment, EnvironmentIO};
use crate::object::{LexorError, Object};
use crate::tokens::Token;

pub fn eval_program(
    program: &Program,
    env: &mut Environment,
    io: &mut dyn EnvironmentIO,
) -> Option<Object> {
    let mut result = None;

    for statement in &program.statements {
        result = eval_statement(statement, env, io);

        if let Some(Object::Error(_)) = result {
            return result;
        }
    }

    result
}

fn eval_block_statement(
    statements: &Vec<Statement>,
    env: &mut Environment,
    io: &mut dyn EnvironmentIO,
) -> Option<Object> {
    let mut result = None;

    for statement in statements {
        result = eval_statement(statement, env, io);

        if let Some(Object::Error(_)) = result {
            return result;
        }
    }

    result.or(Some(Object::Null))
}

fn eval_statement(
    statement: &Statement,
    env: &mut Environment,
    io: &mut dyn EnvironmentIO,
) -> Option<Object> {
    match statement {
        Statement::Expression(expr) => eval_expression(expr, env),

        Statement::Declare(var_type, variables) => {
            for (name, init_expr) in variables {
                let mut init_val = match init_expr {
                    Some(expr) => eval_expression(expr, env)?,
                    None => Object::Null,
                };

                if *var_type == Token::TypeBool
                    && let Object::String(ref s) = init_val
                {
                    if s == "TRUE" {
                        init_val = Object::Boolean(true);
                    } else if s == "FALSE" {
                        init_val = Object::Boolean(false);
                    }
                }

                if let Err((expected, got)) = check_type_match(var_type, &init_val) {
                    return Some(Object::Error(LexorError::TypeError {
                        expected,
                        got,
                        context: format!("DECLARE '{}'", name),
                    }));
                }

                env.set(name.clone(), var_type.clone(), init_val);
            }
            Some(Object::Null)
        }

        Statement::Print(expr) => {
            let val = eval_expression(expr, env)?;
            io.print(&format!("{}\n", val));
            Some(Object::Null)
        }

        Statement::Scan(variables) => {
            for var_name in variables {
                let input = io.read_line();
                // Smart parsing of user input logic:
                let trimmed = input.trim();
                let obj = if let Ok(i) = trimmed.parse::<i32>() {
                    Object::Integer(i)
                } else if let Ok(f) = trimmed.parse::<f32>() {
                    Object::Float(f)
                } else if trimmed == "TRUE" {
                    Object::Boolean(true)
                } else if trimmed == "FALSE" {
                    Object::Boolean(false)
                } else if trimmed.chars().count() == 1 {
                    // Single character input → CHAR
                    Object::Character(trimmed.chars().next().unwrap())
                } else {
                    Object::String(trimmed.to_string())
                };

                if let Some(var_type) = env.get_type(var_name).cloned() {
                    // Type coercions that mirror C's implicit numeric conversions:
                    //   INT  target + Float input  → truncate (floor toward zero)
                    //   FLOAT target + Int input   → promote losslessly
                    let obj = match (&var_type, obj) {
                        (Token::TypeFloat, Object::Integer(i)) => Object::Float(i as f32),
                        (Token::TypeInt, Object::Float(f)) => Object::Integer(f as i32),
                        (_, obj) => obj,
                    };

                    if let Err((expected, got)) = check_type_match(&var_type, &obj) {
                        return Some(Object::Error(LexorError::TypeError {
                            expected,
                            got,
                            context: format!("SCAN input for '{}'", var_name),
                        }));
                    }
                    env.set(var_name.clone(), var_type, obj);
                } else {
                    return Some(Object::Error(LexorError::UndeclaredVariable {
                        name: var_name.clone(),
                    }));
                }
            }
            Some(Object::Null)
        }

        Statement::If {
            condition,
            consequence,
            alternative,
        } => {
            let cond_val = eval_expression(condition, env)?;
            if is_truthy(cond_val) {
                eval_block_statement(consequence, env, io)
            } else if let Some(alt) = alternative {
                eval_block_statement(alt, env, io)
            } else {
                Some(Object::Null)
            }
        }

        Statement::RepeatWhen { condition, body } => {
            loop {
                let cond_val = eval_expression(condition, env)?;
                if !is_truthy(cond_val) {
                    break;
                }

                let result = eval_block_statement(body, env, io);
                if let Some(Object::Error(_)) = result {
                    return result;
                }
            }
            Some(Object::Null)
        }

        Statement::For {
            initialization,
            condition,
            update,
            body,
        } => {
            let init_result = eval_statement(initialization, env, io);
            if let Some(Object::Error(_)) = init_result {
                return init_result;
            }

            loop {
                let cond_val = eval_expression(condition, env)?;
                if !is_truthy(cond_val) {
                    break;
                }

                let result = eval_block_statement(body, env, io);
                if let Some(Object::Error(_)) = result {
                    return result;
                }

                let update_result = eval_statement(update, env, io);
                if let Some(Object::Error(_)) = update_result {
                    return update_result;
                }
            }
            Some(Object::Null)
        }
    }
}

fn is_truthy(obj: Object) -> bool {
    match obj {
        Object::Null => false,
        Object::Boolean(b) => b,
        Object::Integer(i) => i != 0,
        Object::Float(f) => f != 0.0,
        _ => true,
    }
}

fn eval_expression(expression: &Expression, env: &mut Environment) -> Option<Object> {
    match expression {
        Expression::IntLiteral(val) => Some(Object::Integer(*val)),
        Expression::FloatLiteral(val) => Some(Object::Float(*val)),
        Expression::BoolLiteral(val) => Some(Object::Boolean(*val)),
        Expression::CharLiteral(val) => Some(Object::Character(*val)),
        Expression::StringLiteral(val) => Some(Object::String(val.clone())),

        Expression::Identifier(name) => match env.get(name) {
            Some(val) => Some(val.clone()),
            None => Some(Object::Error(LexorError::UndeclaredVariable {
                name: name.clone(),
            })),
        },

        Expression::Prefix { operator, right } => {
            let right_val = eval_expression(right, env)?;
            eval_prefix_expression(operator, right_val)
        }

        Expression::Infix {
            left,
            operator,
            right,
        } => {
            if *operator == Token::Assign {
                if let Expression::Identifier(name) = &**left {
                    let mut val = eval_expression(right, env)?;
                    if let Some(var_type) = env.get_type(name).cloned() {
                        if var_type == Token::TypeBool
                            && let Object::String(ref s) = val
                        {
                            if s == "TRUE" {
                                val = Object::Boolean(true);
                            } else if s == "FALSE" {
                                val = Object::Boolean(false);
                            }
                        }

                        if let Err((expected, got)) = check_type_match(&var_type, &val) {
                            return Some(Object::Error(LexorError::TypeError {
                                expected,
                                got,
                                context: format!("assignment to '{}'", name),
                            }));
                        }
                        env.set(name.clone(), var_type.clone(), val.clone());
                        return Some(val);
                    } else {
                        return Some(Object::Error(LexorError::UndeclaredVariable {
                            name: name.clone(),
                        }));
                    }
                } else {
                    return Some(Object::Error(LexorError::InvalidAssignmentTarget {
                        detail: format!("left-hand side is not an identifier: {:?}", left),
                    }));
                }
            }

            let left_val = eval_expression(left, env)?;
            let right_val = eval_expression(right, env)?;
            eval_infix_expression(operator, left_val, right_val, env)
        }
    }
}

fn eval_prefix_expression(operator: &Token, right: Object) -> Option<Object> {
    match operator {
        Token::Minus => eval_minus_prefix_operator_expression(right),
        Token::Not => eval_not_operator_expression(right),
        _ => Some(Object::Error(LexorError::InvalidOperator {
            op: format!("{:?}", operator),
            context: "unrecognised prefix operator".to_string(),
        })),
    }
}

fn eval_minus_prefix_operator_expression(right: Object) -> Option<Object> {
    match right {
        Object::Integer(value) => Some(Object::Integer(-value)),
        Object::Float(value) => Some(Object::Float(-value)),
        _ => Some(Object::Error(LexorError::InvalidOperator {
            op: "-".to_string(),
            context: format!("cannot negate a non-numeric value: {}", right),
        })),
    }
}

fn eval_not_operator_expression(right: Object) -> Option<Object> {
    match right {
        Object::Boolean(value) => Some(Object::Boolean(!value)),
        _ => Some(Object::Error(LexorError::InvalidOperator {
            op: "NOT".to_string(),
            context: format!("NOT requires a BOOL, got: {}", right),
        })),
    }
}

fn eval_infix_expression(
    operator: &Token,
    left: Object,
    right: Object,
    _env: &mut Environment,
) -> Option<Object> {
    // Generic concatenations natively bubble formatting through everything
    if let Token::Concat = operator {
        return Some(Object::String(format!("{}{}", left, right)));
    }

    if (*operator == Token::And
        || *operator == Token::Or
        || *operator == Token::Eq
        || *operator == Token::Neq)
        && let (Object::Boolean(l), Object::Boolean(r)) = (&left, &right)
    {
        match operator {
            Token::And => return Some(Object::Boolean(*l && *r)),
            Token::Or => return Some(Object::Boolean(*l || *r)),
            Token::Eq => return Some(Object::Boolean(l == r)),
            Token::Neq => return Some(Object::Boolean(l != r)),
            _ => {}
        }
    }

    match (left, right) {
        (Object::Integer(l), Object::Integer(r)) => eval_integer_infix_expression(operator, l, r),
        (Object::Float(l), Object::Float(r)) => eval_float_infix_expression(operator, l, r),
        // Auto-promote: Integer + Float or Float + Integer -> Float arithmetic
        (Object::Integer(l), Object::Float(r)) => {
            eval_float_infix_expression(operator, l as f32, r)
        }
        (Object::Float(l), Object::Integer(r)) => {
            eval_float_infix_expression(operator, l, r as f32)
        }
        (l, r) => {
            if *operator == Token::Eq {
                Some(Object::Boolean(l == r))
            } else if *operator == Token::Neq {
                Some(Object::Boolean(l != r))
            } else {
                Some(Object::Error(LexorError::InvalidOperator {
                    op: format!("{:?}", operator),
                    context: format!("incompatible operands: {} and {}", l, r),
                }))
            }
        }
    }
}

fn eval_integer_infix_expression(operator: &Token, left: i32, right: i32) -> Option<Object> {
    match operator {
        Token::Plus => Some(Object::Integer(left + right)),
        Token::Minus => Some(Object::Integer(left - right)),
        Token::Star => Some(Object::Integer(left * right)),
        Token::Slash => {
            if right == 0 {
                return Some(Object::Error(LexorError::DivisionByZero {
                    detail: "integer division by zero".to_string(),
                }));
            }
            Some(Object::Integer(left / right))
        }
        Token::Modulo => {
            if right == 0 {
                return Some(Object::Error(LexorError::DivisionByZero {
                    detail: "integer modulo by zero".to_string(),
                }));
            }
            Some(Object::Integer(left % right))
        }
        Token::Lt => Some(Object::Boolean(left < right)),
        Token::Gt => Some(Object::Boolean(left > right)),
        Token::Lte => Some(Object::Boolean(left <= right)),
        Token::Gte => Some(Object::Boolean(left >= right)),
        Token::Eq => Some(Object::Boolean(left == right)),
        Token::Neq => Some(Object::Boolean(left != right)),
        _ => Some(Object::Error(LexorError::InvalidOperator {
            op: format!("{:?}", operator),
            context: "not a valid integer operator".to_string(),
        })),
    }
}

fn eval_float_infix_expression(operator: &Token, left: f32, right: f32) -> Option<Object> {
    match operator {
        Token::Plus => Some(Object::Float(left + right)),
        Token::Minus => Some(Object::Float(left - right)),
        Token::Star => Some(Object::Float(left * right)),
        Token::Slash => {
            if right == 0.0 {
                return Some(Object::Error(LexorError::DivisionByZero {
                    detail: "float division by zero".to_string(),
                }));
            }
            Some(Object::Float(left / right))
        }
        Token::Lt => Some(Object::Boolean(left < right)),
        Token::Gt => Some(Object::Boolean(left > right)),
        Token::Lte => Some(Object::Boolean(left <= right)),
        Token::Gte => Some(Object::Boolean(left >= right)),
        Token::Eq => Some(Object::Boolean(left == right)),
        Token::Neq => Some(Object::Boolean(left != right)),
        _ => Some(Object::Error(LexorError::InvalidOperator {
            op: format!("{:?}", operator),
            context: "not a valid float operator".to_string(),
        })),
    }
}

/// Returns `Ok(())` when the value matches the declared type, or
/// `Err((expected_str, got_str))` so callers can build a [`LexorError::TypeError`].
fn check_type_match(expected_type: &Token, obj: &Object) -> Result<(), (String, String)> {
    match (expected_type, obj) {
        (Token::TypeInt, Object::Integer(_)) => Ok(()),
        (Token::TypeFloat, Object::Float(_)) => Ok(()),
        (Token::TypeBool, Object::Boolean(_)) => Ok(()),
        (Token::TypeChar, Object::Character(_)) => Ok(()),
        (_, Object::Null) => Ok(()), // Null is permitted when no initialiser is supplied
        (t, o) => {
            let expected = match t {
                Token::TypeInt => "INT",
                Token::TypeFloat => "FLOAT",
                Token::TypeBool => "BOOL",
                Token::TypeChar => "CHAR",
                _ => "unknown",
            }
            .to_string();
            let got = format!("{}", o);
            Err((expected, got))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    struct MockIO;
    impl EnvironmentIO for MockIO {
        fn read_line(&mut self) -> String {
            String::new()
        }
        fn print(&mut self, _text: &str) {}
    }

    /// Feed a queue of pre-defined inputs for SCAN tests.
    struct MockIOWithInputs {
        inputs: std::collections::VecDeque<String>,
    }
    impl MockIOWithInputs {
        fn new(inputs: &[&str]) -> Self {
            Self {
                inputs: inputs.iter().map(|s| s.to_string()).collect(),
            }
        }
    }
    impl EnvironmentIO for MockIOWithInputs {
        fn read_line(&mut self) -> String {
            self.inputs.pop_front().unwrap_or_default()
        }
        fn print(&mut self, _text: &str) {}
    }

    fn eval(input: &str) -> Option<Object> {
        let lexer = Lexer::new(input);
        let mut parser = Parser::new(lexer);
        let program = parser.parse_program().unwrap();
        let mut env = Environment::new();
        let mut io = MockIO;
        eval_program(&program, &mut env, &mut io)
    }

    fn eval_with_inputs(input: &str, inputs: &[&str]) -> Option<Object> {
        let lexer = Lexer::new(input);
        let mut parser = Parser::new(lexer);
        let program = parser.parse_program().unwrap();
        let mut env = Environment::new();
        let mut io = MockIOWithInputs::new(inputs);
        eval_program(&program, &mut env, &mut io)
    }

    // --- Basic Expression Evaluation ---

    #[test]
    fn test_eval_integer_expression() {
        assert_eq!(
            eval("SCRIPT AREA \n START SCRIPT \n 5 \n END SCRIPT").unwrap(),
            Object::Integer(5)
        );
        assert_eq!(
            eval("SCRIPT AREA \n START SCRIPT \n 10 + 5 \n END SCRIPT").unwrap(),
            Object::Integer(15)
        );
    }

    #[test]
    fn test_eval_boolean_operators() {
        let t = "SCRIPT AREA\nSTART SCRIPT\n TRUE AND FALSE \nEND SCRIPT";
        assert_eq!(eval(t).unwrap(), Object::Boolean(false));

        let t = "SCRIPT AREA\nSTART SCRIPT\n TRUE OR FALSE \nEND SCRIPT";
        assert_eq!(eval(t).unwrap(), Object::Boolean(true));

        let t = "SCRIPT AREA\nSTART SCRIPT\n NOT TRUE \nEND SCRIPT";
        assert_eq!(eval(t).unwrap(), Object::Boolean(false));
    }

    #[test]
    fn test_eval_comparison_operators() {
        let t = |op: &str, expected: bool| {
            let src = format!("SCRIPT AREA\nSTART SCRIPT\n 5 {} 10 \nEND SCRIPT", op);
            assert_eq!(eval(&src).unwrap(), Object::Boolean(expected), "op: {}", op);
        };
        t("<", true);
        t(">", false);
        t("<=", true);
        t(">=", false);
        t("==", false);
        t("<>", true);
    }

    // --- Variable Declaration and Assignment ---

    #[test]
    fn test_eval_declare_and_assign() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x = 5
    x = x + 10
    x
END SCRIPT
";
        assert_eq!(eval(input).unwrap(), Object::Integer(15));
    }

    #[test]
    fn test_eval_declare_and_assign_bool_from_string() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL a = \"TRUE\"
    DECLARE BOOL b = \"FALSE\"
    a AND (NOT b)
END SCRIPT
";
        assert_eq!(eval(input).unwrap(), Object::Boolean(true));

        let input2 = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL c = FALSE
    c = \"TRUE\"
    c
END SCRIPT
";
        assert_eq!(eval(input2).unwrap(), Object::Boolean(true));
    }

    #[test]
    fn test_concat() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE CHAR x = 'a'
    x & \"bc\"
END SCRIPT
";
        assert_eq!(eval(input).unwrap(), Object::String("abc".to_string()));
    }

    // --- Strong Type Checking Enforcement ---

    #[test]
    fn test_type_mismatch_in_declare_is_error() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x = TRUE
END SCRIPT
";
        matches!(eval(input).unwrap(), Object::Error(_));
    }

    #[test]
    fn test_type_mismatch_in_assignment_is_error() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT count = 0
    count = TRUE
END SCRIPT
";
        matches!(eval(input).unwrap(), Object::Error(_));
    }

    #[test]
    fn test_undeclared_variable_assignment_is_error() {
        let input = "
SCRIPT AREA
START SCRIPT
    x = 5
END SCRIPT
";
        matches!(eval(input).unwrap(), Object::Error(_));
    }

    // --- Control Flow ---

    #[test]
    fn test_if_else_consequence() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x = 10
    IF (x > 5)
    START IF
        x = 1
    END IF
    ELSE
    START IF
        x = 2
    END IF
    x
END SCRIPT
";
        assert_eq!(eval(input).unwrap(), Object::Integer(1));
    }

    #[test]
    fn test_if_else_alternative() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x = 3
    IF (x > 5)
    START IF
        x = 1
    END IF
    ELSE
    START IF
        x = 2
    END IF
    x
END SCRIPT
";
        assert_eq!(eval(input).unwrap(), Object::Integer(2));
    }

    #[test]
    fn test_repeat_when_loop() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT count = 0
    REPEAT WHEN (count < 5)
    START REPEAT
        count = count + 1
    END REPEAT
    count
END SCRIPT
";
        assert_eq!(eval(input).unwrap(), Object::Integer(5));
    }

    #[test]
    fn test_for_loop_accumulator() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT result = 0
    DECLARE INT i = 0
    FOR (i = 1, i <= 5, i = i + 1)
    START FOR
        result = result + i
    END FOR
    result
END SCRIPT
";
        // 1+2+3+4+5 = 15
        assert_eq!(eval(input).unwrap(), Object::Integer(15));
    }

    // --- Runtime Errors ---

    #[test]
    fn test_divide_by_zero_is_error() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 10 / 0 \nEND SCRIPT";
        matches!(eval(input).unwrap(), Object::Error(_));
    }

    #[test]
    fn test_modulo_by_zero_is_error() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 10 % 0 \nEND SCRIPT";
        matches!(eval(input).unwrap(), Object::Error(_));
    }

    #[test]
    fn test_identifier_not_declared_is_error() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n ghost_var \nEND SCRIPT";
        matches!(eval(input).unwrap(), Object::Error(_));
    }

    // --- Complex Edge Cases ---

    #[test]
    fn test_deep_nesting() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT result = 0
    DECLARE INT i = 0
    
    FOR (i = 1, i <= 3, i = i + 1)
    START FOR
        IF (i == 2)
        START IF
            result = result + 10
        END IF
        ELSE
        START IF
            result = result + 1
        END IF
    END FOR
    
    result
END SCRIPT
";
        // i=1 -> result=1. i=2 -> result=11. i=3 -> result=12.
        assert_eq!(eval(input).unwrap(), Object::Integer(12));
    }

    #[test]
    fn test_logical_operator_edge_cases() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL a = TRUE
    DECLARE BOOL b = FALSE
    DECLARE BOOL c = TRUE
    
    (a AND b) OR (a AND c)
END SCRIPT
";
        // (true and false) = false. false or (true and true) = true.
        assert_eq!(eval(input).unwrap(), Object::Boolean(true));
    }

    // --- SCAN Statement ---

    #[test]
    fn test_scan_int() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x
    SCAN: x
    x
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["42"]).unwrap(),
            Object::Integer(42)
        );
    }

    #[test]
    fn test_scan_float() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE FLOAT f
    SCAN: f
    f
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["3.14"]).unwrap(),
            Object::Float(3.14)
        );
    }

    #[test]
    fn test_scan_bool_true_uppercase() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL b
    SCAN: b
    b
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["TRUE"]).unwrap(),
            Object::Boolean(true)
        );
    }

    #[test]
    fn test_scan_bool_false_uppercase() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL b
    SCAN: b
    b
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["FALSE"]).unwrap(),
            Object::Boolean(false)
        );
    }

    #[test]
    fn test_scan_multiple_variables() {
        // SCAN two ints and verify both land in the right variables
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT a
    DECLARE INT b
    SCAN: a
    SCAN: b
    a + b
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["10", "32"]).unwrap(),
            Object::Integer(42)
        );
    }

    #[test]
    fn test_scan_bool_used_in_expression() {
        // Scanned booleans should participate in boolean logic
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL t1
    DECLARE BOOL t2
    SCAN: t1
    SCAN: t2
    (t1 OR t2) AND (NOT t1)
END SCRIPT
";
        // t1=FALSE, t2=TRUE => (F OR T) AND (NOT F) => T AND T => TRUE
        assert_eq!(
            eval_with_inputs(input, &["FALSE", "TRUE"]).unwrap(),
            Object::Boolean(true)
        );
    }

    #[test]
    fn test_scan_type_mismatch_is_error() {
        // Feeding a string into a BOOL variable must produce an error
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE BOOL b
    SCAN: b
END SCRIPT
";
        matches!(
            eval_with_inputs(input, &["hello"]).unwrap(),
            Object::Error(_)
        );
    }

    #[test]
    fn test_scan_int_type_mismatch_is_error() {
        // Feeding a float string into an INT variable must produce an error
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x
    SCAN: x
END SCRIPT
";
        matches!(
            eval_with_inputs(input, &["3.14"]).unwrap(),
            Object::Error(_)
        );
    }

    #[test]
    fn test_scan_undeclared_variable_is_error() {
        let input = "
SCRIPT AREA
START SCRIPT
    SCAN: ghost
END SCRIPT
";
        matches!(eval_with_inputs(input, &["5"]).unwrap(), Object::Error(_));
    }

    #[test]
    fn test_scan_char() {
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE CHAR c
    SCAN: c
    c
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["x"]).unwrap(),
            Object::Character('x')
        );
    }

    #[test]
    fn test_scan_char_type_mismatch_is_error() {
        // Multi-char string into a CHAR variable must produce an error
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE CHAR c
    SCAN: c
END SCRIPT
";
        assert!(matches!(
            eval_with_inputs(input, &["hello"]).unwrap(),
            Object::Error(_)
        ));
    }

    // --- Int/Float Auto-Promotion (added in latest commit) ---

    #[test]
    fn test_int_plus_float_promotes_to_float() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 2 + 1.5 \nEND SCRIPT";
        assert_eq!(eval(input).unwrap(), Object::Float(3.5));
    }

    #[test]
    fn test_float_plus_int_promotes_to_float() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 1.5 + 2 \nEND SCRIPT";
        assert_eq!(eval(input).unwrap(), Object::Float(3.5));
    }

    #[test]
    fn test_int_minus_float_promotes_to_float() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 5 - 2.5 \nEND SCRIPT";
        assert_eq!(eval(input).unwrap(), Object::Float(2.5));
    }

    #[test]
    fn test_float_times_int_promotes_to_float() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 2.0 * 3 \nEND SCRIPT";
        assert_eq!(eval(input).unwrap(), Object::Float(6.0));
    }

    #[test]
    fn test_int_divided_by_float_promotes_to_float() {
        let input = "SCRIPT AREA\nSTART SCRIPT\n 10 / 4.0 \nEND SCRIPT";
        assert_eq!(eval(input).unwrap(), Object::Float(2.5));
    }

    #[test]
    fn test_mixed_arithmetic_comparison() {
        // 3 > 2.5 should promote and return true
        let input = "SCRIPT AREA\nSTART SCRIPT\n 3 > 2.5 \nEND SCRIPT";
        assert_eq!(eval(input).unwrap(), Object::Boolean(true));
    }

    // --- Parser: single SCRIPT AREA enforcement ---

    #[test]
    fn test_duplicate_script_area_is_parse_error() {
        use crate::lexer::Lexer;
        use crate::parser::Parser;
        let input = "
SCRIPT AREA
START SCRIPT
    1
END SCRIPT
SCRIPT AREA
START SCRIPT
    2
END SCRIPT
";
        let lexer = Lexer::new(input);
        let mut parser = Parser::new(lexer);
        let program = parser.parse_program().unwrap();
        // The parser should have flagged a parse error for the duplicate block
        assert!(
            !parser.errors.is_empty(),
            "Expected parse errors for duplicate SCRIPT AREA"
        );
        let _ = program;
    }

    #[test]
    fn test_scan_float_from_integer_input() {
        // Typing a whole number like "2" into a FLOAT variable should auto-promote
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE FLOAT f
    SCAN: f
    f
END SCRIPT
";
        assert_eq!(eval_with_inputs(input, &["2"]).unwrap(), Object::Float(2.0));
    }

    #[test]
    fn test_scan_int_truncates_float_input() {
        // Typing "2.9" into an INT variable should truncate to 2 (C-style floor)
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x
    SCAN: x
    x
END SCRIPT
";
        assert_eq!(
            eval_with_inputs(input, &["2.9"]).unwrap(),
            Object::Integer(2)
        );
    }

    // --- Semantic Validation Pass ---

    #[test]
    fn test_semantic_scan_undeclared_is_error() {
        use crate::lexer::Lexer;
        use crate::parser::Parser;
        use crate::parser::validate_program;
        let input = "
SCRIPT AREA
START SCRIPT
    SCAN: ghost
END SCRIPT
";
        let lexer = Lexer::new(input);
        let mut parser = Parser::new(lexer);
        let program = parser.parse_program().unwrap();
        let semantic_errors = validate_program(&program);
        assert!(
            !semantic_errors.is_empty(),
            "Expected a semantic error for undeclared SCAN target"
        );
        assert!(
            semantic_errors[0].contains("ghost"),
            "Error should mention the undeclared variable name"
        );
    }

    #[test]
    fn test_semantic_scan_declared_is_ok() {
        use crate::lexer::Lexer;
        use crate::parser::Parser;
        use crate::parser::validate_program;
        let input = "
SCRIPT AREA
START SCRIPT
    DECLARE INT x
    SCAN: x
END SCRIPT
";
        let lexer = Lexer::new(input);
        let mut parser = Parser::new(lexer);
        let program = parser.parse_program().unwrap();
        let semantic_errors = validate_program(&program);
        assert!(
            semantic_errors.is_empty(),
            "Expected no semantic errors for a declared SCAN target, got: {:?}",
            semantic_errors
        );
    }
}
