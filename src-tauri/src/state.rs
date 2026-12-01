//! 应用状态。
//!
//! 并发模型（这是本文件最需要看的部分）：
//! - `settings` / `store` 用 `std::sync::RwLock`：临界区里只做内存读写，绝不 `.await`，
//!   这样可以避免「锁跨 await 持有」这类最容易写出的死锁；
//! - `watcher` 用 `Mutex<Option<WatcherHandle>>`：只用来"交接"后台任务的控制权；
//! - 锁中毒（poison）不算致命：统一 `unwrap_or_else(|p| p.into_inner())` 降级，
//!   本项目里锁内不会 panic，中毒只可能来自其他线程的意外 panic。

use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

use tokio::sync::watch;

use crate::chain::MockSource;
use crate::errors::{AppError, AppResult};
use crate::models::{AppSnapshot, OverviewStats, Settings, WatchedAddress, chain_presets, now_ms};
use crate::storage::InMemoryStore;

/// 后台监听任务的控制句柄：`stop` 发信号，`join` 用来确认它真的退出了。
///
/// 用 `tauri::async_runtime::JoinHandle` 而不是 `tokio::task::JoinHandle`：
/// 前者可以从任意线程 spawn（内部 `handle.enter()`），因此**同步命令**里也能安全启动任务。
pub struct WatcherHandle {
    pub stop: watch::Sender<bool>,
    pub join: tauri::async_runtime::JoinHandle<()>,
}

struct Inner {
    settings: RwLock<Settings>,
    store: RwLock<InMemoryStore>,
    watcher: Mutex<Option<WatcherHandle>>,
    last_error: RwLock<Option<String>>,
}

#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

impl AppState {
    /// 构造状态并写入演示种子数据。
    ///
    /// 种子数据**只**在 Mock 模式下出现，且每条事件都带 `source: "mock"`，
    /// UI 会显示「模拟」角标——这是本项目的诚实底线：不把假数据伪装成链上数据。
    pub fn new() -> Self {
        let mut store = InMemoryStore::default();

        let first = store
            .add_address(
                1,
                "0x28c6c06298d514db089934071355e5743bf21d60",
                "交易所热钱包（示例）",
            )
            .expect("种子地址应合法");
        let second = store
            .add_address(
                1,
                "0x43f3c2464359f30025fa0374a0f080a7e24aafa8",
                "我的观察地址（示例）",
            )
            .expect("种子地址应合法");

        let seed_source = MockSource::new(1);
        let seeds = seed_source.seed_history(&[first, second], 14);
        if let Some(max_block) = seeds.iter().map(|e| e.block_number).max() {
            store.set_head(1, max_block);
            store.set_cursor(1, max_block);
        }
        for event in seeds {
            store.insert_event(event);
        }

        Self {
            inner: Arc::new(Inner {
                settings: RwLock::new(Settings::default()),
                store: RwLock::new(store),
                watcher: Mutex::new(None),
                last_error: RwLock::new(None),
            }),
        }
    }

    pub fn settings(&self) -> Settings {
        self.inner
            .settings
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn update_settings(&self, mutate: impl FnOnce(&mut Settings)) {
        let mut guard = self
            .inner
            .settings
            .write()
            .unwrap_or_else(|p| p.into_inner());
        mutate(&mut guard);
    }

    pub fn store(&self) -> RwLockReadGuard<'_, InMemoryStore> {
        self.inner.store.read().unwrap_or_else(|p| p.into_inner())
    }

    pub fn store_mut(&self) -> RwLockWriteGuard<'_, InMemoryStore> {
        self.inner.store.write().unwrap_or_else(|p| p.into_inner())
    }

    /// 给后台任务用的锁引用（不长期持有 guard）。
    pub fn store_lock(&self) -> &RwLock<InMemoryStore> {
        &self.inner.store
    }

    pub fn last_error(&self) -> Option<String> {
        self.inner
            .last_error
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn set_last_error(&self, error: Option<String>) {
        let mut guard = self
            .inner
            .last_error
            .write()
            .unwrap_or_else(|p| p.into_inner());
        *guard = error;
    }

    pub fn running(&self) -> bool {
        self.inner
            .watcher
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    /// 安装后台任务；已有任务时返回错误，避免出现两个循环抢同一个游标。
    pub fn install_watcher(&self, handle: WatcherHandle) -> AppResult<()> {
        let mut guard = self.inner.watcher.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return Err(AppError::NotReady("监听任务已在运行".to_string()));
        }
        *guard = Some(handle);
        Ok(())
    }

    /// 取走后台任务句柄（调用方负责停信号与 join）。
    pub fn take_watcher(&self) -> Option<WatcherHandle> {
        self.inner
            .watcher
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
    }

    pub fn snapshot(&self) -> AppSnapshot {
        let settings = self.settings();
        let store = self.store();
        let stats = OverviewStats {
            watched_addresses: store.addresses().len(),
            enabled_addresses: store.enabled_addresses(settings.chain_id).len(),
            events_today: store.events_today(now_ms()),
            total_events: store.total_events(),
            latest_block: store.head(settings.chain_id),
            last_event_at: store.last_event_at(),
            source: settings.source,
            chain_name: settings.chain_name.clone(),
            chain_id: settings.chain_id,
        };

        AppSnapshot {
            settings,
            chains: chain_presets(),
            stats,
            listener_running: self.running(),
            last_error: self.last_error(),
        }
    }

    pub fn addresses(&self) -> Vec<WatchedAddress> {
        self.store().addresses()
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DataSource;

    #[test]
    fn snapshot_is_populated_with_mock_seed_data() {
        let state = AppState::new();
        let snapshot = state.snapshot();
        assert_eq!(snapshot.settings.source, DataSource::Mock);
        assert_eq!(snapshot.stats.watched_addresses, 2);
        assert_eq!(snapshot.stats.enabled_addresses, 2);
        assert!(snapshot.stats.total_events >= 14, "首屏应有种子事件");
        assert!(!snapshot.listener_running);
        assert!(snapshot.last_error.is_none());
        assert_eq!(snapshot.chains.len(), 3);
    }

    #[test]
    fn settings_update_is_reflected_in_snapshot() {
        let state = AppState::new();
        state.update_settings(|settings| {
            settings.source = DataSource::Live;
            settings.chain_id = 11_155_111;
        });
        let snapshot = state.snapshot();
        assert_eq!(snapshot.settings.source, DataSource::Live);
        assert_eq!(snapshot.stats.chain_id, 11_155_111);
        // 种子地址都在主网（1），因此新链下没有启用地址
        assert_eq!(snapshot.stats.enabled_addresses, 0);
    }

    #[test]
    fn watcher_slot_accepts_only_one_task() {
        let state = AppState::new();
        let (stop, _rx) = watch::channel(false);
        let join = tauri::async_runtime::spawn(async {});
        state.install_watcher(WatcherHandle { stop, join }).unwrap();
        assert!(state.running());

        let (stop2, _rx2) = watch::channel(false);
        let join2 = tauri::async_runtime::spawn(async {});
        let err = state
            .install_watcher(WatcherHandle {
                stop: stop2,
                join: join2,
            })
            .unwrap_err();
        assert!(matches!(err, AppError::NotReady(_)));

        assert!(state.take_watcher().is_some());
        assert!(!state.running());
    }
}
