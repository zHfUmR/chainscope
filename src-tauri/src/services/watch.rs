//! 监听服务：轮询驱动的事件采集。
//!
//! R0 只做「HTTP 轮询 + 幂等入库」，不做 WebSocket 订阅——这是有意的：
//! 订阅的复杂度在连接生命周期和重连补偿，等 R3/R4 有真实需求时再引入，
//! 否则骨架阶段就会被一堆重连分支淹没。
//!
//! 数据流：
//! `latest_block()` → 计算待处理区间 → `fetch_logs(range, address)`
//! → `ChainEvent::from_raw_log()` → 幂等入库 → `emit` 给前端 → 推进游标。

use std::sync::RwLock;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

use crate::chain::{ChainSource, build_source};
use crate::errors::{AppError, AppResult};
use crate::models::event::ChainEvent;
use crate::models::{Settings, now_ms};
use crate::state::{AppState, WatcherHandle};
use crate::storage::InMemoryStore;

/// 单条新事件推送给前端的频道名。
pub const EVENT_CHANNEL: &str = "chainscope://event";
/// 每轮轮询后的状态快照（前端据此刷新统计与错误提示）。
pub const STATUS_CHANNEL: &str = "chainscope://status";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusPayload {
    running: bool,
    last_error: Option<String>,
}

/// 执行一轮采集。抽成独立函数是为了能在测试里直接调用，不必启动 Tauri。
///
/// 游标语义：
/// - 无游标时从当前头部开始，**不**回填历史（历史补偿是 R4 的活）；
/// - 有游标时从 `cursor + 1` 开始，单轮最多 `max_block_span` 个区块，
///   避免公共节点因为范围过大直接拒绝 `eth_getLogs`。
pub async fn poll_once(
    source: &dyn ChainSource,
    store: &RwLock<InMemoryStore>,
    settings: &Settings,
) -> AppResult<Vec<ChainEvent>> {
    let chain_id = settings.chain_id;
    let head = source.latest_block().await?;

    {
        let mut guard = store.write().unwrap_or_else(|p| p.into_inner());
        guard.set_head(chain_id, head);
    }

    let addresses = {
        let guard = store.read().unwrap_or_else(|p| p.into_inner());
        guard.enabled_addresses(chain_id)
    };
    if addresses.is_empty() {
        return Ok(Vec::new());
    }

    let cursor = {
        let guard = store.read().unwrap_or_else(|p| p.into_inner());
        guard.cursor(chain_id)
    };
    // 首次启动（没有游标）时回看少量区块：否则 Live 模式要等到下一个事件才会出数据，
    // 界面会长时间空着。回看范围随后仍受 max_block_span 限制。
    let start = cursor
        .map(|c| c.saturating_add(1))
        .unwrap_or_else(|| head.saturating_sub(settings.initial_lookback));
    if start > head {
        return Ok(Vec::new());
    }

    let span = settings.max_block_span.max(1);
    let end = start.saturating_add(span - 1).min(head);

    let mut new_events = Vec::new();
    for watched in &addresses {
        let logs = source.fetch_logs(start, end, &watched.address).await?;
        for raw in &logs {
            let confirmations = head.saturating_sub(raw.block_number);
            let event = ChainEvent::from_raw_log(
                raw,
                chain_id,
                &watched.address,
                confirmations,
                source.kind(),
                now_ms(),
            );
            let inserted = {
                let mut guard = store.write().unwrap_or_else(|p| p.into_inner());
                guard.insert_event(event.clone())
            };
            if inserted {
                new_events.push(event);
            }
        }
    }

    {
        let mut guard = store.write().unwrap_or_else(|p| p.into_inner());
        guard.set_cursor(chain_id, end);
    }

    Ok(new_events)
}

/// 启动监听任务。数据源在启动时构造一次并跨轮复用，
/// 这样 Mock 的区块头才能连续推进，也不会每轮重建 HTTP 客户端。
pub fn spawn(app: AppHandle, state: AppState) -> AppResult<()> {
    if state.running() {
        return Err(AppError::NotReady("监听任务已在运行".to_string()));
    }
    let settings = state.settings();
    let source = build_source(&settings)?;
    let (stop_tx, stop_rx) = watch::channel(false);

    let task_state = state.clone();
    let join = tauri::async_runtime::spawn(async move {
        run(app, task_state, source, settings, stop_rx).await;
    });

    state.install_watcher(WatcherHandle {
        stop: stop_tx,
        join,
    })
}

/// 停止监听任务并等待它真正退出，避免"点了停止但后台还在跑"。
pub async fn stop(state: &AppState) -> AppResult<()> {
    let Some(handle) = state.take_watcher() else {
        return Ok(());
    };
    let _ = handle.stop.send(true);

    match tokio::time::timeout(Duration::from_secs(5), handle.join).await {
        // 任务正常结束，或已经 panic 结束，都算"已经不在运行"。
        Ok(Ok(())) | Ok(Err(_)) => Ok(()),
        Err(_) => Err(AppError::Internal(
            "监听任务在 5 秒内没有退出，可能卡在 RPC 请求上".to_string(),
        )),
    }
}

async fn run(
    app: AppHandle,
    state: AppState,
    source: Box<dyn ChainSource>,
    settings: Settings,
    mut stop: watch::Receiver<bool>,
) {
    let interval = Duration::from_millis(settings.poll_interval_ms.max(500));

    loop {
        tokio::select! {
            _ = tokio::time::sleep(interval) => {}
            changed = stop.changed() => {
                // 发送端被丢弃或已置 true，都表示该退出。
                if changed.is_err() || *stop.borrow() {
                    break;
                }
            }
        }

        match poll_once(source.as_ref(), state.store_lock(), &settings).await {
            Ok(events) => {
                state.set_last_error(None);
                for event in &events {
                    let _ = app.emit(EVENT_CHANNEL, event);
                }
                emit_status(&app, true, None);
            }
            Err(err) => {
                let message = err.to_string();
                state.set_last_error(Some(message.clone()));
                emit_status(&app, true, Some(message));
            }
        }
    }

    emit_status(&app, false, state.last_error());
}

fn emit_status(app: &AppHandle, running: bool, last_error: Option<String>) {
    let _ = app.emit(
        STATUS_CHANNEL,
        StatusPayload {
            running,
            last_error,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::MockSource;

    const ADDR: &str = "0x43f3c2464359f30025fa0374a0f080a7e24aafa8";

    fn seeded_store() -> RwLock<InMemoryStore> {
        let mut store = InMemoryStore::default();
        store.add_address(1, ADDR, "test").unwrap();
        RwLock::new(store)
    }

    /// 关闭首次回看，让"从头部开始"的语义可被单独断言。
    fn settings_without_lookback() -> Settings {
        Settings {
            initial_lookback: 0,
            ..Settings::default()
        }
    }

    #[tokio::test]
    async fn polls_from_head_then_advances_cursor() {
        let store = seeded_store();
        let source = MockSource::new(1);
        let settings = settings_without_lookback();

        let first = poll_once(&source, &store, &settings).await.unwrap();
        assert_eq!(first.len(), 1, "首轮应处理当前头部区块");

        let second = poll_once(&source, &store, &settings).await.unwrap();
        assert_eq!(second.len(), 1);

        let head = store.read().unwrap().head(1).unwrap();
        let cursor = store.read().unwrap().cursor(1).unwrap();
        assert_eq!(cursor, head);
    }

    #[tokio::test]
    async fn replays_do_not_duplicate_events() {
        let store = seeded_store();
        let source = MockSource::new(1);
        let settings = settings_without_lookback();

        let first = poll_once(&source, &store, &settings).await.unwrap();
        assert_eq!(first.len(), 1);
        let processed_block = first[0].block_number;

        // 人为把游标拨回上一轮之前，模拟"断线重连后重复补查同一段区块"
        store.write().unwrap().set_cursor(1, processed_block - 1);
        let replay = poll_once(&source, &store, &settings).await.unwrap();

        // Mock 对同一区块生成同一条事件，因此旧块被幂等键挡掉，
        // 只有新推进的那一块会产生新事件。
        assert_eq!(replay.len(), 1, "旧区块必须被幂等键挡掉");
        assert!(replay[0].block_number > processed_block);
        assert_eq!(store.read().unwrap().total_events(), 2);
    }

    #[tokio::test]
    async fn no_addresses_means_no_work() {
        let store = RwLock::new(InMemoryStore::default());
        let source = MockSource::new(1);
        let settings = Settings::default();
        let events = poll_once(&source, &store, &settings).await.unwrap();
        assert!(events.is_empty());
        assert!(store.read().unwrap().cursor(1).is_none());
    }

    #[tokio::test]
    async fn first_poll_backfills_initial_lookback() {
        let store = seeded_store();
        let source = MockSource::new(1);
        let settings = Settings {
            initial_lookback: 20,
            max_block_span: 20,
            ..Settings::default()
        };

        let events = poll_once(&source, &store, &settings).await.unwrap();
        assert_eq!(events.len(), 20, "首次启动应回看 20 个区块");
        let head = store.read().unwrap().head(1).unwrap();
        let cursor = store.read().unwrap().cursor(1).unwrap();
        assert!(cursor < head, "回看范围不应越过当前头部");
    }

    #[tokio::test]
    async fn range_is_capped_by_max_block_span() {
        let store = seeded_store();
        // 游标故意落后头部很多，验证单轮只处理 max_block_span 个区块
        store.write().unwrap().set_cursor(1, 21_000_000);
        let source = MockSource::new(1);
        let settings = Settings {
            max_block_span: 5,
            ..Settings::default()
        };

        let events = poll_once(&source, &store, &settings).await.unwrap();
        assert_eq!(events.len(), 5, "5 个区块各一条日志");

        let head = store.read().unwrap().head(1).unwrap();
        let cursor = store.read().unwrap().cursor(1).unwrap();
        assert!(cursor < head, "单轮不应追平头部");
        assert_eq!(cursor, 21_000_005);
    }
}
