use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::cases::{ErrorCase, OkCase, common_cases, error_cases, rd_only_cases};
use crate::expr::Expression;
use crate::interpreter::{Interpreter, Value};
use crate::lexer::{Token, tokenization};
use crate::parser::{PrattParser, RecursiveDescentParser};

/// 运行配置：控制是否打印 token 流、AST、解释结果
pub struct RunConfig {
    pub show_tokens: bool,
    pub show_ast: bool,
    pub show_result: bool,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            show_tokens: false,
            show_ast: false,
            show_result: true,
        }
    }
}

impl RunConfig {
    /// 从命令行参数解析配置：
    /// * 不传任何参数时默认只打印结果
    /// * 显式传入 `--tokens` / `--ast` / `--result` 后，打印项完全由这些开关决定
    /// * `--all` 同时打开三项
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let args: Vec<String> = args.collect();
        if args.is_empty() {
            return Self::default();
        }

        let mut config = Self {
            show_tokens: false,
            show_ast: false,
            show_result: false,
        };

        for arg in args {
            match arg.as_str() {
                "--tokens" => config.show_tokens = true,
                "--ast" => config.show_ast = true,
                "--result" => config.show_result = true,
                "--all" => {
                    config.show_tokens = true;
                    config.show_ast = true;
                    config.show_result = true;
                }
                other => eprintln!("忽略未知参数：{}", other),
            }
        }

        config
    }
}

/// 可选的 parser 实现
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserKind {
    Pratt,
    Rd,
}

impl ParserKind {
    pub fn name(self) -> &'static str {
        match self {
            ParserKind::Pratt => "Pratt",
            ParserKind::Rd => "RD",
        }
    }

    pub fn parse(self, tokens: Vec<Token>) -> Expression {
        match self {
            ParserKind::Pratt => PrattParser::new(tokens).parse(),
            ParserKind::Rd => RecursiveDescentParser::new(tokens).parse(),
        }
    }
}

/// 用例执行结果统计
#[derive(Default)]
pub struct Summary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    failures: Vec<String>,
}

impl Summary {
    fn record_pass(&mut self) {
        self.total += 1;
        self.passed += 1;
    }

    fn record_fail(&mut self, description: String) {
        self.total += 1;
        self.failed += 1;
        self.failures.push(description);
    }

    pub fn report(&self) {
        println!("=== 汇总 ===");
        println!(
            "总计：{}，通过：{}，失败：{}",
            self.total, self.passed, self.failed
        );
        if !self.failures.is_empty() {
            println!("失败用例：");
            for failure in &self.failures {
                println!("  - {}", failure);
            }
        }
    }
}

/// 执行全部用例套件并返回统计结果
pub fn run_all(config: &RunConfig) -> Summary {
    let interpreter = Interpreter::new();
    let mut summary = Summary::default();

    println!("=== 公共用例（Pratt + 递归下降）===");
    for case in common_cases() {
        run_ok_case(&case, &interpreter, config, &mut summary);
    }

    println!("=== 递归下降专属用例（Pratt 不支持）===");
    for case in rd_only_cases() {
        run_ok_case(&case, &interpreter, config, &mut summary);
    }

    run_error_suite(&interpreter, config, &mut summary);

    summary
}

fn print_tokens(tokens: &[Token]) {
    let rendered: Vec<String> = tokens.iter().map(|t| format!("{:?}", t.kind)).collect();
    println!("  Token 流：{}", rendered.join(" "));
}

fn print_ast(parser: ParserKind, expr: &Expression) {
    println!("  {} AST：{:#?}", parser.name(), expr);
}

/// 执行一个正常用例：tokenize → parse → interpret → 断言
fn run_ok_case(
    case: &OkCase,
    interpreter: &Interpreter,
    config: &RunConfig,
    summary: &mut Summary,
) {
    println!("输入表达式：{}", case.input);

    let tokens = tokenization(case.input);
    if config.show_tokens {
        print_tokens(&tokens);
    }

    let mut values: Vec<(ParserKind, Value)> = Vec::new();
    let mut ok = true;

    for &parser in case.parsers {
        let expr = parser.parse(tokens.clone());
        if config.show_ast {
            print_ast(parser, &expr);
        }

        let value = interpreter.interpret(&expr);
        if config.show_result {
            println!("  {} 结果：{}", parser.name(), value);
        }

        if value != case.expected {
            ok = false;
            println!(
                "  ✗ {} 结果不符合预期：期望 {:?}，实际 {:?}",
                parser.name(),
                case.expected,
                value
            );
        }

        values.push((parser, value));
    }

    // 多个 parser 共同解析时，额外校验彼此结果一致
    if ok && values.len() > 1 {
        let (first_parser, first_value) = &values[0];
        for (parser, value) in values.iter().skip(1) {
            if value != first_value {
                ok = false;
                println!(
                    "  ✗ {} 与 {} 结果不一致：{:?} vs {:?}",
                    first_parser.name(),
                    parser.name(),
                    first_value,
                    value
                );
            }
        }
    }

    if ok {
        if values.len() > 1 {
            println!("  ✓ 结果一致");
        } else {
            println!("  ✓ 符合预期");
        }
        summary.record_pass();
    } else {
        summary.record_fail(format!("{}（{:?}）", case.input, case.expected));
    }

    println!();
}

/// 执行错误用例：必须 panic 且错误信息匹配预期子串
fn run_error_suite(interpreter: &Interpreter, config: &RunConfig, summary: &mut Summary) {
    println!("=== 错误用例（应抛出 RuntimeException）===");

    // 静默 panic hook，让 catch_unwind 的演示输出保持干净；结束后恢复
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));

    for case in error_cases() {
        run_error_case(&case, interpreter, config, summary);
    }

    std::panic::set_hook(previous_hook);
}

fn run_error_case(
    case: &ErrorCase,
    interpreter: &Interpreter,
    config: &RunConfig,
    summary: &mut Summary,
) {
    println!("输入表达式：{}", case.input);

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let tokens = tokenization(case.input);
        if config.show_tokens {
            print_tokens(&tokens);
        }

        let expr = case.parser.parse(tokens);
        if config.show_ast {
            print_ast(case.parser, &expr);
        }

        interpreter.interpret(&expr)
    }));

    match outcome {
        Ok(value) => {
            println!(
                "  ✗ 意外成功：{}（期望错误包含“{}”）",
                value, case.expected_msg
            );
            summary.record_fail(format!(
                "{}（应抛出错误却成功返回 {:?}）",
                case.input, value
            ));
        }
        Err(payload) => {
            let msg = panic_message(payload);
            if msg.contains(case.expected_msg) {
                println!("  ✓ {}", msg);
                summary.record_pass();
            } else {
                println!(
                    "  ✗ 错误信息不符合预期：期望包含“{}”，实际为“{}”",
                    case.expected_msg, msg
                );
                summary.record_fail(format!("{}（错误信息不匹配，实际为“{}”）", case.input, msg));
            }
        }
    }

    println!();
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "未知错误".to_string())
}
