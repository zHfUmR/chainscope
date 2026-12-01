use serde::{Deserialize, Serialize};

use crate::models::settings::DataSource;

/// ERC-20 `Transfer(address,address,uint256)` 的事件签名哈希。
pub const TRANSFER_TOPIC: &str =
    "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
/// ERC-20 `Approval(address,address,uint256)` 的事件签名哈希。
pub const APPROVAL_TOPIC: &str =
    "0x8c5be1e5ebec7d5bd14f71427d1e84f3dd0314c0f7b2291e5b200ac8c7c3b925";

/// 数据源返回的「未解析」日志，等价于 JSON-RPC `eth_getLogs` 的单个元素。
///
/// 特意保持与 RPC 结构一致（而不是直接给业务模型），因为解析层需要承担
/// topic/data 解码和业务判定，这两件事在真实接入时最容易出错。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawLog {
    pub address: String,
    pub topics: Vec<String>,
    pub data: String,
    pub block_number: u64,
    pub tx_hash: String,
    pub log_index: u32,
    pub block_timestamp: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    Transfer,
    Approval,
    ContractEvent,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Incoming,
    Outgoing,
    Related,
    Unknown,
}

/// 已入库的链上事件，对应表 `chain_events`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChainEvent {
    /// 幂等键：`{chain_id}:{tx_hash}:{log_index}`，与数据库唯一约束一致。
    pub id: String,
    pub chain_id: u64,
    pub block_number: u64,
    pub tx_hash: String,
    pub log_index: u32,
    /// 发出日志的合约地址。
    pub contract: String,
    pub kind: EventKind,
    pub direction: Direction,
    pub from: Option<String>,
    pub to: Option<String>,
    /// 已按精度格式化，如 `1,250.00 USDC`。
    pub value_display: Option<String>,
    /// 触发这条事件的监控地址。
    pub matched_address: String,
    pub occurred_at: i64,
    pub confirmations: u64,
    pub source: DataSource,
}

impl ChainEvent {
    pub fn event_id(chain_id: u64, tx_hash: &str, log_index: u32) -> String {
        format!("{chain_id}:{tx_hash}:{log_index}")
    }

    /// 把原始日志解析成业务事件。
    ///
    /// 只做三件明确的事：识别标准事件、解出 from/to/value、判定资金方向。
    /// 不认识的日志一律落为 `ContractEvent`，而不是丢弃——否则"监控合约"这个
    /// 需求会静默漏事件。
    pub fn from_raw_log(
        raw: &RawLog,
        chain_id: u64,
        matched_address: &str,
        confirmations: u64,
        source: DataSource,
        now: i64,
    ) -> ChainEvent {
        let topic0 = raw.topics.first().map(|s| s.to_ascii_lowercase());
        let kind = match topic0.as_deref() {
            Some(TRANSFER_TOPIC) => EventKind::Transfer,
            Some(APPROVAL_TOPIC) => EventKind::Approval,
            _ => EventKind::ContractEvent,
        };

        let from = raw.topics.get(1).and_then(|t| topic_to_address(t));
        let to = raw.topics.get(2).and_then(|t| topic_to_address(t));

        let value_display = match kind {
            EventKind::Transfer | EventKind::Approval => {
                let (decimals, symbol) = token_metadata(&raw.address);
                decode_uint256(&raw.data).map(|v| {
                    format!(
                        "{} {}",
                        format_units(v, decimals),
                        symbol.unwrap_or("tokens")
                    )
                })
            }
            EventKind::ContractEvent => None,
        };

        // 授权不是资金流：标成「相关」，否则列表里会出现"转出"但对方并未收到代币的歧义。
        let direction = if kind == EventKind::Approval {
            Direction::Related
        } else {
            match (&from, &to) {
                (_, Some(to)) if to.eq_ignore_ascii_case(matched_address) => Direction::Incoming,
                (Some(from), _) if from.eq_ignore_ascii_case(matched_address) => {
                    Direction::Outgoing
                }
                _ => Direction::Related,
            }
        };

        ChainEvent {
            id: ChainEvent::event_id(chain_id, &raw.tx_hash, raw.log_index),
            chain_id,
            block_number: raw.block_number,
            tx_hash: raw.tx_hash.clone(),
            log_index: raw.log_index,
            contract: raw.address.to_ascii_lowercase(),
            kind,
            direction,
            from,
            to,
            value_display,
            matched_address: matched_address.to_ascii_lowercase(),
            occurred_at: raw.block_timestamp.unwrap_or(now),
            confirmations,
            source,
        }
    }
}

/// topic 是 32 字节 ABI 编码的地址：前 24 个字符是 0 填充。
fn topic_to_address(topic: &str) -> Option<String> {
    let t = topic.trim_start_matches("0x");
    if t.len() != 64 {
        return None;
    }
    let tail = &t[24..];
    if !tail.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("0x{}", tail.to_ascii_lowercase()))
}

/// `data` 是 32 字节大端无符号整数；这里只保留低 128 位（u128），
/// 对 ERC-20 余额和转账额来说足够了，超出的极值场景 MVP 明确不支持。
fn decode_uint256(data: &str) -> Option<u128> {
    let d = data.trim_start_matches("0x");
    if d.len() < 64 {
        return None;
    }
    let word = &d[d.len() - 32..];
    u128::from_str_radix(word, 16).ok()
}

/// 已知代币的精度与符号；未知合约按 18 位、符号 `tokens` 处理。
fn token_metadata(contract: &str) -> (u32, Option<&'static str>) {
    match contract.to_ascii_lowercase().as_str() {
        "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48" => (6, Some("USDC")),
        "0xdac17f958d2ee523a2206206994597c13d831ec7" => (6, Some("USDT")),
        "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2" => (18, Some("WETH")),
        "0x6b175474e89094c44da98b954eedeac495271d0f" => (18, Some("DAI")),
        _ => (18, None),
    }
}

/// 定点数格式化：整数部分加千分位，小数部分去掉尾随 0，最多保留 4 位。
pub fn format_units(value: u128, decimals: u32) -> String {
    if decimals == 0 {
        return with_thousands(value);
    }
    let base = 10u128.saturating_pow(decimals);
    let int_part = value / base;
    let frac = value % base;

    let mut frac_str = format!("{:0width$}", frac, width = decimals as usize);
    while frac_str.len() > 4 {
        frac_str.pop();
    }
    while frac_str.ends_with('0') {
        frac_str.pop();
    }

    if frac_str.is_empty() {
        with_thousands(int_part)
    } else {
        format!("{}.{}", with_thousands(int_part), frac_str)
    }
}

fn with_thousands(n: u128) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transfer_log(contract: &str, from: &str, to: &str, value_hex: &str) -> RawLog {
        RawLog {
            address: contract.to_string(),
            topics: vec![
                TRANSFER_TOPIC.to_string(),
                format!("0x{:0>64}", from.trim_start_matches("0x")),
                format!("0x{:0>64}", to.trim_start_matches("0x")),
            ],
            data: format!("0x{:0>64}", value_hex.trim_start_matches("0x")),
            block_number: 21_000_000,
            tx_hash: "0xabc123".to_string(),
            log_index: 7,
            block_timestamp: Some(1_700_000_000_000),
        }
    }

    #[test]
    fn parses_incoming_usdc_transfer() {
        let watched = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";
        let raw = transfer_log(
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
            "0x0efef17d2a24a41bfd2b491208dbc93b39339364",
            watched,
            "0x6551e408", // 1,699,865,608 / 10^6 ≈ 1699.8656
        );
        let ev =
            ChainEvent::from_raw_log(&raw, 1, watched, 12, DataSource::Mock, 1_700_000_100_000);
        assert_eq!(ev.kind, EventKind::Transfer);
        assert_eq!(ev.direction, Direction::Incoming);
        assert_eq!(ev.value_display.as_deref(), Some("1,699.8656 USDC"));
        assert_eq!(ev.id, "1:0xabc123:7");
    }

    #[test]
    fn parses_outgoing_direction() {
        let watched = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";
        let raw = transfer_log(
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
            watched,
            "0x0efef17d2a24a41bfd2b491208dbc93b39339364",
            "0x1",
        );
        let ev = ChainEvent::from_raw_log(&raw, 1, watched, 0, DataSource::Mock, 0);
        assert_eq!(ev.direction, Direction::Outgoing);
    }

    #[test]
    fn approval_is_related_not_incoming_or_outgoing() {
        let watched = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";
        let mut raw = transfer_log(
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
            watched,
            "0x0efef17d2a24a41bfd2b491208dbc93b39339364",
            "0x1",
        );
        raw.topics[0] = APPROVAL_TOPIC.to_string();
        let event = ChainEvent::from_raw_log(&raw, 1, watched, 0, DataSource::Mock, 0);
        assert_eq!(event.kind, EventKind::Approval);
        assert_eq!(event.direction, Direction::Related);
    }

    #[test]
    fn unknown_topic_becomes_contract_event_not_dropped() {
        let mut raw = transfer_log(
            "0x0000000000000000000000000000000000000001",
            "0x0000000000000000000000000000000000000002",
            "0x0000000000000000000000000000000000000003",
            "0x1",
        );
        raw.topics[0] = "0xdeadbeef".to_string();
        let ev = ChainEvent::from_raw_log(&raw, 1, "0x02", 0, DataSource::Mock, 0);
        assert_eq!(ev.kind, EventKind::ContractEvent);
        assert_eq!(ev.direction, Direction::Related);
        assert!(ev.value_display.is_none());
    }

    #[test]
    fn formats_units_with_thousands_and_trims_zeroes() {
        assert_eq!(format_units(0, 18), "0");
        assert_eq!(format_units(1_000_000, 6), "1");
        assert_eq!(format_units(1_500_000, 6), "1.5");
        assert_eq!(
            format_units(1_234_567_890_000_000_000_000, 18),
            "1,234.5678"
        );
    }

    #[test]
    fn rejects_truncated_topic() {
        assert!(topic_to_address("0x1234").is_none());
    }
}
