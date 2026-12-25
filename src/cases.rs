use crate::interpreter::Value;
use crate::runner::ParserKind;

/// 解析成功、可以正常求值的用例
pub struct OkCase {
    pub input: &'static str,
    pub expected: Value,
    /// 该用例需要运行的 parser；共享用例同时跑两种，专属用例只跑其一
    pub parsers: &'static [ParserKind],
}

/// 应抛出 RuntimeException 的错误用例
pub struct ErrorCase {
    pub input: &'static str,
    /// panic 信息中必须包含的子串
    pub expected_msg: &'static str,
    pub parser: ParserKind,
}

const BOTH: &[ParserKind] = &[ParserKind::Pratt, ParserKind::Rd];
const RD_ONLY: &[ParserKind] = &[ParserKind::Rd];

/// 两种 parser 都能解析的用例
pub fn common_cases() -> Vec<OkCase> {
    [
        ("(1.5+2.5)+3.0", Value::Number(7.0)), // 原有示例 → 7
        ("1+2*3", Value::Number(7.0)),         // 乘除优先于加减 → 7
        ("(1+2)*3", Value::Number(9.0)),       // 括号改变优先级 → 9
        ("10-4-3", Value::Number(3.0)),        // 左结合 → 3
        ("2*(3+4)/7", Value::Number(2.0)),     // 混合嵌套 → 2
    ]
    .into_iter()
    .map(|(input, expected)| OkCase {
        input,
        expected,
        parsers: BOTH,
    })
    .collect()
}

/// 一元负号、布尔、字符串、比较/相等运算用例：只有递归下降 parser 支持
pub fn rd_only_cases() -> Vec<OkCase> {
    [
        ("-1.5", Value::Number(-1.5)),
        ("--5", Value::Number(5.0)), // 双重一元负号
        ("2*-(3+4)", Value::Number(-14.0)),
        ("2*-3", Value::Number(-6.0)),
        ("1--1", Value::Number(2.0)), // 二元减号后紧跟一元负号
        ("true", Value::Boolean(true)),
        ("false", Value::Boolean(false)),
        ("\"hello\"", Value::Str("hello".to_string())),
        ("\"value: \" + 42", Value::Str("value: 42".to_string())),
        ("\"1\" + 2 * 3", Value::Str("16".to_string())), // * 优先级更高
        ("\"x\" + true", Value::Str("xtrue".to_string())),
        ("1.5 + \"!\"", Value::Str("1.5!".to_string())),
        // 比较运算
        ("1 < 2", Value::Boolean(true)),
        ("1 > 2", Value::Boolean(false)),
        ("1 + 1 == 2", Value::Boolean(true)), // 加减优先级高于相等
        ("10 <= 10", Value::Boolean(true)),
        ("10 >= 11", Value::Boolean(false)),
        ("\"abc\" < \"abd\"", Value::Boolean(true)), // 字符串字典序
        ("\"abc\" >= \"abc\"", Value::Boolean(true)),
        // 相等运算
        ("1 != 1", Value::Boolean(false)),
        ("true == false", Value::Boolean(false)),
        ("\"a\" == \"a\"", Value::Boolean(true)),
        ("1 == \"1\"", Value::Boolean(false)), // 不同类型不相等
        ("1 != \"1\"", Value::Boolean(true)),
    ]
    .into_iter()
    .map(|(input, expected)| OkCase {
        input,
        expected,
        parsers: RD_ONLY,
    })
    .collect()
}

/// 非法类型组合：应抛出 RuntimeException
pub fn error_cases() -> Vec<ErrorCase> {
    [
        ("\"a\"-1", "左操作数必须是数字"),  // 无空格时 `-` 也不能折叠成负数
        ("true + 1", "左操作数必须是数字"), // 布尔不能参与加法（两侧都不是字符串）
        ("2 * false", "右操作数必须是数字"), // 布尔不能参与乘法
        ("-true", "一元操作符"),            // 一元负号不能作用于布尔
        ("1 / (2 - 2)", "除数不能为零"),    // 除零
        ("1 < true", "比较操作符"),         // 比较运算符两侧类型不一致
        ("\"a\" >= 1", "比较操作符"),       // 字符串不能与数字比较大小
    ]
    .into_iter()
    .map(|(input, expected_msg)| ErrorCase {
        input,
        expected_msg,
        parser: ParserKind::Rd,
    })
    .collect()
}
