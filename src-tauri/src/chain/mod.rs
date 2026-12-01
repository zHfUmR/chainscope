//! 链交互层：数据源抽象 + Mock 实现 + 真实 RPC 实现。
//!
//! 目录意图（对应手册 04 节）：
//! - `source.rs` → 抽象边界，业务层只依赖这个 trait；
//! - `mock.rs`   → 离线演示与可复现测试；
//! - `rpc.rs`    → 真实接入（R2 将替换为 Alloy Provider）；
//! - 后续 `listener.rs` / `parser.rs` 会从 `services` 与 `models::event` 独立出来。

pub mod mock;
pub mod rpc;
pub mod source;

pub use mock::MockSource;
pub use rpc::RpcSource;
pub use source::ChainSource;

use crate::errors::AppResult;
use crate::models::{DataSource, Settings};

/// 根据当前设置构造数据源。Live 模式下 URL 非法会在这里直接失败，
/// 而不是等到第一次轮询才报错。
pub fn build_source(settings: &Settings) -> AppResult<Box<dyn ChainSource>> {
    match settings.source {
        DataSource::Mock => Ok(Box::new(MockSource::new(settings.chain_id))),
        DataSource::Live => Ok(Box::new(RpcSource::new(&settings.rpc_http)?)),
    }
}
