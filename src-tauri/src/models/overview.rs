use serde::{Deserialize, Serialize};

use crate::models::chain::ChainPreset;
use crate::models::settings::{DataSource, Settings};

/// 总览页指标。全部来自真实内存状态，不使用写死的展示数字。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OverviewStats {
    pub watched_addresses: usize,
    pub enabled_addresses: usize,
    pub events_today: usize,
    pub total_events: usize,
    pub latest_block: Option<u64>,
    pub last_event_at: Option<i64>,
    pub source: DataSource,
    pub chain_name: String,
    pub chain_id: u64,
}

/// 一次真实 RPC 探测的结果（「零账号也能验证」的那一步）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChainProbe {
    pub chain_id: u64,
    pub latest_block: u64,
    pub latency_ms: u64,
    pub rpc_host: String,
}

/// 前端首屏一次性拿到的完整快照，减少 IPC 往返。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub settings: Settings,
    pub chains: Vec<ChainPreset>,
    pub stats: OverviewStats,
    pub listener_running: bool,
    pub last_error: Option<String>,
}
