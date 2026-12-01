use serde::{Deserialize, Serialize};

/// 数据源类型。UI 上必须明确区分，避免把模拟数据当成链上真实数据。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DataSource {
    /// 本地生成的确定性假数据，完全离线，用于开发与演示。
    Mock,
    /// 通过 JSON-RPC 访问真实节点（R0 用公共无 Key 端点）。
    Live,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub source: DataSource,
    pub chain_id: u64,
    pub chain_name: String,
    /// 不落 Git、不写日志；R1 起应迁移到钥匙串。
    pub rpc_http: String,
    /// 轮询间隔（毫秒）。公共节点有限流，不要低于 2000ms。
    pub poll_interval_ms: u64,
    /// 单次补查的最大区块跨度，防止 `eth_getLogs` 被节点拒绝。
    pub max_block_span: u64,
    /// 认为"已确认"所需的最小区块数。
    pub confirmations: u64,
    /// 首次启动时回看的区块数，避免"启动即空窗"。
    pub initial_lookback: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            source: DataSource::Mock,
            chain_id: 1,
            chain_name: "Ethereum Mainnet".to_string(),
            rpc_http: "https://ethereum-rpc.publicnode.com".to_string(),
            poll_interval_ms: 3_000,
            max_block_span: 20,
            confirmations: 12,
            initial_lookback: 20,
        }
    }
}

impl Settings {
    /// 切到真实节点前先校验 URL，避免用户填了 `localhost` 或空串之后
    /// 每次轮询都失败、把错误淹没在日志里。
    pub fn validate_rpc(url: &str) -> Result<(), String> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err("RPC 地址不能为空".to_string());
        }
        if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            return Err("RPC 地址必须以 http:// 或 https:// 开头".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_rpc_url() {
        assert!(Settings::validate_rpc("https://ethereum-rpc.publicnode.com").is_ok());
        assert!(Settings::validate_rpc("http://127.0.0.1:8545").is_ok());
        assert!(Settings::validate_rpc("").is_err());
        assert!(Settings::validate_rpc("  ").is_err());
        assert!(Settings::validate_rpc("ethereum-rpc.publicnode.com").is_err());
        assert!(Settings::validate_rpc("ws://127.0.0.1:8546").is_err());
    }

    #[test]
    fn default_is_offline_mock() {
        let s = Settings::default();
        assert_eq!(s.source, DataSource::Mock);
        assert!(s.poll_interval_ms >= 2_000);
    }
}
