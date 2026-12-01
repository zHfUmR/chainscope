//! 统一错误类型。
//!
//! 设计要点：
//! 1. 内部用 `thiserror` 派生出 `Display`，错误信息直接面向用户，无需前端再翻译。
//! 2. 对外实现 `Serialize`，因为 Tauri command 的 `Result::Err` 必须可序列化，
//!    前端 `invoke` 的 reject 回调收到的就是这里的字符串。
//! 3. 不把 reqwest / serde 的原始错误类型直接暴露给前端，避免泄漏内部细节
//!    （例如完整 URL 里可能带 RPC token）。

use serde::{Serialize, Serializer};

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("地址格式无效：{0}")]
    InvalidAddress(String),

    #[error("该地址已在监控列表中")]
    DuplicateAddress,

    #[error("地址不存在：id={0}")]
    AddressNotFound(i64),

    #[error("RPC 请求失败：{0}")]
    Rpc(String),

    #[error("RPC 节点返回错误 {code}：{message}")]
    RpcResponse { code: i64, message: String },

    #[error("解析 RPC 响应失败：{0}")]
    Decode(String),

    #[error("数据源未就绪：{0}")]
    NotReady(String),

    #[error("内部错误：{0}")]
    Internal(String),
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // 前端拿到的是一段可读中文；结构化字段（code）留给后续 R1 扩展。
        serializer.serialize_str(&self.to_string())
    }
}
