//! 真实 RPC 数据源：直接用 JSON-RPC over HTTP。
//!
//! R0 刻意不引入 Alloy，原因见 `docs/decisions/0001-r0-use-raw-jsonrpc.md`：
//! 先把「异步 + 错误处理 + 范围补查」的骨架跑通，R2 再把这一层换成 Alloy Provider，
//! 上层 `ChainSource` 语义不变，所以替换面只在这一个文件。

use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::chain::source::ChainSource;
use crate::errors::{AppError, AppResult};
use crate::models::settings::Settings;
use crate::models::{ChainProbe, DataSource, RawLog, now_ms};

const TIMEOUT_SECS: u64 = 15;

pub struct RpcSource {
    url: String,
    client: reqwest::Client,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RpcLog {
    address: String,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    data: String,
    block_number: String,
    transaction_hash: String,
    #[serde(default)]
    log_index: Option<String>,
}

impl RpcSource {
    pub fn new(url: &str) -> AppResult<Self> {
        Settings::validate_rpc(url).map_err(AppError::Rpc)?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(TIMEOUT_SECS))
            .user_agent("ChainScope/0.1 (read-only monitor)")
            .build()
            .map_err(|e| AppError::Rpc(format!("初始化 HTTP 客户端失败：{e}")))?;
        Ok(Self {
            url: url.trim().to_string(),
            client,
        })
    }

    pub fn host(&self) -> String {
        reqwest::Url::parse(&self.url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_string()))
            .unwrap_or_else(|| self.url.clone())
    }

    /// 一次 JSON-RPC 调用。把三类失败分开处理，前端才能给出可理解的提示：
    /// 网络不通 / 节点返回错误对象 / 返回结构不符合预期。
    async fn call(&self, method: &str, params: Value) -> AppResult<Value> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let response = self
            .client
            .post(&self.url)
            .json(&body)
            .send()
            .await
            .map_err(|e| describe_transport_error(&self.url, &e))?;

        let status = response.status();
        if !status.is_success() {
            return Err(AppError::Rpc(format!("节点返回 HTTP {status}")));
        }

        let payload: Value = response
            .json()
            .await
            .map_err(|e| AppError::Decode(format!("响应不是合法 JSON：{e}")))?;

        if let Some(err) = payload.get("error").filter(|v| !v.is_null()) {
            let code = err.get("code").and_then(Value::as_i64).unwrap_or(0);
            let message = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("未知错误")
                .to_string();
            return Err(AppError::RpcResponse { code, message });
        }

        payload
            .get("result")
            .cloned()
            .ok_or_else(|| AppError::Decode("响应缺少 result 字段".to_string()))
    }

    async fn hex_u64(&self, method: &str, params: Value) -> AppResult<u64> {
        let value = self.call(method, params).await?;
        let text = value
            .as_str()
            .ok_or_else(|| AppError::Decode(format!("{method} 应返回十六进制字符串")))?;
        parse_hex_u64(text)
    }
}

#[async_trait]
impl ChainSource for RpcSource {
    fn kind(&self) -> DataSource {
        DataSource::Live
    }

    async fn chain_id(&self) -> AppResult<u64> {
        self.hex_u64("eth_chainId", json!([])).await
    }

    async fn latest_block(&self) -> AppResult<u64> {
        self.hex_u64("eth_blockNumber", json!([])).await
    }

    async fn fetch_logs(
        &self,
        from_block: u64,
        to_block: u64,
        address: &str,
    ) -> AppResult<Vec<RawLog>> {
        if to_block < from_block {
            return Ok(Vec::new());
        }
        let result = self
            .call(
                "eth_getLogs",
                json!([{
                    "fromBlock": format!("0x{from_block:x}"),
                    "toBlock": format!("0x{to_block:x}"),
                    "address": address,
                }]),
            )
            .await?;

        let logs: Vec<RpcLog> = serde_json::from_value(result)
            .map_err(|e| AppError::Decode(format!("getLogs 结构不符：{e}")))?;

        let mut out = Vec::with_capacity(logs.len());
        for log in logs {
            out.push(RawLog {
                address: log.address,
                topics: log.topics,
                data: log.data,
                block_number: parse_hex_u64(&log.block_number)?,
                tx_hash: log.transaction_hash,
                log_index: match log.log_index {
                    Some(hex) => parse_hex_u64(&hex).unwrap_or(0) as u32,
                    None => 0,
                },
                // getLogs 不返回区块时间；R0 用本地接收时间近似，
                // R2 接入 Alloy 后改为按 blockNumber 取 header.timestamp。
                block_timestamp: Some(now_ms()),
            });
        }
        Ok(out)
    }
}

/// 探测一个 RPC 端点：拿到 chain_id 与最新区块，并记录往返耗时。
pub async fn probe(url: &str) -> AppResult<ChainProbe> {
    let source = RpcSource::new(url)?;
    let started = std::time::Instant::now();
    let chain_id = source.chain_id().await?;
    let latest_block = source.latest_block().await?;
    Ok(ChainProbe {
        chain_id,
        latest_block,
        latency_ms: started.elapsed().as_millis() as u64,
        rpc_host: source.host(),
    })
}

fn parse_hex_u64(text: &str) -> AppResult<u64> {
    let body = text.trim_start_matches("0x");
    if body.is_empty() {
        return Err(AppError::Decode("空的十六进制数值".to_string()));
    }
    u64::from_str_radix(body, 16)
        .map_err(|_| AppError::Decode(format!("无法解析十六进制数值：{text}")))
}

/// 把 reqwest 的错误翻译成用户能看懂的中文，同时保留可诊断的关键信息。
fn describe_transport_error(url: &str, err: &reqwest::Error) -> AppError {
    let host = reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| url.to_string());

    if err.is_timeout() {
        AppError::Rpc(format!(
            "连接 {host} 超时（{TIMEOUT_SECS}s），节点可能不可达"
        ))
    } else if err.is_connect() {
        AppError::Rpc(format!("无法连接到 {host}，请检查网络或换一个 RPC 端点"))
    } else if err.is_decode() {
        AppError::Decode(format!("响应无法解析：{err}"))
    } else {
        AppError::Rpc(format!("请求 {host} 失败：{err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_values() {
        assert_eq!(parse_hex_u64("0x1").unwrap(), 1);
        assert_eq!(parse_hex_u64("0xaa36a7").unwrap(), 11_155_111);
        assert!(parse_hex_u64("0x").is_err());
        assert!(parse_hex_u64("0xzz").is_err());
    }

    #[test]
    fn rejects_invalid_endpoint() {
        assert!(RpcSource::new("").is_err());
        assert!(RpcSource::new("localhost:8545").is_err());
        assert!(RpcSource::new("ws://127.0.0.1:8546").is_err());
    }

    #[test]
    fn extracts_host_for_display() {
        let s = RpcSource::new("https://ethereum-rpc.publicnode.com").unwrap();
        assert_eq!(s.host(), "ethereum-rpc.publicnode.com");
    }

    /// 需要联网，默认不跑：`cargo test -- --ignored`
    #[tokio::test]
    #[ignore = "需要外网访问公共 RPC"]
    async fn live_probe_works_without_api_key() {
        let probe = probe("https://ethereum-rpc.publicnode.com").await.unwrap();
        assert_eq!(probe.chain_id, 1);
        assert!(probe.latest_block > 0);
    }
}
