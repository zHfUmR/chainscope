//! IPC 命令层（Tauri command）。
//!
//! 纪律：这一层只做三件事——参数校验、调用服务、返回模型。
//! 不写链上逻辑、不写 SQL、不持有跨 await 的锁，这样命令层永远薄且好测。

use tauri::{AppHandle, State};

use crate::chain::rpc;
use crate::errors::{AppError, AppResult};
use crate::models::{
    AppSnapshot, ChainEvent, ChainProbe, DataSource, Settings, WatchedAddress, chain_presets,
    find_preset, normalize_address,
};
use crate::services::watch;
use crate::state::AppState;

/// 首屏快照：设置 + 链列表 + 统计 + 监听状态，一次拿全。
#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> AppSnapshot {
    state.snapshot()
}

#[tauri::command]
pub fn list_addresses(state: State<'_, AppState>) -> Vec<WatchedAddress> {
    state.addresses()
}

/// 新增监控地址。链 ID 取自当前设置，避免前端各页面各传一份导致不一致。
#[tauri::command]
pub fn add_address(
    state: State<'_, AppState>,
    address: String,
    label: Option<String>,
) -> AppResult<WatchedAddress> {
    let normalized = normalize_address(&address)?;
    let label = label
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "未命名地址".to_string());
    let chain_id = state.settings().chain_id;

    let record = {
        let mut store = state.store_mut();
        store.add_address(chain_id, &normalized, &label)?
    };
    Ok(record)
}

#[tauri::command]
pub fn remove_address(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let mut store = state.store_mut();
    store.remove_address(id)
}

#[tauri::command]
pub fn set_address_enabled(
    state: State<'_, AppState>,
    id: i64,
    enabled: bool,
) -> AppResult<WatchedAddress> {
    let mut store = state.store_mut();
    store.set_enabled(id, enabled)
}

#[tauri::command]
pub fn list_events(state: State<'_, AppState>, limit: Option<usize>) -> Vec<ChainEvent> {
    let limit = limit.unwrap_or(100).clamp(1, 500);
    state.store().recent_events(limit)
}

/// 切换数据源（Mock / Live）。若监听正在运行，会先停掉旧任务再按新设置重启，
/// 否则用户会看到"切了数据源但界面没变"的假象。
#[tauri::command]
pub async fn set_data_source(
    app: AppHandle,
    state: State<'_, AppState>,
    source: DataSource,
    rpc_http: Option<String>,
    chain_id: Option<u64>,
) -> AppResult<AppSnapshot> {
    let app_state = state.inner().clone();
    let url = rpc_http.map(|u| u.trim().to_string());
    if let Some(url) = url.as_deref() {
        Settings::validate_rpc(url).map_err(AppError::Rpc)?;
    }

    let previous = app_state.settings();
    let was_running = app_state.running();
    if was_running {
        watch::stop(&app_state).await?;
    }

    app_state.update_settings(|settings| {
        settings.source = source;
        if let Some(url) = &url {
            settings.rpc_http = url.clone();
        }
        if let Some(id) = chain_id {
            settings.chain_id = id;
            if let Some(preset) = find_preset(id) {
                settings.chain_name = preset.name;
                if url.is_none() {
                    settings.rpc_http = preset.rpc_http;
                }
            }
        }
    });

    // 数据源或网络变了，旧的事件与游标就不再成立：清掉，避免 Mock 与真实链的数据混在同一张列表里。
    let current = app_state.settings();
    if current.source != previous.source || current.chain_id != previous.chain_id {
        app_state.store_mut().clear_runtime_state();
    }

    if was_running {
        watch::spawn(app, app_state.clone())?;
    }

    Ok(app_state.snapshot())
}

/// 真实 RPC 探测：不需要任何账号，填一个公共节点即可验证"真的连上了链"。
#[tauri::command]
pub async fn probe_chain(rpc_http: String) -> AppResult<ChainProbe> {
    rpc::probe(&rpc_http).await
}

#[tauri::command]
pub fn list_chains() -> Vec<crate::models::ChainPreset> {
    chain_presets()
}

#[tauri::command]
pub fn start_listener(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppSnapshot> {
    let app_state = state.inner().clone();
    watch::spawn(app, app_state.clone())?;
    Ok(app_state.snapshot())
}

#[tauri::command]
pub async fn stop_listener(state: State<'_, AppState>) -> AppResult<AppSnapshot> {
    let app_state = state.inner().clone();
    watch::stop(&app_state).await?;
    Ok(app_state.snapshot())
}
