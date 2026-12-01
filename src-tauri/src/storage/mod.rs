//! 存储层（R0：进程内内存实现）。
//!
//! 为什么 R0 不直接上 SQLite：本阶段的验收目标是「Tauri + Vue + Rust 能跑通、
//! 前端能拿到 Rust 的数据」，数据库会引入迁移、连接池、异步 I/O 三件额外的事，
//! 一旦出错会掩盖 IPC 链路本身的问题。R1 会用 SQLx 实现同样的方法集，
//! 届时这一层整体被替换，`ChainEvent` / `WatchedAddress` 与命令签名都不变。
//!
//! 已经提前落地的两件事：
//!
//! 1. 地址唯一约束（chain_id + address），对应未来的 UNIQUE INDEX；
//! 2. 事件幂等键 `{chain}:{tx_hash}:{log_index}`，对应未来的 UNIQUE 约束。
//!
//! 这两条是 R4「补偿不产生重复数据」的基础，越早写进模型越好。

use std::collections::{HashMap, HashSet, VecDeque};

use crate::errors::{AppError, AppResult};
use crate::models::{ChainEvent, WatchedAddress, now_ms};

/// 内存里最多保留的事件条数，避免长时间运行后无限增长。
const MAX_EVENTS: usize = 500;

#[derive(Debug, Default)]
pub struct InMemoryStore {
    addresses: Vec<WatchedAddress>,
    /// 最新的在队尾；读取时 reverse。
    events: VecDeque<ChainEvent>,
    seen: HashSet<String>,
    next_address_id: i64,
    /// 每个链已经处理到的区块（补偿游标的雏形）。
    cursors: HashMap<u64, u64>,
    heads: HashMap<u64, u64>,
}

impl InMemoryStore {
    pub fn add_address(
        &mut self,
        chain_id: u64,
        address: &str,
        label: &str,
    ) -> AppResult<WatchedAddress> {
        if self
            .addresses
            .iter()
            .any(|a| a.chain_id == chain_id && a.address.eq_ignore_ascii_case(address))
        {
            return Err(AppError::DuplicateAddress);
        }
        self.next_address_id += 1;
        let record = WatchedAddress {
            id: self.next_address_id,
            chain_id,
            address: address.to_ascii_lowercase(),
            label: label.trim().to_string(),
            enabled: true,
            created_at: now_ms(),
        };
        self.addresses.push(record.clone());
        Ok(record)
    }

    pub fn remove_address(&mut self, id: i64) -> AppResult<()> {
        let before = self.addresses.len();
        self.addresses.retain(|a| a.id != id);
        if self.addresses.len() == before {
            return Err(AppError::AddressNotFound(id));
        }
        Ok(())
    }

    pub fn set_enabled(&mut self, id: i64, enabled: bool) -> AppResult<WatchedAddress> {
        let record = self
            .addresses
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or(AppError::AddressNotFound(id))?;
        record.enabled = enabled;
        Ok(record.clone())
    }

    pub fn addresses(&self) -> Vec<WatchedAddress> {
        self.addresses.clone()
    }

    pub fn enabled_addresses(&self, chain_id: u64) -> Vec<WatchedAddress> {
        self.addresses
            .iter()
            .filter(|a| a.chain_id == chain_id && a.enabled)
            .cloned()
            .collect()
    }

    /// 幂等写入：已存在同 id 的事件返回 `false`，调用方据此决定是否推送 UI。
    pub fn insert_event(&mut self, event: ChainEvent) -> bool {
        if !self.seen.insert(event.id.clone()) {
            return false;
        }
        self.events.push_back(event);
        while self.events.len() > MAX_EVENTS {
            if let Some(dropped) = self.events.pop_front() {
                self.seen.remove(&dropped.id);
            }
        }
        true
    }

    /// 清空运行时数据（事件、去重集合、游标、区块头）。
    ///
    /// 切换数据源或网络时必须调用：Mock 的区块号与真实链完全不在一个量级，
    /// 混在一起会让「链上实时」标签下出现假数据，也会让游标失去意义。
    pub fn clear_runtime_state(&mut self) {
        self.events.clear();
        self.seen.clear();
        self.cursors.clear();
        self.heads.clear();
    }

    pub fn recent_events(&self, limit: usize) -> Vec<ChainEvent> {
        self.events.iter().rev().take(limit).cloned().collect()
    }

    pub fn total_events(&self) -> usize {
        self.events.len()
    }

    /// 今日事件数：以 UTC 零点为界。真实产品应使用用户本地时区，
    /// 这里保持简单，并在 UI 上标注口径。
    pub fn events_today(&self, now: i64) -> usize {
        let day_start = now - now.rem_euclid(86_400_000);
        self.events
            .iter()
            .filter(|e| e.occurred_at >= day_start)
            .count()
    }

    pub fn last_event_at(&self) -> Option<i64> {
        self.events.back().map(|e| e.occurred_at)
    }

    pub fn cursor(&self, chain_id: u64) -> Option<u64> {
        self.cursors.get(&chain_id).copied()
    }

    pub fn set_cursor(&mut self, chain_id: u64, block: u64) {
        self.cursors.insert(chain_id, block);
    }

    pub fn head(&self, chain_id: u64) -> Option<u64> {
        self.heads.get(&chain_id).copied()
    }

    pub fn set_head(&mut self, chain_id: u64, block: u64) {
        self.heads.insert(chain_id, block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::event::{ChainEvent, Direction, EventKind};
    use crate::models::settings::DataSource;

    const WATCHED: &str = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";

    fn event(id: &str) -> ChainEvent {
        ChainEvent {
            id: id.to_string(),
            chain_id: 1,
            block_number: 1,
            tx_hash: format!("0x{id}"),
            log_index: 0,
            contract: "0x0000000000000000000000000000000000000001".to_string(),
            kind: EventKind::Transfer,
            direction: Direction::Incoming,
            from: None,
            to: Some(WATCHED.to_string()),
            value_display: None,
            matched_address: WATCHED.to_string(),
            occurred_at: now_ms(),
            confirmations: 1,
            source: DataSource::Mock,
        }
    }

    #[test]
    fn rejects_duplicate_address_case_insensitively() {
        let mut store = InMemoryStore::default();
        store
            .add_address(1, "0x43f3c2464359f30025fa0374a0f080a7e24aafa8", "a")
            .unwrap();
        let err = store
            .add_address(1, "0x43F3C2464359F30025FA0374A0F080A7E24AAFA8", "b")
            .unwrap_err();
        assert!(matches!(err, AppError::DuplicateAddress));
        // 不同链可以重复
        store
            .add_address(
                11_155_111,
                "0x43f3c2464359f30025fa0374a0f080a7e24aafa8",
                "c",
            )
            .unwrap();
    }

    #[test]
    fn insert_event_is_idempotent() {
        let mut store = InMemoryStore::default();
        assert!(store.insert_event(event("a")));
        assert!(!store.insert_event(event("a")));
        assert_eq!(store.total_events(), 1);
    }

    #[test]
    fn recent_events_is_newest_first() {
        let mut store = InMemoryStore::default();
        for id in ["a", "b", "c"] {
            store.insert_event(event(id));
        }
        let recent = store.recent_events(2);
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].id, "c");
    }

    #[test]
    fn remove_missing_address_errors() {
        let mut store = InMemoryStore::default();
        assert!(matches!(
            store.remove_address(42).unwrap_err(),
            AppError::AddressNotFound(42)
        ));
    }

    #[test]
    fn clear_runtime_state_drops_events_and_cursors_only() {
        let mut store = InMemoryStore::default();
        store
            .add_address(1, "0x43f3c2464359f30025fa0374a0f080a7e24aafa8", "a")
            .unwrap();
        store.insert_event(event("a"));
        store.set_cursor(1, 100);
        store.set_head(1, 120);

        store.clear_runtime_state();

        assert_eq!(store.total_events(), 0);
        assert!(store.cursor(1).is_none());
        assert!(store.head(1).is_none());
        // 监控地址属于用户配置，不应被一起清掉
        assert_eq!(store.addresses().len(), 1);
    }

    #[test]
    fn toggle_keeps_disabled_address_out_of_enabled_list() {
        let mut store = InMemoryStore::default();
        let rec = store
            .add_address(1, "0x43f3c2464359f30025fa0374a0f080a7e24aafa8", "a")
            .unwrap();
        store.set_enabled(rec.id, false).unwrap();
        assert!(store.enabled_addresses(1).is_empty());
        assert_eq!(store.addresses().len(), 1);
    }
}
