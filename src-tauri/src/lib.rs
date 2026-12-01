//! ChainScope —— EVM 链上地址与事件监控（MVP，只读）。
//!
//! 分层：
//! `commands`（IPC 入口） → `services`（业务调度） → `chain`（数据源） / `storage`（持久化）
//! 模型与错误在 `models` / `errors`，状态在 `state`。
//!
//! 安全边界（手册 03 节）：不生成、不导入、不存储私钥，不签名，不发交易。

mod chain;
mod commands;
mod errors;
mod models;
mod services;
mod state;
mod storage;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::list_addresses,
            commands::add_address,
            commands::remove_address,
            commands::set_address_enabled,
            commands::list_events,
            commands::set_data_source,
            commands::probe_chain,
            commands::list_chains,
            commands::start_listener,
            commands::stop_listener,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
