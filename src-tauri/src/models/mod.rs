//! 领域模型：与手册 03 节「核心数据模型建议」一一对应。
//!
//! R0 阶段只落地内存实现，但字段已经按未来 SQLite 表结构设计，
//! 这样 R1 换成 SQLx 时只需要替换存储层，不动模型和命令层。

pub mod address;
pub mod chain;
pub mod event;
pub mod overview;
pub mod settings;

pub use address::{WatchedAddress, normalize_address};
pub use chain::{ChainPreset, chain_presets, find_preset};
#[allow(unused_imports)] // 对外收敛模型入口，部分类型当前只在测试里用到
pub use event::{ChainEvent, Direction, EventKind, RawLog};
pub use overview::{AppSnapshot, ChainProbe, OverviewStats};
pub use settings::{DataSource, Settings};

use std::time::{SystemTime, UNIX_EPOCH};

/// 统一用毫秒时间戳表示时间，前端用 `Intl` 格式化，避免时区在两侧各算一遍。
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
