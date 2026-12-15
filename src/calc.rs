//! Calculator engine: expression parsing, evaluation, formatting and input state.
//!
//! The engine is deliberately independent of the GUI. It supports:
//! * `+`, `−`, `×`, `÷` and `^` with the usual operator precedence;
//! * parentheses, unary minus, percentages and factorials;
//! * trigonometric functions (in degrees or radians), logarithms, roots,
//!   absolute value, the constants π and e;
//! * a comma as the decimal separator (a dot is accepted as well);
//! * history of the last [`MAX_HISTORY`] successful calculations;
//! * a multi-entry memory list (MS, MR, M+, M−, MC).

use std::f64::consts::{E, PI};
use std::fmt;

/// Maximum number of characters that the user can enter in an expression.
pub const MAX_EXPRESSION_LEN: usize = 128;
/// Maximum number of calculations kept in the history.
pub const MAX_HISTORY: usize = 50;

/// Errors that can occur while evaluating an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcError {
    Empty,
    Incomplete,
    Invalid,
    DivisionByZero,
    Overflow,
    SqrtDomain,
    LogDomain,
    TrigDomain,
    TanUndefined,
    FactorialDomain,
    Domain,
}

impl CalcError {
    /// Errors that simply mean "the expression is not finished yet".
    pub fn is_incomplete(self) -> bool {
        matches!(self, CalcError::Empty | CalcError::Incomplete)
    }
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CalcError::Empty => "Введите выражение",
            CalcError::Incomplete => "Незавершённое выражение",
            CalcError::Invalid => "Некорректное выражение",
            CalcError::DivisionByZero => "Деление на ноль",
            CalcError::Overflow => "Слишком большое число",
            CalcError::SqrtDomain => "Корень из отрицательного числа",
            CalcError::LogDomain => "Логарифм только для положительных чисел",
            CalcError::TrigDomain => "Аргумент вне области определения",
            CalcError::TanUndefined => "Тангенс не определён",
            CalcError::FactorialDomain => "Факториал только для целых неотрицательных",
            CalcError::Domain => "Недопустимое значение",
        })
    }
}

/// Unit used by trigonometric functions and inverse trigonometric functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AngleMode {
    /// Degrees (the default for the GUI calculator).
    #[default]
    Degrees,
    /// Radians.
    Radians,
}

/// Mathematical functions understood by the expression parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathFunction {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sqrt,
    Cbrt,
    Ln,
    Log10,
    Abs,
}

impl MathFunction {
    /// Text inserted into an expression by the GUI for this function.
    pub fn prefix(self) -> &'static str {
        match self {
            MathFunction::Sin => "sin(",
            MathFunction::Cos => "cos(",
            MathFunction::Tan => "tan(",
            MathFunction::Asin => "asin(",
            MathFunction::Acos => "acos(",
            MathFunction::Atan => "atan(",
            MathFunction::Sqrt => "√(",
            // The default proportional font has ³ and √ but no ∛ glyph, so the
            // GUI and expressions use "³√("; the parser also accepts "cbrt("
            // and the single-character "∛(" form.
            MathFunction::Cbrt => "³√(",
            MathFunction::Ln => "ln(",
            MathFunction::Log10 => "log(",
            MathFunction::Abs => "abs(",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "sin" => Some(MathFunction::Sin),
            "cos" => Some(MathFunction::Cos),
            "tan" => Some(MathFunction::Tan),
            "asin" => Some(MathFunction::Asin),
            "acos" => Some(MathFunction::Acos),
            "atan" => Some(MathFunction::Atan),
            "sqrt" => Some(MathFunction::Sqrt),
            "cbrt" => Some(MathFunction::Cbrt),
            "ln" => Some(MathFunction::Ln),
            "log" => Some(MathFunction::Log10),
            "abs" => Some(MathFunction::Abs),
            _ => None,
        }
    }
}

/// Named constants understood by the expression parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constant {
    Pi,
    E,
}

impl Constant {
    /// Text inserted into an expression for this constant.
    pub fn symbol(self) -> &'static str {
        match self {
            Constant::Pi => "π",
            Constant::E => "e",
        }
    }
}

/// A completed calculation, newest first in [`Calculator::history`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub expression: String,
    pub result: String,
}

/// Evaluate a user-facing expression with an explicit angle unit.
///
/// `×`/`*`, `÷`/`/`, `−`/`-` and comma/dot decimal separators are all accepted.
pub fn evaluate_with_mode(expression: &str, angle_mode: AngleMode) -> Result<f64, CalcError> {
    let chars: Vec<char> = expression.chars().collect();
    if chars.iter().all(|c| c.is_whitespace()) {
        return Err(CalcError::Empty);
    }

    let mut parser = Parser { chars, pos: 0 };
    let ast = parser.parse_expression()?;
    parser.skip_whitespace();
    if parser.pos != parser.chars.len() {
        return Err(CalcError::Invalid);
    }
    eval_ast(&ast, angle_mode)
}

/// Format a finite result for display using a comma as decimal separator.
///
/// Results are rounded to 12 significant digits. Very large and very small
/// values are shown in scientific notation (for example `1,5e+20` is shown as
/// `1,5e20`).
pub fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "Ошибка".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }

    // Round to 12 significant digits first; this also removes artefacts such as
    // 0.1 + 0.2 = 0.30000000000000004.
    let rounded = round_significant(value);
    let abs = rounded.abs();

    let text = if !(1e-9..1e15).contains(&abs) {
        let scientific = format!("{rounded:.11e}");
        let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
        let exponent: i32 = exponent.parse().unwrap_or(0);
        format!("{}e{}", trim_fraction(mantissa).replace('.', ","), exponent)
    } else {
        let exponent = abs.log10().floor() as i32;
        let decimals = (11 - exponent).clamp(0, 20) as usize;
        let plain = format!("{rounded:.decimals$}");
        trim_fraction(&plain).replace('.', ",")
    };

    // Use the typographic minus on display; the parser accepts both signs.
    match text.strip_prefix('-') {
        Some(rest) => format!("−{rest}"),
        None => text,
    }
}

fn trim_fraction(text: &str) -> &str {
    if !text.contains('.') {
        return text;
    }
    let text = text.trim_end_matches('0');
    text.trim_end_matches('.')
}

/// Round a finite value to the 12 significant digits used for display.
///
/// Memory operations use the same precision, so adding values to memory twice
/// gives the same result as adding the numbers shown on the display.
fn round_significant(value: f64) -> f64 {
    format!("{value:.11e}").parse().unwrap_or(value)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
enum Ast {
    Number(f64),
    Neg(Box<Ast>),
    Percent(Box<Ast>),
    Factorial(Box<Ast>),
    Power(Box<Ast>, Box<Ast>),
    Function(MathFunction, Box<Ast>),
    Group(Box<Ast>),
    Binary(BinOp, Box<Ast>, Box<Ast>),
}

/// Results of trigonometric functions within this distance from 0 or ±1 are
/// snapped to those exact values. This hides floating-point artefacts such as
/// `sin(180°) = 1.2246e-16` or `cos(90°) = 6.1232e-17`.
const TRIG_SNAP: f64 = 1e-15;

fn eval_ast(ast: &Ast, angle_mode: AngleMode) -> Result<f64, CalcError> {
    let value = match ast {
        Ast::Number(value) => *value,
        Ast::Group(inner) => eval_ast(inner, angle_mode)?,
        Ast::Neg(inner) => -eval_ast(inner, angle_mode)?,
        Ast::Percent(inner) => eval_ast(inner, angle_mode)? / 100.0,
        Ast::Factorial(inner) => factorial(eval_ast(inner, angle_mode)?)?,
        Ast::Power(base, exponent) => {
            let base = eval_ast(base, angle_mode)?;
            let exponent = eval_ast(exponent, angle_mode)?;
            if base == 0.0 && exponent < 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            let value = base.powf(exponent);
            if value.is_nan() {
                return Err(CalcError::Domain);
            }
            value
        }
        Ast::Function(function, argument) => {
            let argument = eval_ast(argument, angle_mode)?;
            eval_function(*function, argument, angle_mode)?
        }
        Ast::Binary(BinOp::Add, left, right) => {
            let left = eval_ast(left, angle_mode)?;
            if let Some(fraction) = percent_fraction(right, angle_mode) {
                left + left * fraction?
            } else {
                left + eval_ast(right, angle_mode)?
            }
        }
        Ast::Binary(BinOp::Sub, left, right) => {
            let left = eval_ast(left, angle_mode)?;
            if let Some(fraction) = percent_fraction(right, angle_mode) {
                left - left * fraction?
            } else {
                left - eval_ast(right, angle_mode)?
            }
        }
        Ast::Binary(BinOp::Mul, left, right) => {
            eval_ast(left, angle_mode)? * eval_ast(right, angle_mode)?
        }
        Ast::Binary(BinOp::Div, left, right) => {
            let left = eval_ast(left, angle_mode)?;
            let right = eval_ast(right, angle_mode)?;
            if right == 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            left / right
        }
    };

    if value.is_finite() {
        Ok(value)
    } else {
        Err(CalcError::Overflow)
    }
}

fn eval_function(
    function: MathFunction,
    argument: f64,
    angle_mode: AngleMode,
) -> Result<f64, CalcError> {
    let result = match function {
        MathFunction::Sin => match angle_mode {
            AngleMode::Degrees => snap_trig(argument.rem_euclid(360.0).to_radians().sin()),
            AngleMode::Radians => snap_trig(argument.sin()),
        },
        MathFunction::Cos => match angle_mode {
            AngleMode::Degrees => snap_trig(argument.rem_euclid(360.0).to_radians().cos()),
            AngleMode::Radians => snap_trig(argument.cos()),
        },
        MathFunction::Tan => match angle_mode {
            AngleMode::Degrees => {
                let reduced = argument.rem_euclid(180.0);
                if (reduced - 90.0).abs() < 1e-12 {
                    return Err(CalcError::TanUndefined);
                }
                snap_trig(reduced.to_radians().tan())
            }
            AngleMode::Radians => snap_trig(argument.tan()),
        },
        MathFunction::Asin => {
            if !(-1.0..=1.0).contains(&argument) {
                return Err(CalcError::TrigDomain);
            }
            convert_angle(argument.asin(), angle_mode)
        }
        MathFunction::Acos => {
            if !(-1.0..=1.0).contains(&argument) {
                return Err(CalcError::TrigDomain);
            }
            convert_angle(argument.acos(), angle_mode)
        }
        MathFunction::Atan => convert_angle(argument.atan(), angle_mode),
        MathFunction::Sqrt => {
            if argument < 0.0 {
                return Err(CalcError::SqrtDomain);
            }
            argument.sqrt()
        }
        MathFunction::Cbrt => argument.cbrt(),
        MathFunction::Ln => {
            if argument <= 0.0 {
                return Err(CalcError::LogDomain);
            }
            argument.ln()
        }
        MathFunction::Log10 => {
            if argument <= 0.0 {
                return Err(CalcError::LogDomain);
            }
            argument.log10()
        }
        MathFunction::Abs => argument.abs(),
    };

    Ok(result)
}

fn convert_angle(radians: f64, angle_mode: AngleMode) -> f64 {
    match angle_mode {
        AngleMode::Degrees => radians.to_degrees(),
        AngleMode::Radians => radians,
    }
}

fn snap_trig(value: f64) -> f64 {
    if value.abs() < TRIG_SNAP {
        0.0
    } else if (value - 1.0).abs() < TRIG_SNAP {
        1.0
    } else if (value + 1.0).abs() < TRIG_SNAP {
        -1.0
    } else {
        value
    }
}

fn factorial(value: f64) -> Result<f64, CalcError> {
    if value < 0.0 || value.fract() != 0.0 {
        return Err(CalcError::FactorialDomain);
    }
    if value > 170.0 {
        return Err(CalcError::Overflow);
    }

    let mut result = 1.0;
    for factor in 2..=(value as u32) {
        result *= f64::from(factor);
    }
    if result.is_finite() {
        Ok(result)
    } else {
        Err(CalcError::Overflow)
    }
}

/// If `ast` is a percentage at the top level, return its signed fraction
/// (for example `10%` -> `Some(Ok(0.1))`). `None` means "not a percentage".
fn percent_fraction(ast: &Ast, angle_mode: AngleMode) -> Option<Result<f64, CalcError>> {
    match ast {
        Ast::Percent(inner) => Some(eval_ast(inner, angle_mode).map(|value| value / 100.0)),
        Ast::Group(inner) => percent_fraction(inner, angle_mode),
        Ast::Neg(inner) => {
            percent_fraction(inner, angle_mode).map(|fraction| fraction.map(|value| -value))
        }
        _ => None,
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn skip_whitespace(&mut self) {
        while self
            .chars
            .get(self.pos)
            .is_some_and(|char| char.is_whitespace())
        {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_whitespace();
        self.chars.get(self.pos).copied()
    }

    fn parse_expression(&mut self) -> Result<Ast, CalcError> {
        let mut left = self.parse_term()?;
        loop {
            match self.peek() {
                Some('+') => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    left = Ast::Binary(BinOp::Add, Box::new(left), Box::new(right));
                }
                Some('−') | Some('-') => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    left = Ast::Binary(BinOp::Sub, Box::new(left), Box::new(right));
                }
                _ => return Ok(left),
            }
        }
    }

    fn parse_term(&mut self) -> Result<Ast, CalcError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some('×') | Some('*') => BinOp::Mul,
                Some('÷') | Some('/') => BinOp::Div,
                _ => return Ok(left),
            };
            self.pos += 1;
            let right = self.parse_unary()?;
            left = Ast::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn parse_unary(&mut self) -> Result<Ast, CalcError> {
        match self.peek() {
            Some('+') => {
                self.pos += 1;
                self.parse_unary()
            }
            Some('−') | Some('-') => {
                self.pos += 1;
                Ok(Ast::Neg(Box::new(self.parse_unary()?)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Ast, CalcError> {
        let base = self.parse_postfix()?;
        if self.peek() == Some('^') {
            self.pos += 1;
            // The right side of a power may carry a unary sign and chained
            // powers are right-associative: 2^3^2 = 2^(3^2).
            let exponent = self.parse_unary()?;
            Ok(Ast::Power(Box::new(base), Box::new(exponent)))
        } else {
            Ok(base)
        }
    }

    fn parse_postfix(&mut self) -> Result<Ast, CalcError> {
        let mut value = self.parse_primary()?;
        loop {
            match self.peek() {
                Some('%') => {
                    self.pos += 1;
                    value = Ast::Percent(Box::new(value));
                }
                Some('!') => {
                    self.pos += 1;
                    value = Ast::Factorial(Box::new(value));
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_primary(&mut self) -> Result<Ast, CalcError> {
        match self.peek() {
            None => Err(CalcError::Incomplete),
            Some('(') => {
                self.pos += 1;
                let value = self.parse_expression()?;
                match self.peek() {
                    Some(')') => {
                        self.pos += 1;
                        Ok(Ast::Group(Box::new(value)))
                    }
                    None => Err(CalcError::Incomplete),
                    _ => Err(CalcError::Invalid),
                }
            }
            Some(')') => Err(CalcError::Invalid),
            Some('π') => {
                self.pos += 1;
                Ok(Ast::Number(PI))
            }
            Some('√') => {
                self.pos += 1;
                self.parse_function_call(MathFunction::Sqrt)
            }
            Some('∛') => {
                self.pos += 1;
                self.parse_function_call(MathFunction::Cbrt)
            }
            Some('³') => {
                self.pos += 1;
                if self.peek() == Some('√') {
                    self.pos += 1;
                    self.parse_function_call(MathFunction::Cbrt)
                } else {
                    Err(CalcError::Invalid)
                }
            }
            Some(char) if char.is_ascii_alphabetic() => self.parse_identifier(),
            Some(char) if char.is_ascii_digit() => self.parse_number(),
            Some(_) => Err(CalcError::Invalid),
        }
    }

    fn parse_identifier(&mut self) -> Result<Ast, CalcError> {
        let mut name = String::new();
        while let Some(char) = self.chars.get(self.pos) {
            if !char.is_ascii_alphabetic() {
                break;
            }
            name.push(char.to_ascii_lowercase());
            self.pos += 1;
        }

        match name.as_str() {
            "pi" => Ok(Ast::Number(PI)),
            "e" => Ok(Ast::Number(E)),
            _ => {
                let function = MathFunction::from_name(&name).ok_or(CalcError::Invalid)?;
                self.parse_function_call(function)
            }
        }
    }

    fn parse_function_call(&mut self, function: MathFunction) -> Result<Ast, CalcError> {
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let argument = self.parse_expression()?;
                match self.peek() {
                    Some(')') => {
                        self.pos += 1;
                        Ok(Ast::Function(function, Box::new(argument)))
                    }
                    None => Err(CalcError::Incomplete),
                    _ => Err(CalcError::Invalid),
                }
            }
            None => Err(CalcError::Incomplete),
            _ => Err(CalcError::Invalid),
        }
    }

    fn parse_number(&mut self) -> Result<Ast, CalcError> {
        self.skip_whitespace();

        let mut text = String::new();
        let mut has_digit = false;

        while self
            .chars
            .get(self.pos)
            .is_some_and(|char| char.is_ascii_digit())
        {
            let char = self.chars[self.pos];
            text.push(char);
            has_digit = true;
            self.pos += 1;
        }

        if !has_digit {
            return match self.chars.get(self.pos) {
                None => Err(CalcError::Incomplete),
                Some(_) => Err(CalcError::Invalid),
            };
        }

        if matches!(self.chars.get(self.pos), Some(',') | Some('.')) {
            self.pos += 1;
            text.push('.');
            while self
                .chars
                .get(self.pos)
                .is_some_and(|char| char.is_ascii_digit())
            {
                let char = self.chars[self.pos];
                text.push(char);
                self.pos += 1;
            }
        }

        // Optional exponent, mainly needed for results inserted back into the
        // expression (`1,5e-10`, `2e15`, ...).
        if matches!(self.chars.get(self.pos), Some('e') | Some('E')) {
            let saved = self.pos;
            let mut exponent = String::new();
            self.pos += 1;
            if matches!(self.chars.get(self.pos), Some('+') | Some('-') | Some('−')) {
                let sign = self.chars[self.pos];
                exponent.push(if sign == '+' { '+' } else { '-' });
                self.pos += 1;
            }
            let mut has_exponent_digit = false;
            while self
                .chars
                .get(self.pos)
                .is_some_and(|char| char.is_ascii_digit())
            {
                let char = self.chars[self.pos];
                exponent.push(char);
                has_exponent_digit = true;
                self.pos += 1;
            }
            if has_exponent_digit {
                text.push('e');
                text.push_str(&exponent);
            } else {
                self.pos = saved;
            }
        }

        let value: f64 = text.parse().map_err(|_| CalcError::Invalid)?;
        if value.is_finite() {
            Ok(Ast::Number(value))
        } else {
            Err(CalcError::Overflow)
        }
    }
}

fn is_operator(char: char) -> bool {
    matches!(char, '+' | '−' | '-' | '×' | '*' | '÷' | '/' | '^')
}

fn is_display_operator(char: char) -> bool {
    matches!(char, '+' | '−' | '×' | '÷' | '^')
}

fn canonical_operator(op: char) -> Option<char> {
    match op {
        '+' => Some('+'),
        '−' | '-' => Some('−'),
        '×' | '*' => Some('×'),
        '÷' | '/' => Some('÷'),
        '^' => Some('^'),
        _ => None,
    }
}

/// True when the last character closes a complete value (a number, a function
/// call or parenthesised group, a constant, or a postfix operator).
fn ends_with_value(expression: &str) -> bool {
    expression
        .chars()
        .last()
        .is_some_and(|char| char.is_ascii_digit() || matches!(char, ')' | 'π' | 'e' | '%' | '!'))
}

fn unclosed_parens(expression: &str) -> usize {
    let mut depth = 0usize;
    for char in expression.chars() {
        match char {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

/// Append the closing parentheses that an unfinished expression is missing.
fn auto_close_parens(expression: &str) -> String {
    let missing = unclosed_parens(expression);
    let mut result = String::with_capacity(expression.len() + missing);
    result.push_str(expression);
    for _ in 0..missing {
        result.push(')');
    }
    result
}

/// Locate the last numeric literal in `chars`, returning its character range.
///
/// This is used by input actions (sign, decimal point, leading zero) and is
/// intentionally forgiving: it recognizes comma/dot decimals and exponents, but
/// doesn't validate that the whole expression is well-formed.
fn last_number_span(chars: &[char]) -> Option<(usize, usize)> {
    let mut pos = 0;
    let mut last = None;

    while pos < chars.len() {
        let char = chars[pos];
        if !(char.is_ascii_digit() || char == ',' || char == '.') {
            pos += 1;
            continue;
        }

        let start = pos;
        let mut has_digit = false;

        while pos < chars.len() && chars[pos].is_ascii_digit() {
            has_digit = true;
            pos += 1;
        }
        if pos < chars.len() && (chars[pos] == ',' || chars[pos] == '.') {
            pos += 1;
            while pos < chars.len() && chars[pos].is_ascii_digit() {
                has_digit = true;
                pos += 1;
            }
        }
        if !has_digit {
            continue;
        }

        // Exponent, if present.
        let before_exponent = pos;
        if pos < chars.len() && (chars[pos] == 'e' || chars[pos] == 'E') {
            let mut lookahead = pos + 1;
            if lookahead < chars.len() && matches!(chars[lookahead], '+' | '-' | '−') {
                lookahead += 1;
            }
            let exponent_start = lookahead;
            while lookahead < chars.len() && chars[lookahead].is_ascii_digit() {
                lookahead += 1;
            }
            if lookahead > exponent_start {
                pos = lookahead;
            } else {
                pos = before_exponent;
            }
        }

        last = Some((start, pos));
    }

    last
}

fn has_operation(expression: &str) -> bool {
    expression.chars().enumerate().any(|(index, char)| {
        if index == 0 && matches!(char, '−' | '-') {
            false
        } else {
            !(char.is_ascii_digit() || matches!(char, ',' | '.'))
        }
    })
}

/// Stateful calculator input model.
///
/// It keeps the expression being typed, the last error (if any), the most
/// recent history entry, the history list, the angle unit and the memory list.
/// The GUI calls its methods in response to buttons and key presses.
#[derive(Debug, Clone, Default)]
pub struct Calculator {
    expression: String,
    error: Option<CalcError>,
    just_evaluated: bool,
    last_eval_expression: Option<String>,
    history: Vec<HistoryEntry>,
    angle_mode: AngleMode,
    memory: Vec<f64>,
}

impl Calculator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Current angle unit used by trigonometric functions.
    pub fn angle_mode(&self) -> AngleMode {
        self.angle_mode
    }

    /// Switch between degrees and radians. If the previous evaluation ended
    /// with an error, the error is cleared so the live preview can update.
    pub fn set_angle_mode(&mut self, angle_mode: AngleMode) {
        if self.angle_mode == angle_mode {
            return;
        }
        self.angle_mode = angle_mode;
        if self.error.is_some() {
            self.error = None;
        }
    }

    /// Current expression, or the result right after `=`.
    pub fn expression(&self) -> &str {
        &self.expression
    }

    /// Error produced by the last `=` press, if any.
    pub fn error(&self) -> Option<CalcError> {
        self.error
    }

    /// Completed calculations, newest first.
    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    /// True right after a successful `=`, while the result is on display.
    pub fn just_evaluated(&self) -> bool {
        self.just_evaluated
    }

    /// The expression that produced the currently displayed result.
    pub fn last_eval_expression(&self) -> Option<&str> {
        self.last_eval_expression.as_deref()
    }

    /// Live result for the expression being typed.
    ///
    /// `None` means there is nothing useful to preview (empty input, unfinished
    /// operator, a lone number, or an error that is already shown separately).
    pub fn preview(&self) -> Option<Result<String, CalcError>> {
        if self.just_evaluated || self.error.is_some() {
            return None;
        }
        if self.expression.is_empty()
            || self
                .expression
                .chars()
                .last()
                .is_some_and(|char| char == ',' || char == '(' || is_operator(char))
            || !has_operation(&self.expression)
        {
            return None;
        }

        // Let an unfinished function call still show a useful preview, for
        // example `sin(30` -> `= 0,5`. The closing parenthesis will be added
        // automatically by `=`.
        let balanced = auto_close_parens(&self.expression);
        match evaluate_with_mode(&balanced, self.angle_mode) {
            Ok(value) => Some(Ok(format_number(value))),
            Err(error) if error.is_incomplete() => None,
            Err(error) if error == CalcError::Invalid && balanced != self.expression => None,
            Err(error) => Some(Err(error)),
        }
    }

    /// Clear the current expression and error (history is preserved).
    pub fn clear(&mut self) {
        self.expression.clear();
        self.error = None;
        self.just_evaluated = false;
        self.last_eval_expression = None;
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    /// Insert one of the history results as the current expression.
    pub fn use_history(&mut self, index: usize) {
        if let Some(entry) = self.history.get(index) {
            self.expression = entry.result.clone();
            self.error = None;
            self.just_evaluated = true;
            self.last_eval_expression = None;
        }
    }

    /// Formatted most recent memory value, if the memory list is not empty.
    pub fn memory_text(&self) -> Option<String> {
        self.memory.first().copied().map(format_number)
    }

    /// Number of stored memory values.
    pub fn memory_count(&self) -> usize {
        self.memory.len()
    }

    /// All stored memory values as formatted strings, newest first.
    pub fn memory_entries(&self) -> Vec<String> {
        self.memory.iter().copied().map(format_number).collect()
    }

    /// True when the memory list contains at least one value.
    pub fn has_memory(&self) -> bool {
        !self.memory.is_empty()
    }

    /// True when MS, M+ and M− have a current value to work with.
    ///
    /// An empty expression is treated as the displayed zero; an expression
    /// with an error or an unfinished group has no usable value.
    pub fn can_use_memory(&self) -> bool {
        self.memory_operand().is_some()
    }

    /// MC: clear the whole memory list. The current expression is unchanged.
    pub fn memory_clear(&mut self) {
        self.memory.clear();
    }

    /// MS: store the current value as a new memory entry. Empty input stores zero.
    pub fn memory_store(&mut self) {
        if let Some(value) = self.memory_operand() {
            self.memory.insert(0, value);
        }
    }

    /// M+: add the current value to the most recent memory entry; with an empty
    /// memory list a new entry is created from zero.
    pub fn memory_add(&mut self) {
        if let Some(value) = self.memory_operand() {
            if let Some(latest) = self.memory.first_mut() {
                let sum = *latest + value;
                if sum.is_finite() {
                    *latest = round_significant(sum);
                }
            } else {
                self.memory.push(round_significant(value));
            }
        }
    }

    /// M−: subtract the current value from the most recent memory entry; with
    /// an empty memory list a new entry is created from zero.
    pub fn memory_subtract(&mut self) {
        if let Some(value) = self.memory_operand() {
            if let Some(latest) = self.memory.first_mut() {
                let difference = *latest - value;
                if difference.is_finite() {
                    *latest = round_significant(difference);
                }
            } else {
                self.memory.push(round_significant(-value));
            }
        }
    }

    /// MR: recall the most recent memory value into the expression.
    pub fn memory_recall(&mut self) {
        if let Some(value) = self.memory.first().copied() {
            self.recall_memory_value(value);
        }
    }

    /// Recall a specific entry from the memory list without changing the list.
    pub fn memory_recall_at(&mut self, index: usize) {
        if let Some(value) = self.memory.get(index).copied() {
            self.recall_memory_value(value);
        }
    }

    /// Remove one entry from the memory list.
    pub fn memory_remove(&mut self, index: usize) {
        if index < self.memory.len() {
            self.memory.remove(index);
        }
    }

    /// Insert a memory value into the expression.
    ///
    /// After an operator or an opening parenthesis the value is inserted as the
    /// next operand. A trailing number is replaced by the memory value; any
    /// other complete expression is replaced as a whole. An error is cleared.
    fn recall_memory_value(&mut self, value: f64) {
        let text = format_number(value);

        if self.error.is_some() {
            self.expression = text;
            self.error = None;
            self.just_evaluated = true;
            self.last_eval_expression = None;
            return;
        }

        let chars: Vec<char> = self.expression.chars().collect();
        if chars.is_empty() {
            self.expression = text;
            self.just_evaluated = true;
            self.last_eval_expression = None;
            return;
        }

        let last = chars[chars.len() - 1];
        if is_operator(last) || last == '(' {
            if self.can_insert(text.chars().count()) {
                self.expression.push_str(&text);
                self.just_evaluated = false;
                self.last_eval_expression = None;
            }
            return;
        }

        if let Some((start, end)) = last_number_span(&chars)
            && end == chars.len()
        {
            let mut replacement: String = chars[..start].iter().collect();
            replacement.push_str(&text);
            if replacement.chars().count() <= MAX_EXPRESSION_LEN {
                self.expression = replacement;
                self.last_eval_expression = None;
            }
            return;
        }

        self.expression = text;
        self.just_evaluated = true;
        self.last_eval_expression = None;
    }

    fn char_count(&self) -> usize {
        self.expression.chars().count()
    }

    fn evaluation_candidate(&self) -> String {
        let mut candidate = self.expression.clone();
        while candidate.chars().last().is_some_and(is_display_operator) {
            candidate.pop();
        }
        while candidate.ends_with(',') {
            candidate.pop();
        }
        auto_close_parens(&candidate)
    }

    /// Current value used by MS/M+/M−, rounded to display precision.
    fn memory_operand(&self) -> Option<f64> {
        if self.error.is_some() {
            return None;
        }
        if self.expression.is_empty() {
            return Some(0.0);
        }

        let candidate = self.evaluation_candidate();
        if candidate.is_empty() {
            return None;
        }
        evaluate_with_mode(&candidate, self.angle_mode)
            .ok()
            .map(round_significant)
    }

    pub fn digit(&mut self, digit: char) {
        if !digit.is_ascii_digit() {
            return;
        }
        if self.error.is_some() {
            self.clear();
        }
        if self.just_evaluated {
            self.expression.clear();
            self.last_eval_expression = None;
            self.just_evaluated = false;
        }

        // A digit after a finished non-numeric value (a percentage, a function
        // call, a constant) means multiplication, not concatenation.
        if ends_with_value(&self.expression)
            && !self
                .expression
                .chars()
                .last()
                .is_some_and(|char| char.is_ascii_digit())
        {
            if self.char_count() + 2 <= MAX_EXPRESSION_LEN {
                self.expression.push('×');
                self.expression.push(digit);
            }
            return;
        }

        if self.char_count() >= MAX_EXPRESSION_LEN {
            return;
        }

        let chars: Vec<char> = self.expression.chars().collect();
        if let Some((start, end)) = last_number_span(&chars)
            && end == chars.len()
        {
            let literal: String = chars[start..end].iter().collect();
            if literal == "0" {
                self.expression.pop();
                self.expression.push(digit);
                return;
            }
        }

        self.expression.push(digit);
    }

    pub fn decimal(&mut self) {
        if self.error.is_some() {
            self.clear();
        }
        if self.just_evaluated {
            self.expression.clear();
            self.last_eval_expression = None;
            self.just_evaluated = false;
        }

        if ends_with_value(&self.expression)
            && !self
                .expression
                .chars()
                .last()
                .is_some_and(|char| char.is_ascii_digit())
        {
            if self.char_count() + 3 <= MAX_EXPRESSION_LEN {
                self.expression.push_str("×0,");
            }
            return;
        }

        if self.expression.is_empty()
            || self
                .expression
                .chars()
                .last()
                .is_some_and(is_display_operator)
        {
            if self.char_count() + 2 <= MAX_EXPRESSION_LEN {
                self.expression.push_str("0,");
            }
            return;
        }

        if self.char_count() >= MAX_EXPRESSION_LEN {
            return;
        }

        let chars: Vec<char> = self.expression.chars().collect();
        if let Some((start, end)) = last_number_span(&chars)
            && end == chars.len()
        {
            let literal: String = chars[start..end].iter().collect();
            if literal.contains([',', '.', 'e', 'E']) {
                return;
            }
            self.expression.push(',');
        }
    }

    pub fn operator(&mut self, op: char) {
        let Some(op) = canonical_operator(op) else {
            return;
        };

        if self.error.is_some() {
            self.clear();
        }
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_eval_expression = None;
        }

        let chars: Vec<char> = self.expression.chars().collect();
        if chars.is_empty() {
            if op == '−' && self.char_count() < MAX_EXPRESSION_LEN {
                self.expression.push('−');
            }
            return;
        }

        // Replace the whole run of pending operators (`×−`, `+`, ...).
        let mut cut = chars.len();
        while cut > 0 && is_operator(chars[cut - 1]) {
            cut -= 1;
        }

        if cut == 0 {
            // The expression consists only of operator characters. Only a
            // single leading minus makes sense; keep it, or start one.
            if chars == ['−'] {
                return;
            }
            self.expression = if op == '−' {
                "−".to_owned()
            } else {
                String::new()
            };
            return;
        }

        // A trailing decimal comma is incomplete input; drop it.
        if chars[cut - 1] == ',' {
            cut -= 1;
        }

        let mut base: String = chars[..cut].iter().collect();
        if base.is_empty() {
            self.expression = if op == '−' {
                "−".to_owned()
            } else {
                String::new()
            };
            return;
        }

        if base.chars().count() < MAX_EXPRESSION_LEN {
            base.push(op);
        }
        self.expression = base;
    }

    pub fn percent(&mut self) {
        if self.error.is_some() {
            self.clear();
            return;
        }
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_eval_expression = None;
        }
        if self.char_count() >= MAX_EXPRESSION_LEN || self.expression.ends_with('%') {
            return;
        }
        if ends_with_value(&self.expression) {
            self.expression.push('%');
        }
    }

    pub fn toggle_sign(&mut self) {
        if self.error.is_some() {
            return;
        }

        if self.expression.is_empty() {
            self.expression.push('−');
            self.just_evaluated = false;
            return;
        }

        if self.just_evaluated {
            if self.expression == "0" {
                return;
            }
            if self.expression.starts_with('−') {
                self.expression.remove(0);
            } else if self.char_count() < MAX_EXPRESSION_LEN {
                self.expression.insert(0, '−');
            }
            self.last_eval_expression = None;
            return;
        }

        if self.expression == "−" {
            self.expression.clear();
            return;
        }

        let mut chars: Vec<char> = self.expression.chars().collect();

        // Find the literal that the sign button applies to (it may be followed
        // by percent signs, as in `100+10%`).
        let mut literal_end = chars.len();
        while literal_end > 0 && chars[literal_end - 1] == '%' {
            literal_end -= 1;
        }

        let Some((start, end)) = last_number_span(&chars) else {
            return;
        };
        if end != literal_end {
            return;
        }

        let mut insert_at = None;

        if start == 0 {
            insert_at = Some(0);
        } else {
            let previous = start - 1;
            match chars[previous] {
                '+' => chars[previous] = '−',
                '−' => {
                    // A minus directly after another operator is a unary sign.
                    let unary = previous == 0 || is_operator(chars[previous - 1]);
                    if unary {
                        chars.remove(previous);
                    } else {
                        chars[previous] = '+';
                    }
                }
                '×' | '÷' | '^' => insert_at = Some(start),
                _ => return,
            }
        }

        if let Some(index) = insert_at {
            if chars.len() >= MAX_EXPRESSION_LEN {
                return;
            }
            chars.insert(index, '−');
        }

        self.expression = chars.into_iter().collect();
    }

    fn reset_after_evaluation(&mut self) {
        self.just_evaluated = false;
        self.last_eval_expression = None;
    }

    fn begin_new_value(&mut self) {
        if self.error.is_some() {
            self.clear();
        }
        if self.just_evaluated {
            self.expression.clear();
            self.reset_after_evaluation();
        }
    }

    fn can_insert(&self, extra: usize) -> bool {
        self.char_count() + extra <= MAX_EXPRESSION_LEN
    }

    /// Wrap the complete expression at the end of the input in `prefix ... suffix`.
    fn wrap_value(&mut self, prefix: &str, suffix: &str) -> bool {
        if !ends_with_value(&self.expression) {
            return false;
        }

        let inner = auto_close_parens(&self.expression);
        let new_length = inner.chars().count() + prefix.chars().count() + suffix.chars().count();
        if new_length > MAX_EXPRESSION_LEN {
            return false;
        }

        self.expression = format!("{prefix}{inner}{suffix}");
        self.error = None;
        self.reset_after_evaluation();
        true
    }

    fn append_function_start(&mut self, prefix: &str) -> bool {
        let ready = self.expression.is_empty()
            || self
                .expression
                .chars()
                .last()
                .is_some_and(|char| is_operator(char) || char == '(');

        if ready && self.can_insert(prefix.chars().count()) {
            self.expression.push_str(prefix);
            self.error = None;
            self.reset_after_evaluation();
            return true;
        }
        false
    }

    /// Apply a mathematical function to the current expression.
    ///
    /// If the input already ends with a value (for example `30` or `sin(30`),
    /// the function wraps the whole expression: `sin(30)`. If the input is
    /// empty or ends with an operator, the function prefix is inserted so the
    /// user can type the argument, e.g. `2+sin(`.
    pub fn function(&mut self, function: MathFunction) {
        if self.error.is_some() {
            self.clear();
        }

        let prefix = function.prefix();
        if self.wrap_value(prefix, ")") {
            return;
        }
        let _ = self.append_function_start(prefix);
    }

    /// Square the current expression: `5` becomes `(5)^2`.
    pub fn square(&mut self) {
        if self.error.is_some() {
            self.clear();
        }
        let _ = self.wrap_value("(", ")^2");
    }

    /// Insert the binary power operator (`xʸ`).
    pub fn power(&mut self) {
        self.operator('^');
    }

    /// Apply the reciprocal to the current expression: `4` becomes `1÷(4)`.
    pub fn reciprocal(&mut self) {
        if self.error.is_some() {
            self.clear();
        }

        if !self.wrap_value("1÷(", ")") {
            let _ = self.append_function_start("1÷(");
        }
    }

    /// Apply the factorial to the current expression: `5` becomes `(5)!`.
    pub fn factorial(&mut self) {
        if self.error.is_some() {
            self.clear();
        }
        let _ = self.wrap_value("(", ")!");
    }

    /// Apply ten to the power of the current expression: `3` becomes `10^(3)`.
    pub fn ten_power(&mut self) {
        if self.error.is_some() {
            self.clear();
        }

        if !self.wrap_value("10^(", ")") {
            let _ = self.append_function_start("10^(");
        }
    }

    /// Insert an opening parenthesis, starting a new value after a result.
    pub fn open_paren(&mut self) {
        self.begin_new_value();

        if self.expression.ends_with(',') {
            return;
        }

        let insert = if ends_with_value(&self.expression) {
            "×("
        } else {
            "("
        };
        if self.can_insert(insert.chars().count()) {
            self.expression.push_str(insert);
            self.error = None;
            self.reset_after_evaluation();
        }
    }

    /// Close the innermost open parenthesis when a value precedes it.
    pub fn close_paren(&mut self) {
        if self.error.is_some() || self.just_evaluated {
            return;
        }
        if unclosed_parens(&self.expression) == 0
            || !ends_with_value(&self.expression)
            || !self.can_insert(1)
        {
            return;
        }

        self.expression.push(')');
        self.last_eval_expression = None;
    }

    /// Insert π or e, starting a new value after a result.
    pub fn constant(&mut self, constant: Constant) {
        self.begin_new_value();

        if self.expression.ends_with(',') {
            return;
        }

        let symbol = constant.symbol();
        let insert = if ends_with_value(&self.expression) {
            format!("×{symbol}")
        } else {
            symbol.to_owned()
        };
        if self.can_insert(insert.chars().count()) {
            self.expression.push_str(&insert);
            self.error = None;
            self.reset_after_evaluation();
        }
    }

    pub fn backspace(&mut self) {
        if self.error.is_some() {
            self.error = None;
            self.just_evaluated = false;
            self.last_eval_expression = None;
            self.expression.pop();
            return;
        }

        if self.expression.is_empty() {
            return;
        }
        if self.just_evaluated {
            self.clear();
            return;
        }

        self.expression.pop();
        self.last_eval_expression = None;
    }

    pub fn equals(&mut self) {
        // Pressing `=` again on an already evaluated result should not add a
        // pointless `5 = 5` entry to the history. Start an operator or a new
        // number to continue.
        if self.just_evaluated {
            return;
        }
        if self.expression.is_empty() {
            self.error = None;
            return;
        }

        // A calculator usually ignores pending operators and unfinished
        // parentheses when `=` is pressed.
        let candidate = self.evaluation_candidate();

        if candidate.is_empty() {
            return;
        }

        match evaluate_with_mode(&candidate, self.angle_mode) {
            Ok(value) => {
                let result = format_number(value);
                self.history.insert(
                    0,
                    HistoryEntry {
                        expression: candidate.clone(),
                        result: result.clone(),
                    },
                );
                self.history.truncate(MAX_HISTORY);

                self.expression = result;
                self.error = None;
                self.just_evaluated = true;
                self.last_eval_expression = Some(candidate);
            }
            Err(error) => {
                self.error = Some(error);
                self.just_evaluated = false;
                self.last_eval_expression = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Evaluate in radians, which is the conventional default in formulas.
    fn evaluate(expression: &str) -> Result<f64, CalcError> {
        evaluate_with_mode(expression, AngleMode::Radians)
    }

    fn typed(text: &str) -> Calculator {
        let mut calculator = Calculator::new();
        for char in text.chars() {
            match char {
                '0'..='9' => calculator.digit(char),
                ',' | '.' => calculator.decimal(),
                '+' | '−' | '-' | '×' | '*' | '÷' | '/' | '^' => calculator.operator(char),
                '%' => calculator.percent(),
                '(' => calculator.open_paren(),
                ')' => calculator.close_paren(),
                '!' => calculator.factorial(),
                '=' => calculator.equals(),
                '±' => calculator.toggle_sign(),
                'c' | 'C' => calculator.clear(),
                '<' => calculator.backspace(),
                _ => {}
            }
        }
        calculator
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn precedence_and_parentheses() {
        assert_eq!(evaluate("2+3×4").unwrap(), 14.0);
        assert_eq!(evaluate("(2+3)×4").unwrap(), 20.0);
        assert_eq!(evaluate("10÷2−3").unwrap(), 2.0);
        assert_eq!(evaluate("2×3+4×5").unwrap(), 26.0);
        assert_eq!(evaluate("((2+3)×(4−1))÷5").unwrap(), 3.0);
    }

    #[test]
    fn unary_minus_and_operator_aliases() {
        assert_eq!(evaluate("−5+2").unwrap(), -3.0);
        assert_eq!(evaluate("5×−3").unwrap(), -15.0);
        assert_eq!(evaluate("−(2+3)").unwrap(), -5.0);
        assert_eq!(evaluate("2*-3").unwrap(), -6.0);
        assert_eq!(evaluate("1,5+2.5").unwrap(), 4.0);
    }

    #[test]
    fn percent_semantics() {
        assert_eq!(evaluate("50%").unwrap(), 0.5);
        assert_eq!(evaluate("200×10%").unwrap(), 20.0);
        assert_eq!(evaluate("100+10%").unwrap(), 110.0);
        assert_eq!(evaluate("100−10%").unwrap(), 90.0);
        assert_eq!(evaluate("100+10%+10%").unwrap(), 121.0);
        assert_eq!(evaluate("100+−10%").unwrap(), 90.0);
        assert_eq!(evaluate("20%×50").unwrap(), 10.0);
    }

    #[test]
    fn division_by_zero_is_reported() {
        assert_eq!(evaluate("5÷0"), Err(CalcError::DivisionByZero));
        assert_eq!(evaluate("0÷(2−2)"), Err(CalcError::DivisionByZero));
        assert_eq!(evaluate("5÷0%"), Err(CalcError::DivisionByZero));
        assert_eq!(evaluate("0÷0"), Err(CalcError::DivisionByZero));
    }

    #[test]
    fn invalid_and_incomplete_expressions() {
        assert_eq!(evaluate(""), Err(CalcError::Empty));
        assert_eq!(evaluate("   "), Err(CalcError::Empty));
        assert_eq!(evaluate("5+"), Err(CalcError::Incomplete));
        assert_eq!(evaluate("(2+3"), Err(CalcError::Incomplete));
        assert_eq!(evaluate("2)"), Err(CalcError::Invalid));
        assert_eq!(evaluate("2(3)"), Err(CalcError::Invalid));
        assert_eq!(evaluate("2+×3"), Err(CalcError::Invalid));
        assert_eq!(evaluate("5,").unwrap(), 5.0);
        assert_eq!(evaluate("0,5").unwrap(), 0.5);
        assert_eq!(evaluate(",.5"), Err(CalcError::Invalid));
        assert_eq!(evaluate("1e999"), Err(CalcError::Overflow));
    }

    #[test]
    fn result_formatting() {
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(0.1 + 0.2), "0,3");
        assert_eq!(format_number(1.0 / 3.0), "0,333333333333");
        assert_eq!(format_number(2.0 / 3.0), "0,666666666667");
        assert_eq!(format_number(0.125), "0,125");
        assert_eq!(format_number(123.456), "123,456");
        assert_eq!(format_number(-42.5), "−42,5");
        assert_eq!(format_number(0.000_000_001), "0,000000001");
        assert_eq!(format_number(1e-10), "1e-10");
        assert_eq!(format_number(1.5e20), "1,5e20");
        assert_eq!(format_number(1e15), "1e15");
        assert_eq!(format_number(123_456_789_012.345_6), "123456789012");
        assert_eq!(format_number(123_456_789_012_345.0), "123456789012000");
    }

    #[test]
    fn typing_and_evaluating() {
        let mut calculator = typed("12+3×4");
        assert_eq!(calculator.expression(), "12+3×4");
        assert_eq!(calculator.preview(), Some(Ok("24".to_owned())));

        calculator.equals();
        assert_eq!(calculator.expression(), "24");
        assert!(calculator.just_evaluated());
        assert_eq!(calculator.last_eval_expression(), Some("12+3×4"));
        assert_eq!(calculator.error(), None);
        assert_eq!(
            calculator.history(),
            &[HistoryEntry {
                expression: "12+3×4".to_owned(),
                result: "24".to_owned(),
            }]
        );
        assert_eq!(calculator.preview(), None);
    }

    #[test]
    fn repeated_equals_does_not_duplicate_history() {
        let mut calculator = typed("2+3=");
        assert_eq!(calculator.history().len(), 1);

        calculator.equals();
        assert_eq!(calculator.expression(), "5");
        assert_eq!(calculator.history().len(), 1);
    }

    #[test]
    fn digit_after_result_starts_new_calculation() {
        let calculator = typed("2+2=7");
        assert_eq!(calculator.expression(), "7");
        assert!(!calculator.just_evaluated());

        let calculator = typed("2+2=.");
        assert_eq!(calculator.expression(), "0,");
        assert_eq!(calculator.history().len(), 1);
    }

    #[test]
    fn operators_replace_each_other() {
        let calculator = typed("5+");
        assert_eq!(calculator.expression(), "5+");

        let calculator = typed("5+×");
        assert_eq!(calculator.expression(), "5×");

        let calculator = typed("5×−");
        assert_eq!(calculator.expression(), "5−");

        let calculator = typed("5×−+");
        assert_eq!(calculator.expression(), "5+");

        // Unary minus after a multiplication comes from the sign button.
        let calculator = typed("5×3±");
        assert_eq!(calculator.expression(), "5×−3");

        let calculator = typed("5−");
        assert_eq!(calculator.expression(), "5−");

        let calculator = typed("−5×");
        assert_eq!(calculator.expression(), "−5×");
    }

    #[test]
    fn decimal_comma_and_leading_zero_handling() {
        assert_eq!(typed("005").expression(), "5");
        assert_eq!(typed("0").expression(), "0");
        assert_eq!(typed("0,").expression(), "0,");
        assert_eq!(typed("0,5").expression(), "0,5");
        assert_eq!(typed("5,,2").expression(), "5,2");
        assert_eq!(typed("+.").expression(), "0,");
        assert_eq!(typed("−.").expression(), "−0,");
        assert_eq!(typed("5.").expression(), "5,");
    }

    #[test]
    fn equals_ignores_pending_operators_and_commas() {
        let calculator = typed("5+=");
        assert_eq!(calculator.expression(), "5");
        assert_eq!(calculator.error(), None);

        let calculator = typed("5,");
        let mut calculator = calculator;
        calculator.equals();
        assert_eq!(calculator.expression(), "5");

        let calculator = typed("5−=");
        assert_eq!(calculator.expression(), "5");

        let calculator = typed("−=");
        assert_eq!(calculator.expression(), "−");
        assert_eq!(calculator.error(), None);
    }

    #[test]
    fn previews_are_available_only_for_finished_expressions() {
        let calculator = typed("2+");
        assert_eq!(calculator.preview(), None);

        let calculator = typed("2+3");
        assert_eq!(calculator.preview(), Some(Ok("5".to_owned())));

        let calculator = typed("2+3,");
        assert_eq!(calculator.preview(), None);

        let calculator = typed("5");
        assert_eq!(calculator.preview(), None);

        let calculator = typed("5÷0");
        assert_eq!(calculator.preview(), Some(Err(CalcError::DivisionByZero)));
        assert_eq!(calculator.error(), None);
    }

    #[test]
    fn sign_button_works_on_the_current_number() {
        assert_eq!(typed("±").expression(), "−");
        assert_eq!(typed("±5").expression(), "−5");

        assert_eq!(typed("5×3±").expression(), "5×−3");
        assert_eq!(typed("5×3±±").expression(), "5×3");
        assert_eq!(typed("5+3±").expression(), "5−3");
        assert_eq!(typed("5−3±").expression(), "5+3");
        assert_eq!(typed("−5±").expression(), "5");
        assert_eq!(typed("5+10%±").expression(), "5−10%");
        assert_eq!(typed("50%±").expression(), "−50%");

        let calculator = typed("5×3±=");
        assert_eq!(calculator.expression(), "−15");

        let calculator = typed("5+10%±=");
        assert_eq!(calculator.expression(), "4,5");
    }

    #[test]
    fn sign_button_after_result() {
        let calculator = typed("2−7=±");
        assert_eq!(calculator.expression(), "5");
        assert!(calculator.just_evaluated());

        let calculator = typed("7−2=");
        let mut calculator = calculator;
        calculator.toggle_sign();
        assert_eq!(calculator.expression(), "−5");
        assert!(calculator.just_evaluated());
        assert_eq!(calculator.last_eval_expression(), None);

        let calculator = typed("0=±");
        assert_eq!(calculator.expression(), "0");
    }

    #[test]
    fn percent_in_input_and_after_it() {
        let mut calculator = typed("100+10");
        calculator.percent();
        assert_eq!(calculator.expression(), "100+10%");
        assert_eq!(calculator.preview(), Some(Ok("110".to_owned())));
        calculator.percent();
        assert_eq!(calculator.expression(), "100+10%");

        calculator.equals();
        assert_eq!(calculator.expression(), "110");

        let mut calculator = typed("50%");
        calculator.digit('2');
        assert_eq!(calculator.expression(), "50%×2");
        assert_eq!(calculator.preview(), Some(Ok("1".to_owned())));
        calculator.percent();
        assert_eq!(calculator.expression(), "50%×2%");
    }

    #[test]
    fn percent_after_result_starts_a_new_preview() {
        let calculator = typed("50=%");
        assert_eq!(calculator.expression(), "50%");
        assert_eq!(calculator.preview(), Some(Ok("0,5".to_owned())));
        assert!(!calculator.just_evaluated());
    }

    #[test]
    fn errors_can_be_corrected_with_backspace() {
        let mut calculator = typed("5÷0=");
        assert_eq!(calculator.error(), Some(CalcError::DivisionByZero));
        assert_eq!(calculator.expression(), "5÷0");

        calculator.backspace();
        assert_eq!(calculator.error(), None);
        assert_eq!(calculator.expression(), "5÷");

        calculator.digit('2');
        assert_eq!(calculator.expression(), "5÷2");
        calculator.equals();
        assert_eq!(calculator.expression(), "2,5");
        assert_eq!(calculator.error(), None);
    }

    #[test]
    fn typing_after_an_error_starts_fresh() {
        let calculator = typed("5÷0=7");
        assert_eq!(calculator.expression(), "7");
        assert_eq!(calculator.error(), None);

        let calculator = typed("5÷0=+");
        assert_eq!(calculator.expression(), "");
        assert_eq!(calculator.error(), None);

        let calculator = typed("5÷0=±");
        assert_eq!(calculator.expression(), "5÷0");
        assert_eq!(calculator.error(), Some(CalcError::DivisionByZero));
    }

    #[test]
    fn history_is_capped_and_can_be_reused() {
        let mut calculator = Calculator::new();
        for _ in 0..(MAX_HISTORY + 5) {
            calculator.digit('1');
            calculator.equals();
        }
        assert_eq!(calculator.history().len(), MAX_HISTORY);
        assert_eq!(calculator.history()[0].result, "1");

        calculator.use_history(0);
        assert_eq!(calculator.expression(), "1");
        assert!(calculator.just_evaluated());

        calculator.clear_history();
        assert!(calculator.history().is_empty());
    }

    #[test]
    fn backspace_and_clear() {
        let calculator = typed("12+3<");
        assert_eq!(calculator.expression(), "12+");

        let calculator = typed("12+3c");
        assert_eq!(calculator.expression(), "");
        assert_eq!(calculator.preview(), None);

        let calculator = typed("2+2=<");
        assert_eq!(calculator.expression(), "");
    }

    #[test]
    fn input_length_is_limited() {
        let mut calculator = Calculator::new();
        for _ in 0..(MAX_EXPRESSION_LEN + 10) {
            calculator.digit('9');
        }
        assert_eq!(calculator.expression().chars().count(), MAX_EXPRESSION_LEN);
    }

    #[test]
    fn chaining_after_result_uses_the_result() {
        let calculator = typed("2+3=×4=");
        assert_eq!(calculator.expression(), "20");
        assert_eq!(calculator.history().len(), 2);
        assert_eq!(calculator.history()[1].expression, "2+3");
        assert_eq!(calculator.history()[0].expression, "5×4");
    }

    #[test]
    fn scientific_results_can_be_chained() {
        let calculator = typed("1÷10000000000=");
        assert_eq!(calculator.expression(), "1e-10");
        assert!(calculator.just_evaluated());

        let calculator = typed("1÷10000000000=×1=");
        assert_eq!(calculator.expression(), "1e-10");
        assert_eq!(calculator.history().len(), 2);
    }

    #[test]
    fn trigonometry_in_degrees_and_radians() {
        assert_close(
            evaluate_with_mode("sin(30)", AngleMode::Degrees).unwrap(),
            0.5,
        );
        assert_close(
            evaluate_with_mode("cos(60)", AngleMode::Degrees).unwrap(),
            0.5,
        );
        assert_close(
            evaluate_with_mode("tan(45)", AngleMode::Degrees).unwrap(),
            1.0,
        );
        assert_close(
            evaluate_with_mode("sin(−30)", AngleMode::Degrees).unwrap(),
            -0.5,
        );
        assert_eq!(
            evaluate_with_mode("sin(180)", AngleMode::Degrees).unwrap(),
            0.0
        );
        assert_eq!(
            evaluate_with_mode("cos(90)", AngleMode::Degrees).unwrap(),
            0.0
        );
        assert_close(
            evaluate_with_mode("cos(360)", AngleMode::Degrees).unwrap(),
            1.0,
        );

        assert_eq!(
            evaluate_with_mode("sin(π)", AngleMode::Radians).unwrap(),
            0.0
        );
        assert_close(
            evaluate_with_mode("sin(π÷6)", AngleMode::Radians).unwrap(),
            0.5,
        );
        assert_close(
            evaluate_with_mode("cos(π÷3)", AngleMode::Radians).unwrap(),
            0.5,
        );
        assert_close(
            evaluate_with_mode("tan(π÷4)", AngleMode::Radians).unwrap(),
            1.0,
        );
        assert_close(
            evaluate_with_mode("cos(π)", AngleMode::Radians).unwrap(),
            -1.0,
        );
    }

    #[test]
    fn inverse_trigonometry_and_domain_errors() {
        assert_close(
            evaluate_with_mode("asin(0.5)", AngleMode::Degrees).unwrap(),
            30.0,
        );
        assert_close(
            evaluate_with_mode("acos(0.5)", AngleMode::Degrees).unwrap(),
            60.0,
        );
        assert_close(
            evaluate_with_mode("atan(1)", AngleMode::Degrees).unwrap(),
            45.0,
        );
        assert_close(
            evaluate_with_mode("asin(0.5)", AngleMode::Radians).unwrap(),
            std::f64::consts::FRAC_PI_6,
        );
        assert_close(
            evaluate_with_mode("acos(0.5)", AngleMode::Radians).unwrap(),
            std::f64::consts::FRAC_PI_3,
        );
        assert_close(
            evaluate_with_mode("atan(1)", AngleMode::Radians).unwrap(),
            std::f64::consts::FRAC_PI_4,
        );

        assert_eq!(
            evaluate_with_mode("asin(2)", AngleMode::Degrees),
            Err(CalcError::TrigDomain)
        );
        assert_eq!(
            evaluate_with_mode("acos(−1,1)", AngleMode::Radians),
            Err(CalcError::TrigDomain)
        );
        assert_eq!(
            evaluate_with_mode("tan(90)", AngleMode::Degrees),
            Err(CalcError::TanUndefined)
        );
        assert_eq!(
            evaluate_with_mode("tan(270)", AngleMode::Degrees),
            Err(CalcError::TanUndefined)
        );
        assert_eq!(
            evaluate_with_mode("tan(−90)", AngleMode::Degrees),
            Err(CalcError::TanUndefined)
        );
    }

    #[test]
    fn logarithms_roots_and_domains() {
        assert_close(evaluate("log(1000)").unwrap(), 3.0);
        assert_close(evaluate("log(0,01)").unwrap(), -2.0);
        assert_close(evaluate("ln(e)").unwrap(), 1.0);
        assert_close(evaluate("ln(1)").unwrap(), 0.0);
        assert_close(evaluate("√(9)").unwrap(), 3.0);
        assert_close(evaluate("sqrt(2)").unwrap(), 2.0_f64.sqrt());
        assert_close(evaluate("∛(−8)").unwrap(), -2.0);
        assert_close(evaluate("³√(27)").unwrap(), 3.0);
        assert_close(evaluate("cbrt(27)").unwrap(), 3.0);

        assert_eq!(evaluate("sqrt(−1)"), Err(CalcError::SqrtDomain));
        assert_eq!(evaluate("log(0)"), Err(CalcError::LogDomain));
        assert_eq!(evaluate("log(−100)"), Err(CalcError::LogDomain));
        assert_eq!(evaluate("ln(−1)"), Err(CalcError::LogDomain));
    }

    #[test]
    fn powers_and_factorials_obey_precedence() {
        assert_eq!(evaluate("2^3").unwrap(), 8.0);
        assert_eq!(evaluate("4^0,5").unwrap(), 2.0);
        assert_eq!(evaluate("2^3^2").unwrap(), 512.0);
        assert_eq!(evaluate("2^−3").unwrap(), 0.125);
        assert_eq!(evaluate("2^−1^2").unwrap(), 0.5);
        assert_eq!(evaluate("−2^2").unwrap(), -4.0);
        assert_eq!(evaluate("(−2)^2").unwrap(), 4.0);
        assert_eq!(evaluate("2×3^2").unwrap(), 18.0);
        assert_eq!(evaluate("(2×3)^2").unwrap(), 36.0);
        assert_eq!(evaluate("0^−1"), Err(CalcError::DivisionByZero));
        assert_eq!(evaluate("(−8)^(1÷3)"), Err(CalcError::Domain));

        assert_eq!(evaluate("5!").unwrap(), 120.0);
        assert_eq!(evaluate("0!").unwrap(), 1.0);
        assert_eq!(evaluate("3!^2").unwrap(), 36.0);
        assert_eq!(evaluate("2^3!").unwrap(), 64.0);
        assert_eq!(evaluate("−3!").unwrap(), -6.0);
        assert_eq!(evaluate("(2+3)!").unwrap(), 120.0);
        assert_eq!(evaluate("(−1)!"), Err(CalcError::FactorialDomain));
        assert_eq!(evaluate("2,5!"), Err(CalcError::FactorialDomain));
        assert_eq!(evaluate("171!"), Err(CalcError::Overflow));
        assert_eq!(
            format_number(evaluate("170!").unwrap()),
            "7,25741561531e306"
        );
    }

    #[test]
    fn constants_and_function_parsing() {
        assert_close(evaluate("π").unwrap(), PI);
        assert_close(evaluate("e").unwrap(), E);
        assert_close(evaluate("2×π").unwrap(), 2.0 * PI);
        assert_close(evaluate("e^ln(5)").unwrap(), 5.0);
        assert_close(evaluate("2e3").unwrap(), 2000.0);
        assert_close(evaluate("2×e^3").unwrap(), 2.0 * E.powi(3));
        assert_close(
            evaluate_with_mode("SIN(30)", AngleMode::Degrees).unwrap(),
            0.5,
        );

        assert_eq!(evaluate("2π"), Err(CalcError::Invalid));
        assert_eq!(evaluate("sin"), Err(CalcError::Incomplete));
        assert_eq!(evaluate("sin 30"), Err(CalcError::Invalid));
        assert_eq!(evaluate("sin()"), Err(CalcError::Invalid));
        assert_eq!(evaluate("nope(1)"), Err(CalcError::Invalid));
        assert_eq!(evaluate("2^"), Err(CalcError::Incomplete));
    }

    #[test]
    fn function_buttons_wrap_or_open_an_expression() {
        let mut calculator = typed("30");
        calculator.function(MathFunction::Sin);
        assert_eq!(calculator.expression(), "sin(30)");
        assert_eq!(calculator.preview(), Some(Ok("0,5".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "0,5");
        assert_eq!(calculator.history()[0].expression, "sin(30)");

        // After a result, a function wraps that result immediately.
        calculator.function(MathFunction::Cos);
        assert_eq!(calculator.expression(), "cos(0,5)");
        assert!(!calculator.just_evaluated());
        assert!(calculator.preview().is_some());

        // An operator at the end means the function starts a new argument.
        let mut calculator = typed("2+");
        calculator.function(MathFunction::Sin);
        assert_eq!(calculator.expression(), "2+sin(");
        assert_eq!(calculator.preview(), None);
        calculator.digit('3');
        calculator.digit('0');
        assert_eq!(calculator.preview(), Some(Ok("2,5".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "2,5");
        assert_eq!(calculator.history()[0].expression, "2+sin(30)");

        // Unclosed groups are closed before the whole expression is wrapped.
        let mut calculator = typed("2+");
        calculator.function(MathFunction::Sin);
        calculator.digit('3');
        calculator.digit('0');
        calculator.function(MathFunction::Cos);
        assert_eq!(calculator.expression(), "cos(2+sin(30))");
    }

    #[test]
    fn engineering_buttons_apply_to_the_current_expression() {
        let mut calculator = typed("5");
        calculator.square();
        assert_eq!(calculator.expression(), "(5)^2");
        assert_eq!(calculator.preview(), Some(Ok("25".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "25");

        let mut calculator = typed("2+3");
        calculator.square();
        assert_eq!(calculator.expression(), "(2+3)^2");
        calculator.equals();
        assert_eq!(calculator.expression(), "25");

        let mut calculator = typed("27");
        calculator.function(MathFunction::Cbrt);
        assert_eq!(calculator.expression(), "³√(27)");
        assert_eq!(calculator.preview(), Some(Ok("3".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "3");

        let mut calculator = typed("4");
        calculator.reciprocal();
        assert_eq!(calculator.expression(), "1÷(4)");
        calculator.equals();
        assert_eq!(calculator.expression(), "0,25");

        let mut calculator = Calculator::new();
        calculator.reciprocal();
        assert_eq!(calculator.expression(), "1÷(");
        calculator.digit('8');
        calculator.equals();
        assert_eq!(calculator.expression(), "0,125");

        let mut calculator = typed("5");
        calculator.factorial();
        assert_eq!(calculator.expression(), "(5)!");
        calculator.equals();
        assert_eq!(calculator.expression(), "120");

        let mut calculator = typed("3");
        calculator.ten_power();
        assert_eq!(calculator.expression(), "10^(3)");
        calculator.equals();
        assert_eq!(calculator.expression(), "1000");

        let mut calculator = typed("2");
        calculator.power();
        calculator.digit('3');
        assert_eq!(calculator.expression(), "2^3");
        assert_eq!(calculator.preview(), Some(Ok("8".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "8");

        let mut calculator = typed("2+3=");
        calculator.square();
        assert_eq!(calculator.expression(), "(5)^2");
        calculator.equals();
        assert_eq!(calculator.expression(), "25");
    }

    #[test]
    fn parentheses_auto_close_and_value_boundaries() {
        let mut calculator = typed("(2+3");
        assert_eq!(calculator.expression(), "(2+3");
        assert_eq!(calculator.preview(), Some(Ok("5".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "5");
        assert_eq!(calculator.history()[0].expression, "(2+3)");

        let mut calculator = Calculator::new();
        calculator.function(MathFunction::Sin);
        assert_eq!(calculator.expression(), "sin(");
        assert_eq!(calculator.preview(), None);
        calculator.digit('3');
        calculator.digit('0');
        assert_eq!(calculator.expression(), "sin(30");
        assert_eq!(calculator.preview(), Some(Ok("0,5".to_owned())));
        calculator.close_paren();
        assert_eq!(calculator.expression(), "sin(30)");
        calculator.equals();
        assert_eq!(calculator.expression(), "0,5");

        // Closing without an open parenthesis is ignored.
        let mut calculator = typed("2");
        calculator.close_paren();
        assert_eq!(calculator.expression(), "2");

        // A digit or a decimal point after a finished call multiplies.
        let mut calculator = Calculator::new();
        calculator.function(MathFunction::Sin);
        calculator.digit('3');
        calculator.digit('0');
        calculator.close_paren();
        calculator.digit('2');
        assert_eq!(calculator.expression(), "sin(30)×2");
        assert_eq!(calculator.preview(), Some(Ok("1".to_owned())));
        calculator.clear();
        calculator.function(MathFunction::Sin);
        calculator.digit('3');
        calculator.digit('0');
        calculator.close_paren();
        calculator.decimal();
        assert_eq!(calculator.expression(), "sin(30)×0,");

        calculator.clear();
        calculator.function(MathFunction::Cos);
        calculator.digit('6');
        calculator.digit('0');
        calculator.close_paren();
        calculator.percent();
        assert_eq!(calculator.expression(), "cos(60)%");
        assert_eq!(calculator.preview(), Some(Ok("0,005".to_owned())));

        let mut calculator = typed("2");
        calculator.constant(Constant::Pi);
        assert_eq!(calculator.expression(), "2×π");
        calculator.digit('2');
        assert_eq!(calculator.expression(), "2×π×2");

        let mut calculator = typed("2+");
        calculator.constant(Constant::E);
        assert_eq!(calculator.expression(), "2+e");

        let mut calculator = typed("1+1=");
        calculator.constant(Constant::Pi);
        assert_eq!(calculator.expression(), "π");
        assert!(!calculator.just_evaluated());
    }

    #[test]
    fn angle_mode_switch_updates_the_calculator() {
        let mut calculator = Calculator::new();
        assert_eq!(calculator.angle_mode(), AngleMode::Degrees);

        calculator.function(MathFunction::Sin);
        calculator.digit('3');
        calculator.digit('0');
        assert_eq!(calculator.preview(), Some(Ok("0,5".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "0,5");

        let mut calculator = Calculator::new();
        calculator.function(MathFunction::Sin);
        calculator.constant(Constant::Pi);
        calculator.operator('÷');
        calculator.digit('2');
        calculator.set_angle_mode(AngleMode::Radians);
        assert_eq!(calculator.expression(), "sin(π÷2");
        assert_eq!(calculator.preview(), Some(Ok("1".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "1");
        assert_eq!(calculator.history()[0].expression, "sin(π÷2)");

        // Switching the mode clears an error from the previous mode.
        let mut calculator = Calculator::new();
        calculator.function(MathFunction::Tan);
        calculator.digit('9');
        calculator.digit('0');
        calculator.equals();
        assert_eq!(calculator.error(), Some(CalcError::TanUndefined));
        calculator.set_angle_mode(AngleMode::Radians);
        assert_eq!(calculator.error(), None);
        assert_eq!(calculator.expression(), "tan(90");
        assert!(calculator.preview().is_some());
    }

    #[test]
    fn engineering_buttons_recover_from_errors() {
        let mut calculator = typed("5÷0=");
        calculator.function(MathFunction::Sin);
        assert_eq!(calculator.expression(), "sin(");
        assert_eq!(calculator.error(), None);

        let mut calculator = typed("1÷0=");
        calculator.reciprocal();
        assert_eq!(calculator.expression(), "1÷(");
        assert_eq!(calculator.error(), None);

        let mut calculator = typed("1÷0=");
        calculator.square();
        assert_eq!(calculator.expression(), "");
        assert_eq!(calculator.error(), None);
    }

    #[test]
    fn negative_exponents_can_be_entered_with_the_sign_button() {
        let calculator = typed("2^3±");
        assert_eq!(calculator.expression(), "2^−3");
        assert_eq!(calculator.preview(), Some(Ok("0,125".to_owned())));

        let calculator = typed("2^3±=");
        assert_eq!(calculator.expression(), "0,125");
    }

    #[test]
    fn memory_store_and_recall() {
        let mut calculator = Calculator::new();
        assert!(!calculator.has_memory());
        assert!(calculator.can_use_memory());
        calculator.memory_store();
        assert_eq!(calculator.memory_text().as_deref(), Some("0"));

        let mut calculator = typed("12,5");
        calculator.memory_store();
        assert!(calculator.has_memory());
        assert_eq!(calculator.memory_text().as_deref(), Some("12,5"));

        calculator.clear();
        assert!(calculator.has_memory());
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "12,5");
        assert!(calculator.just_evaluated());

        let mut calculator = Calculator::new();
        calculator.digit('7');
        calculator.memory_store();
        calculator.clear();
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "7");
        assert!(calculator.just_evaluated());
    }

    #[test]
    fn memory_add_subtract_and_clear() {
        let mut calculator = Calculator::new();
        calculator.memory_add();
        assert_eq!(calculator.memory_text().as_deref(), Some("0"));

        calculator.clear();
        calculator.digit('5');
        calculator.memory_add();
        assert_eq!(calculator.memory_text().as_deref(), Some("5"));

        calculator.clear();
        calculator.digit('3');
        calculator.memory_add();
        assert_eq!(calculator.memory_text().as_deref(), Some("8"));

        calculator.clear();
        calculator.digit('2');
        calculator.memory_subtract();
        assert_eq!(calculator.memory_text().as_deref(), Some("6"));

        calculator.clear();
        calculator.digit('1');
        calculator.digit('0');
        calculator.memory_subtract();
        assert_eq!(calculator.memory_text().as_deref(), Some("−4"));

        calculator.memory_clear();
        assert!(!calculator.has_memory());
        assert_eq!(calculator.memory_text(), None);
        assert!(calculator.can_use_memory());
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "10");

        let mut calculator = Calculator::new();
        calculator.digit('8');
        calculator.memory_subtract();
        assert_eq!(calculator.memory_text().as_deref(), Some("−8"));
    }

    #[test]
    fn memory_uses_current_value_and_display_precision() {
        let mut calculator = typed("2+3");
        calculator.memory_store();
        assert_eq!(calculator.memory_text().as_deref(), Some("5"));

        let mut calculator = typed("2+");
        assert!(calculator.can_use_memory());
        calculator.memory_store();
        assert_eq!(calculator.memory_text().as_deref(), Some("2"));

        let mut calculator = typed("1÷3=");
        calculator.memory_add();
        calculator.memory_add();
        assert_eq!(calculator.memory_text().as_deref(), Some("0,666666666666"));

        calculator.clear();
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "0,666666666666");

        let mut calculator = typed("9");
        calculator.memory_store();
        calculator.set_angle_mode(AngleMode::Radians);
        assert_eq!(calculator.memory_text().as_deref(), Some("9"));
    }

    #[test]
    fn memory_recall_in_expressions() {
        let mut calculator = typed("7");
        calculator.memory_store();
        calculator.clear();

        // After an operator, MR inserts the value as the next operand.
        calculator.digit('2');
        calculator.operator('+');
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "2+7");
        assert_eq!(calculator.preview(), Some(Ok("9".to_owned())));
        calculator.equals();
        assert_eq!(calculator.expression(), "9");

        // On a result, MR replaces the result and acts like a complete value.
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "7");
        assert!(calculator.just_evaluated());
        assert_eq!(calculator.last_eval_expression(), None);

        // While editing, MR replaces the trailing number.
        calculator.clear();
        calculator.digit('2');
        calculator.operator('+');
        calculator.digit('3');
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "2+7");
        assert!(!calculator.just_evaluated());

        calculator.clear();
        calculator.digit('2');
        calculator.operator('×');
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "2×7");

        // Inside an unfinished function call the value is inserted.
        calculator.clear();
        calculator.function(MathFunction::Sin);
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "sin(7");

        // A complete non-numeric expression is replaced as a whole.
        calculator.clear();
        calculator.function(MathFunction::Sin);
        calculator.digit('3');
        calculator.digit('0');
        calculator.close_paren();
        assert_eq!(calculator.expression(), "sin(30)");
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "7");
        assert!(calculator.just_evaluated());

        // Recalling from an error clears the error.
        calculator.memory_clear();
        calculator.clear();
        calculator.digit('7');
        calculator.memory_store();
        calculator.clear();
        calculator.digit('5');
        calculator.operator('÷');
        calculator.digit('0');
        calculator.equals();
        assert!(calculator.error().is_some());
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "7");
        assert_eq!(calculator.error(), None);
        assert!(calculator.just_evaluated());
    }

    #[test]
    fn memory_buttons_know_when_they_are_available() {
        let mut calculator = Calculator::new();
        assert!(!calculator.has_memory());
        assert!(calculator.can_use_memory());
        calculator.memory_store();
        assert!(calculator.has_memory());

        calculator.clear();
        calculator.function(MathFunction::Sin);
        assert_eq!(calculator.expression(), "sin(");
        assert!(!calculator.can_use_memory());
        calculator.memory_add();
        assert_eq!(calculator.memory_text().as_deref(), Some("0"));

        let mut calculator = typed("2+");
        assert!(calculator.can_use_memory());
        calculator.memory_store();
        assert_eq!(calculator.memory_text().as_deref(), Some("2"));

        let mut calculator = typed("5÷0=");
        assert!(!calculator.can_use_memory());
        calculator.memory_store();
        assert!(!calculator.has_memory());

        let mut calculator = typed("3");
        calculator.toggle_sign();
        calculator.memory_store();
        assert_eq!(calculator.memory_text().as_deref(), Some("−3"));
        calculator.clear();
        calculator.digit('2');
        calculator.operator('+');
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "2+−3");
        calculator.equals();
        assert_eq!(calculator.expression(), "−1");
    }

    #[test]
    fn memory_list_stores_multiple_values() {
        let mut calculator = Calculator::new();
        calculator.memory_store();
        calculator.memory_store();
        assert_eq!(calculator.memory_count(), 2);
        assert_eq!(calculator.memory_entries(), vec!["0", "0"]);
        calculator.memory_clear();

        calculator.clear();
        calculator.digit('5');
        calculator.memory_store();
        calculator.clear();
        calculator.digit('7');
        calculator.memory_store();
        calculator.clear();
        calculator.digit('3');
        calculator.memory_store();
        assert_eq!(calculator.memory_count(), 3);
        assert_eq!(calculator.memory_entries(), vec!["3", "7", "5"]);
        assert_eq!(calculator.memory_text().as_deref(), Some("3"));

        // M+ and M− change only the newest entry.
        calculator.clear();
        calculator.digit('2');
        calculator.memory_add();
        assert_eq!(calculator.memory_entries(), vec!["5", "7", "5"]);
        calculator.clear();
        calculator.digit('1');
        calculator.memory_subtract();
        assert_eq!(calculator.memory_entries(), vec!["4", "7", "5"]);

        // MR uses the newest entry; removing it exposes the previous one.
        calculator.clear();
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "4");
        calculator.memory_remove(0);
        assert_eq!(calculator.memory_entries(), vec!["7", "5"]);
        calculator.clear();
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "7");

        // A specific value can be recalled without changing the list.
        calculator.clear();
        calculator.memory_recall_at(1);
        assert_eq!(calculator.expression(), "5");
        assert_eq!(calculator.memory_entries(), vec!["7", "5"]);

        calculator.memory_remove(99);
        assert_eq!(calculator.memory_count(), 2);
        calculator.memory_remove(0);
        assert_eq!(calculator.memory_entries(), vec!["5"]);

        calculator.memory_clear();
        assert!(!calculator.has_memory());
        assert_eq!(calculator.memory_text(), None);
        assert!(calculator.memory_entries().is_empty());
        calculator.memory_recall();
        assert_eq!(calculator.expression(), "5");
        calculator.memory_recall_at(0);
        assert_eq!(calculator.expression(), "5");
    }
}
