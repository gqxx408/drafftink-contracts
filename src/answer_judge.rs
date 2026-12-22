//! 答案归一化与客观判分：纯函数、零 IO，供错题本与题库共用。
//!
//! 判定只给"建议"，不替代用户自评。调用方应保存 `source`，便于后续统计自评与客观判定的偏差。

use serde::{Deserialize, Serialize};

use crate::latex_norm::norm_latex;

/// 判分方式。Auto 会先尝试数值/LaTeX，再退回文本。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnswerKind {
    Auto,
    Numeric,
    Latex,
    Text,
}

/// 判分来源：用户自评、客观判定、用户覆盖客观判定。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GradeSource {
    SelfGrade,
    Objective,
    Overridden,
}

impl Default for GradeSource {
    fn default() -> Self {
        Self::SelfGrade
    }
}

impl GradeSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SelfGrade => "self",
            Self::Objective => "objective",
            Self::Overridden => "overridden",
        }
    }
}

impl std::str::FromStr for GradeSource {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "self" => Ok(Self::SelfGrade),
            "objective" => Ok(Self::Objective),
            "overridden" => Ok(Self::Overridden),
            other => Err(format!("无法识别判分来源: {other}")),
        }
    }
}

/// 客观判分结果。confidence 表示归一化后的匹配把握，不是学习概率。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnswerVerdict {
    pub correct: bool,
    pub confidence: f32,
    pub reason: String,
    pub kind: AnswerKind,
    pub normalized_expected: String,
    pub normalized_actual: String,
}

fn fullwidth_to_ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{3000}' => ' ',
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .collect()
}

fn normalize_common(s: &str) -> String {
    let ascii = fullwidth_to_ascii(s);
    ascii
        .replace('，', ",")
        .replace('。', ".")
        .replace('；', ";")
        .replace('：', ":")
        .replace('（', "(")
        .replace('）', ")")
        .replace('【', "[")
        .replace('】', "]")
        .replace(['“', '”'], "\"")
        .replace(['‘', '’'], "'")
        .replace('\u{00A0}', " ")
}

fn normalize_text(s: &str) -> String {
    let normalized = normalize_common(s)
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .map(|c| {
            if c.is_ascii() {
                c.to_ascii_lowercase()
            } else {
                c
            }
        })
        .collect::<String>();
    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_math_wrapper(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('$') && t.ends_with('$') {
        return t[1..t.len() - 1].trim();
    }
    if t.len() >= 4 && t.starts_with("\\(") && t.ends_with("\\)") {
        return t[2..t.len() - 2].trim();
    }
    if t.len() >= 4 && t.starts_with("\\[") && t.ends_with("\\]") {
        return t[2..t.len() - 2].trim();
    }
    t
}

/// 把 LaTeX 分数/π 转成可解析的数值提示；不做完整符号计算。
fn latex_numeric_hint(s: &str) -> String {
    let mut out = norm_latex(strip_math_wrapper(s));
    out = out
        .replace("\\dfrac", "\\frac")
        .replace("\\tfrac", "\\frac")
        .replace("\\left", "")
        .replace("\\right", "")
        .replace("\\pi", "pi")
        .replace('π', "pi");
    while let Some(start) = out.find("\\frac{") {
        let num_start = start + 6;
        let Some(num_end_rel) = out[num_start..].find('}') else {
            break;
        };
        let num_end = num_start + num_end_rel;
        let den_start = num_end + 1;
        if !out[den_start..].starts_with('{') {
            break;
        }
        let den_content_start = den_start + 1;
        let Some(den_end_rel) = out[den_content_start..].find('}') else {
            break;
        };
        let den_end = den_content_start + den_end_rel;
        let num = out[num_start..num_end].to_string();
        let den = out[den_content_start..den_end].to_string();
        out.replace_range(start..=den_end, &format!("{num}/{den}"));
    }
    out
}

fn parse_number_token(token: &str) -> Option<f64> {
    let t = token.trim().to_ascii_lowercase();
    if t.is_empty() {
        return None;
    }
    if t == "pi" {
        return Some(std::f64::consts::PI);
    }
    if let Some(coef) = t.strip_suffix("pi") {
        if coef.is_empty() {
            return Some(std::f64::consts::PI);
        }
        return coef.parse::<f64>().ok().map(|v| v * std::f64::consts::PI);
    }
    t.parse::<f64>().ok()
}

fn split_numeric_unit(s: &str) -> Option<(f64, String)> {
    let normalized = normalize_common(s).to_ascii_lowercase();
    let cleaned = normalized
        .trim()
        .trim_start_matches("answer:")
        .trim_start_matches("答:")
        .trim_start_matches("答案:")
        .trim();
    let cleaned = cleaned
        .trim_start_matches("x=")
        .trim_start_matches("y=")
        .trim_start_matches("x =")
        .trim_start_matches("y =")
        .trim();
    let mut compact: String = cleaned
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();

    if compact.is_empty() {
        return None;
    }

    let mut unit = String::new();

    let value = if compact.ends_with('%') {
        compact.pop();
        parse_number_token(&compact).map(|v| v / 100.0)?
    } else if let Some((left, right)) = compact.split_once('/') {
        let l = parse_number_token(left)?;
        let r = parse_number_token(right)?;
        if r == 0.0 {
            return None;
        }
        l / r
    } else {
        let chars: Vec<char> = compact.chars().collect();
        let mut split = chars.len();
        for (i, c) in chars.iter().enumerate() {
            if !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'p' | 'i')) {
                split = i;
                break;
            }
        }
        let number_part: String = chars[..split].iter().collect();
        unit = chars[split..].iter().collect();
        parse_number_token(&number_part)?
    };
    let unit = match unit.as_str() {
        "厘米" | "cm" => "cm".to_string(),
        "米" | "m" => "m".to_string(),
        "毫米" | "mm" => "mm".to_string(),
        "千克" | "kg" => "kg".to_string(),
        "克" | "g" => "g".to_string(),
        "秒" | "s" => "s".to_string(),
        "" => String::new(),
        other => other.to_string(),
    };
    Some((value, unit))
}

fn numeric_equal(a: &str, b: &str) -> Option<bool> {
    let (av, au) = split_numeric_unit(a)?;
    let (bv, bu) = split_numeric_unit(b)?;
    if au != bu {
        return Some(false);
    }
    let tol = 1e-6 * av.abs().max(bv.abs()).max(1.0);
    Some((av - bv).abs() <= tol)
}

fn looks_like_latex(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('$')
        || t.starts_with("\\(")
        || t.starts_with("\\[")
        || t.contains("\\frac")
        || t.contains("\\dfrac")
        || t.contains("\\tfrac")
        || t.contains("\\sqrt")
        || t.contains('^')
        || t.contains('_')
        || t.contains('\\')
}

pub fn infer_answer_kind(expected: &str, actual: &str) -> AnswerKind {
    if looks_like_latex(expected) || looks_like_latex(actual) {
        return AnswerKind::Latex;
    }
    if numeric_equal(expected, actual).is_some() {
        return AnswerKind::Numeric;
    }
    AnswerKind::Text
}

fn verdict(
    correct: bool,
    confidence: f32,
    reason: &str,
    kind: AnswerKind,
    expected: String,
    actual: String,
) -> AnswerVerdict {
    AnswerVerdict {
        correct,
        confidence,
        reason: reason.to_string(),
        kind,
        normalized_expected: expected,
        normalized_actual: actual,
    }
}

pub fn judge_answer(expected: &str, actual: &str, kind: AnswerKind) -> AnswerVerdict {
    let kind = if kind == AnswerKind::Auto {
        infer_answer_kind(expected, actual)
    } else {
        kind
    };

    match kind {
        AnswerKind::Numeric => {
            if let Some(equal) = numeric_equal(expected, actual) {
                let (ev, eu) = split_numeric_unit(expected).expect("numeric_equal implies parse");
                let (av, au) = split_numeric_unit(actual).expect("numeric_equal implies parse");
                verdict(
                    equal,
                    if equal { 1.0 } else { 0.0 },
                    if equal {
                        "数值等价"
                    } else {
                        "数值不等"
                    },
                    kind,
                    format!("{ev}{eu}"),
                    format!("{av}{au}"),
                )
            } else {
                judge_answer(expected, actual, AnswerKind::Text)
            }
        }
        AnswerKind::Latex => {
            let e = norm_latex(strip_math_wrapper(expected));
            let a = norm_latex(strip_math_wrapper(actual));
            if e == a && !e.is_empty() {
                return verdict(true, 1.0, "LaTeX 归一化后一致", kind, e, a);
            }
            if let Some(equal) =
                numeric_equal(&latex_numeric_hint(expected), &latex_numeric_hint(actual))
            {
                return verdict(
                    equal,
                    if equal { 0.95 } else { 0.0 },
                    if equal {
                        "LaTeX 数值等价"
                    } else {
                        "LaTeX 数值不等"
                    },
                    kind,
                    latex_numeric_hint(expected),
                    latex_numeric_hint(actual),
                );
            }
            verdict(false, 0.0, "LaTeX 归一化后不一致", kind, e, a)
        }
        AnswerKind::Text => {
            let e = normalize_text(expected);
            let a = normalize_text(actual);
            let equal = !e.is_empty() && e == a;
            verdict(
                equal,
                if equal { 1.0 } else { 0.0 },
                if equal {
                    "文本归一化后一致"
                } else {
                    "文本不一致"
                },
                kind,
                e,
                a,
            )
        }
        AnswerKind::Auto => unreachable!("Auto 已在函数入口解析"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_fraction_decimal_equal() {
        let v = judge_answer("1/2", "0.5", AnswerKind::Auto);
        assert!(v.correct);
        assert_eq!(v.kind, AnswerKind::Numeric);
    }

    #[test]
    fn numeric_units_and_percent() {
        assert!(judge_answer("5cm", "5 cm", AnswerKind::Auto).correct);
        assert!(judge_answer("50%", "0.5", AnswerKind::Auto).correct);
        assert!(!judge_answer("5cm", "5m", AnswerKind::Auto).correct);
    }

    #[test]
    fn latex_normalization_equal() {
        let v = judge_answer(r"\dfrac{1}{2}", r"\frac{ 1 }{ 2 }", AnswerKind::Auto);
        assert!(v.correct);
        assert_eq!(v.kind, AnswerKind::Latex);
    }

    #[test]
    fn latex_numeric_equivalent() {
        assert!(judge_answer(r"\frac{1}{2}", "0.5", AnswerKind::Auto).correct);
    }

    #[test]
    fn text_punctuation_and_case() {
        assert!(judge_answer("Hello， 世界。", "hello 世界", AnswerKind::Auto).correct);
        assert!(!judge_answer("甲", "乙", AnswerKind::Auto).correct);
    }

    #[test]
    fn empty_actual_is_wrong() {
        let v = judge_answer("42", "", AnswerKind::Auto);
        assert!(!v.correct);
    }
}
