//! PP-FormulaNet-S 配套 LaTeX 归一化规则的唯一 Rust 实现。
//!
//! 本模块属于 drafftink 产品线统一契约 crate，供错题本、题库、笔记等产品共享。
//! 语义基准是 WSL `mistaka_dataset/tools/latex_norm.py` v3 稳定版；
//! 纯函数、零 IO，正则用 once_cell 预编译，避免每次调用重新编译。

use once_cell::sync::Lazy;
use regex::Regex;

static SPACE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+").expect("SPACE_RE"));
static FONT_CMD_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\\(boldsymbol|mathrm|bm|bold)\{([^}]*)\}").expect("FONT_CMD_RE"));
static SUB_SINGLE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"_\{([a-zA-Z0-9])\}").expect("SUB_SINGLE_RE"));
static SUP_SINGLE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\^\{([a-zA-Z0-9])\}").expect("SUP_SINGLE_RE"));
// 把 Python 里对 6 个函数的循环合并为一个预编译正则，输出完全一致。
static FUNCTION_SINGLE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\\(log|ln|sin|cos|tan|lim)\{([a-zA-Z0-9])\}").expect("FUNCTION_SINGLE_RE")
});
static FRAC_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\\([dt]?)frac\b").expect("FRAC_RE"));
static LEFT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\\left([({\[])").expect("LEFT_RE"));
static RIGHT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\\right([)}\]])").expect("RIGHT_RE"));
static DOTS_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\\(cdots|ldots)\b").expect("DOTS_RE"));
static EMPTY_BRACES_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\{\}").expect("EMPTY_BRACES_RE"));
static TRAILING_PUNCT_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[;,]+$").expect("TRAILING_PUNCT_RE"));
static TRAILING_DOT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\.$").expect("TRAILING_DOT_RE"));

/// 迭代去除最外层包裹花括号，最多 5 层；仅在整串被一对 {} 包裹时生效。
pub fn strip_outer_braces(s: &str) -> String {
    let mut result = s.to_string();
    for _ in 0..5 {
        let chars: Vec<char> = result.chars().collect();
        if chars.len() < 2 || chars[0] != '{' || chars[chars.len() - 1] != '}' {
            break;
        }
        let mut depth = 0i32;
        let mut matched = true;
        for (i, &ch) in chars.iter().enumerate() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 && i < chars.len() - 1 {
                    matched = false;
                    break;
                }
            }
        }
        if matched && depth == 0 {
            result = chars[1..chars.len() - 1].iter().collect();
        } else {
            break;
        }
    }
    result
}

/// Python `latex_norm.norm_latex` 的 Rust 等价实现（v3 稳定版）。
pub fn norm_latex(latex: &str) -> String {
    if latex.is_empty() {
        return String::new();
    }

    let mut s = SPACE_RE.replace_all(latex, "").to_string();
    s = FONT_CMD_RE.replace_all(&s, r"\mathbf{$2}").to_string();
    s = strip_outer_braces(&s);
    s = SUB_SINGLE_RE.replace_all(&s, "_$1").to_string();
    s = SUP_SINGLE_RE.replace_all(&s, "^$1").to_string();
    s = FUNCTION_SINGLE_RE.replace_all(&s, r"\$1$2").to_string();
    s = FRAC_RE.replace_all(&s, r"\frac").to_string();
    s = LEFT_RE.replace_all(&s, "$1").to_string();
    s = RIGHT_RE.replace_all(&s, "$1").to_string();
    s = DOTS_RE.replace_all(&s, r"\dots").to_string();
    s = EMPTY_BRACES_RE.replace_all(&s, "").to_string();
    s = TRAILING_PUNCT_RE.replace_all(&s, "").to_string();
    s = TRAILING_DOT_RE.replace_all(&s, "").to_string();
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_frac() {
        assert_eq!(norm_latex(r"\frac{ 1 }{ 2 }"), r"\frac{1}{2}");
    }

    #[test]
    fn font_cmd() {
        assert_eq!(norm_latex(r"\mathrm{e}^{i\pi}"), r"\mathbf{e}^{i\pi}");
    }

    #[test]
    fn outer_braces() {
        assert_eq!(norm_latex(r"{\frac{a}{b}}"), r"\frac{a}{b}");
    }

    #[test]
    fn left_right() {
        assert_eq!(norm_latex(r"\left(\frac{1}{2}\right)"), r"(\frac{1}{2})");
    }

    #[test]
    fn sub_sup() {
        assert_eq!(norm_latex(r"a_{ 1 } + b^{ 2 }"), r"a_1+b^2");
    }

    #[test]
    fn dfrac() {
        assert_eq!(norm_latex(r"\dfrac{1}{2}"), r"\frac{1}{2}");
    }

    #[test]
    fn empty() {
        assert_eq!(norm_latex(""), "");
        assert_eq!(norm_latex("   "), "");
    }

    #[test]
    fn font_cmd_variants() {
        assert_eq!(
            norm_latex(r"\boldsymbol{x} + \bm{y}"),
            r"\mathbf{x}+\mathbf{y}"
        );
    }

    #[test]
    fn integral_and_functions() {
        assert_eq!(norm_latex(r"\int_{0}^{1} x^2 dx"), r"\int_0^1x^2dx");
        assert_eq!(norm_latex(r"\log{2}+\ln{3}"), r"\log2+\ln3");
    }

    #[test]
    fn dots_tfrac_and_trailing_punct() {
        assert_eq!(norm_latex(r"\cdots;"), r"\dots");
        assert_eq!(norm_latex(r"\ldots,"), r"\dots");
        assert_eq!(norm_latex(r"\tfrac{1}{2}."), r"\frac{1}{2}");
    }

    /// Python 原版自测样例 + 扩展样例的逐条对齐。
    #[test]
    fn consistency_with_python_baseline() {
        let cases = [
            (r"\frac{ 1 }{ 2 }", r"\frac{1}{2}"),
            (r"\mathrm{e}^{i\pi}", r"\mathbf{e}^{i\pi}"),
            (r"{\frac{a}{b}}", r"\frac{a}{b}"),
            (r"\left(\frac{1}{2}\right)", r"(\frac{1}{2})"),
            (r"a_{ 1 } + b^{ 2 }", r"a_1+b^2"),
            (r"\dfrac{1}{2}", r"\frac{1}{2}"),
            (r"", r""),
            (r"\boldsymbol{x} + \bm{y}", r"\mathbf{x}+\mathbf{y}"),
            (r"\int_{0}^{1} x^2 dx", r"\int_0^1x^2dx"),
            (r"\log{2}+\ln{3}", r"\log2+\ln3"),
        ];
        for (input, expected) in cases {
            assert_eq!(norm_latex(input), expected, "input: {input}");
        }
    }
}
