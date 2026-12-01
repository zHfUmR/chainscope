//! 确定性 Mock 数据源：零网络、零账号、结果可复现。
//!
//! 它不是"随便编几个数字"：生成的日志结构与真实 `eth_getLogs` 返回完全一致
//! （同样的 topic0 签名、32 字节 ABI 编码、同样的字段），因此从 RawLog 往后的
//! 解析、方向判定、幂等入库、UI 渲染全都可以用真实代码路径跑通。
//!
//! 关键设计：每条日志的内容只由 `(seed, block_number, address)` 决定，
//! 与"调用顺序"无关。这样"重复补查同一区块"必然得到同一条事件，
//! R4 的幂等逻辑才能在测试里被真正验证。
//!
//! 明确的能力边界（写进 README，避免自欺）：
//! - 能证明「代码链路正确」，不能证明「真的连上了链」；
//! - 真实接入必须另外跑一次 Live 探测（chain_id + 最新区块 + 一条日志）。

use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;

use crate::chain::source::ChainSource;
use crate::errors::AppResult;
use crate::models::address::WatchedAddress;
use crate::models::event::{APPROVAL_TOPIC, ChainEvent, RawLog, TRANSFER_TOPIC};
use crate::models::{DataSource, now_ms};

/// Uniswap V2 `Swap` 事件签名，用来模拟"非标准代币事件"。
const SWAP_TOPIC: &str = "0xd78ad95fa46c994b6551d0da85fc275fe613ce37657fb8d5e3d130840159d822";

const TOKENS: [(&str, u32); 3] = [
    ("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", 6), // USDC
    ("0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2", 18), // WETH
    ("0xdac17f958d2ee523a2206206994597c13d831ec7", 6), // USDT
];

const COUNTERPARTIES: [&str; 5] = [
    "0x28c6c06298d514db089934071355e5743bf21d60",
    "0x21a31ee1afc51d94c2efccaa2092ad1028285549",
    "0xdfd5293d8e347dfe59e90efd55b2956a1343963d",
    "0x47ac0fb4f2d84898e4d9e7b4dab3c24507a6d503",
    "0x00000000219ab540356cbb839cbe05303d7705fa",
];

/// 模拟数据源。区块头用原子变量推进，日志内容用哈希派生，
/// 因此不需要在 `fetch_logs` 里维护可变状态。
pub struct MockSource {
    chain_id: u64,
    seed: u64,
    head: AtomicU64,
}

impl MockSource {
    pub fn new(chain_id: u64) -> Self {
        Self {
            chain_id,
            seed: 0x9E37_79B9_7F4A_7C15,
            // 从主网/测试网的高位区块起步，视觉上更像真实高度。
            head: AtomicU64::new(21_500_000),
        }
    }

    /// 生成一批历史事件用于首屏填充，时间戳往前推，视觉上像"最近一小时"。
    pub fn seed_history(&self, addresses: &[WatchedAddress], count: usize) -> Vec<ChainEvent> {
        let mut out = Vec::with_capacity(count);
        if addresses.is_empty() {
            return out;
        }
        let head = self.head.load(Ordering::SeqCst);
        for i in 0..count {
            let target = &addresses[i % addresses.len()];
            let block = head - (i as u64 % 40);
            let raw = self.make_log(&target.address, block);
            let mut event = ChainEvent::from_raw_log(
                &raw,
                self.chain_id,
                &target.address,
                head.saturating_sub(block),
                DataSource::Mock,
                now_ms(),
            );
            event.occurred_at = now_ms() - (i as i64) * 97_000 - 30_000;
            out.push(event);
        }
        out
    }

    /// 由 `(seed, block, address)` 派生的确定性随机流。
    /// 用 FNV-1a 做混合，避免引入 `rand` 依赖，也避免测试里出现随机失败。
    fn stream(&self, block: u64, address: &str) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ self.seed;
        for byte in block.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        for byte in address.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        hash | 1
    }

    fn next(state: &mut u64) -> u64 {
        // xorshift64*：无第三方依赖，同种子必然得到同一序列。
        let mut x = *state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn hex(state: &mut u64, bytes: usize) -> String {
        let mut out = String::with_capacity(bytes * 2);
        while out.len() < bytes * 2 {
            out.push_str(&format!("{:016x}", Self::next(state)));
        }
        out.truncate(bytes * 2);
        out
    }

    /// 构造一条结构真实的日志：70% Transfer，15% Approval，15% 其它合约事件。
    fn make_log(&self, watched: &str, block: u64) -> RawLog {
        let mut state = self.stream(block, watched);
        let roll = Self::next(&mut state) % 100;
        let (contract, decimals) = TOKENS[(Self::next(&mut state) % TOKENS.len() as u64) as usize];
        let counterparty =
            COUNTERPARTIES[(Self::next(&mut state) % COUNTERPARTIES.len() as u64) as usize];
        let tx_hash = format!("0x{}", Self::hex(&mut state, 32));
        let log_index = (Self::next(&mut state) % 200) as u32;
        // 金额必须按代币精度生成：USDC 是 6 位（1~20000），WETH 是 18 位（0.1~5.0）。
        // 若统一按 1e6 生成，18 位代币会显示成 "0 WETH"，看起来像解析失败。
        let value = match decimals {
            18 => 10u128.pow(17) * (Self::next(&mut state) % 50 + 1) as u128,
            _ => 10u128.pow(decimals) * (Self::next(&mut state) % 20_000 + 1) as u128,
        };

        let (topics, data) = if roll < 70 {
            // 一半转入、一半转出，让 UI 的方向标签有内容。
            let (from, to) = if roll.is_multiple_of(2) {
                (counterparty, watched)
            } else {
                (watched, counterparty)
            };
            (
                vec![
                    TRANSFER_TOPIC.to_string(),
                    pad_address(from),
                    pad_address(to),
                ],
                format!("0x{value:064x}"),
            )
        } else if roll < 85 {
            (
                vec![
                    APPROVAL_TOPIC.to_string(),
                    pad_address(watched),
                    pad_address(counterparty),
                ],
                format!("0x{value:064x}"),
            )
        } else {
            (
                vec![
                    SWAP_TOPIC.to_string(),
                    pad_address(watched),
                    pad_address(counterparty),
                ],
                format!("0x{:064x}{:064x}", value, value / 2),
            )
        };

        RawLog {
            address: contract.to_string(),
            topics,
            data,
            block_number: block,
            tx_hash,
            log_index,
            block_timestamp: Some(now_ms()),
        }
    }
}

fn pad_address(addr: &str) -> String {
    format!(
        "0x{:0>64}",
        addr.trim_start_matches("0x").to_ascii_lowercase()
    )
}

#[async_trait]
impl ChainSource for MockSource {
    fn kind(&self) -> DataSource {
        DataSource::Mock
    }

    async fn chain_id(&self) -> AppResult<u64> {
        Ok(self.chain_id)
    }

    /// 每调用一次推进一个区块，模拟"链在出块"。
    async fn latest_block(&self) -> AppResult<u64> {
        Ok(self.head.fetch_add(1, Ordering::SeqCst) + 1)
    }

    /// 为区间内的每个区块生成一条日志。同一区块重复查询结果完全相同，
    /// 这是幂等测试成立的前提。
    async fn fetch_logs(
        &self,
        from_block: u64,
        to_block: u64,
        address: &str,
    ) -> AppResult<Vec<RawLog>> {
        if to_block < from_block {
            return Ok(Vec::new());
        }
        // 与真实节点一样，避免异常大的区间把内存打满。
        let end = to_block.min(from_block.saturating_add(1_000));
        Ok((from_block..=end)
            .map(|block| self.make_log(address, block))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(id: i64, a: &str) -> WatchedAddress {
        WatchedAddress {
            id,
            chain_id: 1,
            address: a.to_string(),
            label: "test".to_string(),
            enabled: true,
            created_at: 0,
        }
    }

    #[tokio::test]
    async fn same_seed_yields_same_sequence() {
        let a = MockSource::new(1);
        let b = MockSource::new(1);
        for _ in 0..5 {
            let la = a.latest_block().await.unwrap();
            let lb = b.latest_block().await.unwrap();
            assert_eq!(la, lb);
            let fa = a
                .fetch_logs(la, la, "0x00000000000000000000000000000000000000aa")
                .await
                .unwrap();
            let fb = b
                .fetch_logs(lb, lb, "0x00000000000000000000000000000000000000aa")
                .await
                .unwrap();
            assert_eq!(fa[0].tx_hash, fb[0].tx_hash);
        }
    }

    #[tokio::test]
    async fn head_advances_monotonically() {
        let m = MockSource::new(1);
        let b1 = m.latest_block().await.unwrap();
        let b2 = m.latest_block().await.unwrap();
        assert_eq!(b2, b1 + 1);
    }

    #[tokio::test]
    async fn same_block_is_reproducible() {
        let m = MockSource::new(1);
        let watched = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";
        let first = m.fetch_logs(100, 100, watched).await.unwrap();
        let second = m.fetch_logs(100, 100, watched).await.unwrap();
        assert_eq!(first[0].tx_hash, second[0].tx_hash);
        assert_eq!(first[0].data, second[0].data);
    }

    #[tokio::test]
    async fn generated_log_parses_into_business_event() {
        let m = MockSource::new(1);
        let watched = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";
        let block = m.latest_block().await.unwrap();
        let logs = m.fetch_logs(block, block, watched).await.unwrap();
        let event = ChainEvent::from_raw_log(&logs[0], 1, watched, 0, DataSource::Mock, now_ms());
        assert_eq!(event.matched_address, watched);
        assert!(!event.id.is_empty());
        assert_eq!(event.block_number, block);
    }

    #[test]
    fn seed_history_is_backdated_and_non_empty() {
        let m = MockSource::new(1);
        let seeds = m.seed_history(&[addr(1, "0x00000000000000000000000000000000000000aa")], 5);
        assert_eq!(seeds.len(), 5);
        assert!(
            seeds
                .windows(2)
                .all(|w| w[0].occurred_at > w[1].occurred_at)
        );
    }

    #[test]
    fn seed_history_handles_empty_address_list() {
        let m = MockSource::new(1);
        assert!(m.seed_history(&[], 5).is_empty());
    }
}
