//! 作业 → 阅卷 → 结果回传的标准交换契约（P3 主链第二、三段）。
//!
//! 替代人工维护的 xlsx 模板导入：homework 按 [`HomeworkPackage`] 出包（含题目引用、
//! 名册与学生作答），quickmark 收包阅卷后按 [`ExchangeResultPackage`] 回传结果。
//! 逐题正确率等统计经 `grade.updated` 事件按引用（`record_id = package_id`）回流题库质量分。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{ContractError, ContractResult};
use crate::events::SCHEMA_VERSION;

/// 题目类型：跨产品中性枚举，允许各端保留自己的题型表示，只在边界映射。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeQuestionKind {
    Single,
    Multi,
    Judge,
    Blank,
    Calc,
    Reading,
}

impl ExchangeQuestionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Multi => "multi",
            Self::Judge => "judge",
            Self::Blank => "blank",
            Self::Calc => "calc",
            Self::Reading => "reading",
        }
    }

    /// 兼容 homework 自有 `QType` 字符串（"single"/"multi"/"blank"/"calc"/"reading"/"judge"）。
    pub fn from_qtype_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "single" => Self::Single,
            "multi" => Self::Multi,
            "judge" => Self::Judge,
            "blank" => Self::Blank,
            "reading" => Self::Reading,
            _ => Self::Calc,
        }
    }

    /// quickmark 阅卷通道：`objective` 走选择题判分，其余走主观题给分。
    pub fn is_objective(self) -> bool {
        matches!(self, Self::Single | Self::Multi | Self::Judge)
    }

    pub fn channel(self) -> &'static str {
        if self.is_objective() {
            "objective"
        } else {
            "subjective"
        }
    }
}

/// 学生名册项（`student_no` 即各产品内部学生标识，供对账回写）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeStudent {
    pub student_no: String,
    pub name: String,
    pub class_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeQuestion {
    /// 卷面题号（1 起，包内唯一）。
    pub question_no: u32,
    /// examgen 题库稳定 ID（P2 引用）；无引用为 None，质量分只回写有引用的题。
    pub item_id: Option<String>,
    pub kind: ExchangeQuestionKind,
    pub stem: String,
    #[serde(default)]
    pub options: Vec<String>,
    /// 标准答案（客观题判分依据）。
    pub answer: String,
    pub full_score: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeAnswer {
    pub question_no: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// 主观题已给分时可预填分数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeResponse {
    pub student_no: String,
    pub answers: Vec<ExchangeAnswer>,
}

/// P2 试卷引用（可选）：标定本作业出自 examgen 哪张试卷的哪个 commit。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangePaperRef {
    pub paper_id: String,
    pub commit: String,
    pub sid: String,
}

/// 作业 → 阅卷交换包。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeworkPackage {
    pub schema_version: u32,
    /// 全局唯一且作幂等键：quickmark 收包按 `package_id` 去重。
    pub package_id: String,
    pub school_id: String,
    pub class_id: String,
    pub subject_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper_ref: Option<ExchangePaperRef>,
    pub questions: Vec<ExchangeQuestion>,
    pub students: Vec<ExchangeStudent>,
    #[serde(default)]
    pub responses: Vec<ExchangeResponse>,
}

impl HomeworkPackage {
    pub fn validate(&self) -> ContractResult<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ContractError::UnsupportedVersion);
        }
        if self.package_id.trim().is_empty()
            || self.school_id.trim().is_empty()
            || self.class_id.trim().is_empty()
            || self.subject_id.trim().is_empty()
            || self.title.trim().is_empty()
        {
            return Err(ContractError::Invalid);
        }
        if self.questions.is_empty() || self.students.is_empty() {
            return Err(ContractError::Invalid);
        }
        let mut nos = std::collections::HashSet::new();
        for q in &self.questions {
            if q.question_no == 0
                || q.stem.trim().is_empty()
                || q.full_score <= 0.0
                || !q.full_score.is_finite()
            {
                return Err(ContractError::Invalid);
            }
            if !nos.insert(q.question_no) {
                return Err(ContractError::Invalid);
            }
            if q.item_id.as_deref().is_some_and(str::is_empty) {
                return Err(ContractError::Invalid);
            }
        }
        let mut student_nos = std::collections::HashSet::new();
        for s in &self.students {
            if s.student_no.trim().is_empty() || !student_nos.insert(&s.student_no) {
                return Err(ContractError::Invalid);
            }
        }
        for r in &self.responses {
            if !student_nos.contains(&r.student_no) {
                return Err(ContractError::Invalid);
            }
            for a in &r.answers {
                if !nos.contains(&a.question_no) {
                    return Err(ContractError::Invalid);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemScore {
    pub question_no: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    pub score: f64,
    pub full_score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentResult {
    pub student_no: String,
    pub total_score: f64,
    pub items: Vec<ItemScore>,
}

/// 逐题统计：`correct_rate` 为得分率（avg/full_score，与阅卷端口径一致），
/// `discrimination` 为该题得分与其余题目总分的相关系数（截断到 0..1）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionStat {
    pub question_no: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    pub answered_count: u32,
    pub full_count: u32,
    pub avg_score: f64,
    pub correct_rate: f64,
    pub discrimination: f64,
}

/// 阅卷 → 作业结果回传包（也是回流题库质量分的引用数据源）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeResultPackage {
    pub schema_version: u32,
    pub package_id: String,
    pub exam_id: String,
    pub school_id: String,
    pub class_id: String,
    pub subject_id: String,
    pub students: Vec<StudentResult>,
    pub question_stats: Vec<QuestionStat>,
}

impl ExchangeResultPackage {
    pub fn validate(&self) -> ContractResult<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ContractError::UnsupportedVersion);
        }
        if self.package_id.trim().is_empty()
            || self.exam_id.trim().is_empty()
            || self.school_id.trim().is_empty()
        {
            return Err(ContractError::Invalid);
        }
        for st in &self.students {
            if st.student_no.trim().is_empty() || !st.total_score.is_finite() {
                return Err(ContractError::Invalid);
            }
            for it in &st.items {
                if it.question_no == 0 || it.full_score <= 0.0 || !it.score.is_finite() {
                    return Err(ContractError::Invalid);
                }
            }
        }
        Ok(())
    }
}

/// 从逐生逐题得分聚合逐题统计（纯函数，quickmark 出统计与测试共用同一口径）。
pub fn compute_question_stats(students: &[StudentResult]) -> Vec<QuestionStat> {
    let mut order = BTreeMap::<u32, (Option<String>, f64)>::new();
    for st in students {
        for it in &st.items {
            order
                .entry(it.question_no)
                .or_insert((it.item_id.clone(), it.full_score));
        }
    }
    let mut out = Vec::with_capacity(order.len());
    for (question_no, (item_id, full_score)) in order {
        let mut scores = Vec::new();
        let mut other_totals = Vec::new();
        for st in students {
            if let Some(it) = st.items.iter().find(|it| it.question_no == question_no) {
                scores.push(it.score);
                other_totals.push(st.total_score - it.score);
            }
        }
        let n = scores.len() as u32;
        if n == 0 {
            out.push(QuestionStat {
                question_no,
                item_id,
                answered_count: 0,
                full_count: 0,
                avg_score: 0.0,
                correct_rate: 0.0,
                discrimination: 0.0,
            });
            continue;
        }
        let sum: f64 = scores.iter().sum();
        let avg = sum / f64::from(n);
        let full_count = scores.iter().filter(|s| **s >= full_score - 1e-9).count() as u32;
        let correct_rate = if full_score > 0.0 {
            (avg / full_score).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let discrimination = pearson(&scores, &other_totals)
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        out.push(QuestionStat {
            question_no,
            item_id,
            answered_count: n,
            full_count,
            avg_score: avg,
            correct_rate,
            discrimination,
        });
    }
    out
}

fn pearson(xs: &[f64], ys: &[f64]) -> Option<f64> {
    if xs.len() != ys.len() || xs.len() < 2 {
        return None;
    }
    let n = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for (x, y) in xs.iter().zip(ys) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    if vx <= 1e-12 || vy <= 1e-12 {
        return None;
    }
    Some(num / (vx.sqrt() * vy.sqrt()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_package() -> HomeworkPackage {
        HomeworkPackage {
            schema_version: SCHEMA_VERSION,
            package_id: "pkg-1".into(),
            school_id: "sch-1".into(),
            class_id: "class-A".into(),
            subject_id: "Math".into(),
            title: "函数随堂作业".into(),
            paper_ref: None,
            questions: vec![
                ExchangeQuestion {
                    question_no: 1,
                    item_id: Some("examgen-item-1".into()),
                    kind: ExchangeQuestionKind::Single,
                    stem: "1+1=?".into(),
                    options: vec!["1".into(), "2".into()],
                    answer: "B".into(),
                    full_score: 2.0,
                    solution: None,
                },
                ExchangeQuestion {
                    question_no: 2,
                    item_id: None,
                    kind: ExchangeQuestionKind::Calc,
                    stem: "求导".into(),
                    options: vec![],
                    answer: "2x".into(),
                    full_score: 8.0,
                    solution: None,
                },
            ],
            students: vec![
                ExchangeStudent {
                    student_no: "s1".into(),
                    name: "甲".into(),
                    class_id: "class-A".into(),
                },
                ExchangeStudent {
                    student_no: "s2".into(),
                    name: "乙".into(),
                    class_id: "class-A".into(),
                },
            ],
            responses: vec![ExchangeResponse {
                student_no: "s1".into(),
                answers: vec![ExchangeAnswer {
                    question_no: 1,
                    answer: Some("b".into()),
                    score: None,
                }],
            }],
        }
    }

    #[test]
    fn homework_package_validates_and_accepts_case_insensitive_student_answer() {
        let mut p = sample_package();
        assert!(p.validate().is_ok());
        p.responses[0].student_no = "ghost".into();
        assert_eq!(p.validate(), Err(ContractError::Invalid));

        let mut p2 = sample_package();
        p2.questions[1].question_no = 1;
        assert_eq!(p2.validate(), Err(ContractError::Invalid));
    }

    #[test]
    fn question_kind_maps_channels_and_qtype() {
        assert_eq!(
            ExchangeQuestionKind::from_qtype_str("multi"),
            ExchangeQuestionKind::Multi
        );
        assert_eq!(
            ExchangeQuestionKind::from_qtype_str("calc"),
            ExchangeQuestionKind::Calc
        );
        assert_eq!(ExchangeQuestionKind::Single.channel(), "objective");
        assert_eq!(ExchangeQuestionKind::Judge.channel(), "objective");
        assert_eq!(ExchangeQuestionKind::Reading.channel(), "subjective");
    }

    #[test]
    fn question_stats_computes_rate_and_positive_discrimination() {
        // 强题高分的两个学生在难题也拿满分；弱题错的学生其余题也低 → 正区分度。
        let students = vec![
            StudentResult {
                student_no: "s1".into(),
                total_score: 10.0,
                items: vec![
                    ItemScore {
                        question_no: 1,
                        item_id: Some("q1".into()),
                        score: 2.0,
                        full_score: 2.0,
                    },
                    ItemScore {
                        question_no: 2,
                        item_id: None,
                        score: 8.0,
                        full_score: 8.0,
                    },
                ],
            },
            StudentResult {
                student_no: "s2".into(),
                total_score: 8.0,
                items: vec![
                    ItemScore {
                        question_no: 1,
                        item_id: Some("q1".into()),
                        score: 2.0,
                        full_score: 2.0,
                    },
                    ItemScore {
                        question_no: 2,
                        item_id: None,
                        score: 6.0,
                        full_score: 8.0,
                    },
                ],
            },
            StudentResult {
                student_no: "s3".into(),
                total_score: 0.0,
                items: vec![
                    ItemScore {
                        question_no: 1,
                        item_id: Some("q1".into()),
                        score: 0.0,
                        full_score: 2.0,
                    },
                    ItemScore {
                        question_no: 2,
                        item_id: None,
                        score: 0.0,
                        full_score: 8.0,
                    },
                ],
            },
        ];
        let stats = compute_question_stats(&students);
        assert_eq!(stats.len(), 2);
        assert!((stats[0].correct_rate - 2.0 / 3.0).abs() < 1e-9);
        assert!(stats[0].discrimination > 0.9);
        assert_eq!(stats[1].item_id, None);
    }
}
