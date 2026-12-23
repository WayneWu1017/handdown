//! The kind and estimated size of a delegated task, recorded with each run.

use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How the final result of a delegated task came about, as reported by its reviewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    Independent,
    Assisted,
    Partial,
    Failed,
}

impl Delivery {
    pub fn as_str(self) -> &'static str {
        match self {
            Delivery::Independent => "independent",
            Delivery::Assisted => "assisted",
            Delivery::Partial => "partial",
            Delivery::Failed => "failed",
        }
    }
}

impl std::str::FromStr for Delivery {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "independent" => Ok(Delivery::Independent),
            "assisted" => Ok(Delivery::Assisted),
            "partial" => Ok(Delivery::Partial),
            "failed" => Ok(Delivery::Failed),
            _ => Err(format!(
                "unknown delivery {s:?}; use independent, assisted, partial or failed"
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    SingleFile,
    CrossFile,
    Ui,
    Tests,
    RefactorFix,
    DataScript,
}

impl TaskType {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskType::SingleFile => "single_file",
            TaskType::CrossFile => "cross_file",
            TaskType::Ui => "ui",
            TaskType::Tests => "tests",
            TaskType::RefactorFix => "refactor_fix",
            TaskType::DataScript => "data_script",
        }
    }
}

impl std::str::FromStr for TaskType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "single_file" => Ok(TaskType::SingleFile),
            "cross_file" => Ok(TaskType::CrossFile),
            "ui" => Ok(TaskType::Ui),
            "tests" => Ok(TaskType::Tests),
            "refactor_fix" => Ok(TaskType::RefactorFix),
            "data_script" => Ok(TaskType::DataScript),
            _ => Err(format!(
                "unknown task type {s:?}; use single_file, cross_file, ui, tests, refactor_fix or data_script"
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskSize {
    Small,
    Medium,
    Large,
}

impl TaskSize {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskSize::Small => "small",
            TaskSize::Medium => "medium",
            TaskSize::Large => "large",
        }
    }
}

impl std::str::FromStr for TaskSize {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "small" => Ok(TaskSize::Small),
            "medium" => Ok(TaskSize::Medium),
            "large" => Ok(TaskSize::Large),
            _ => Err(format!("unknown size {s:?}; use small, medium or large")),
        }
    }
}
