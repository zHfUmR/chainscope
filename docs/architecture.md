# 架构说明（R0）

## 1. 分层

```
┌────────────────────────── Vue 3 ──────────────────────────┐
│ pages/  components/   ← 只负责渲染与交互                     │
│ stores/appStore.ts    ← 页面级状态 + action                 │
│ services/api.ts       ← 唯一直接调用 IPC 的地方              │
└───────────────────────────┬───────────────────────────────┘
                            │ invoke / emit
┌───────────────────────────▼───────────────────────────────┐
│ commands/            参数校验 + 转发，不写业务              │
├───────────────────────────────────────────────────────────┤
│ services/watch.rs    轮询调度、游标推进、幂等入库、事件推送   │
├──────────────────────────────┬────────────────────────────┤
│ chain/ (ChainSource trait)   │ storage/ (InMemoryStore)    │
│   ├─ mock.rs  ← 离线确定性   │  地址唯一约束               │
│   └─ rpc.rs   ← JSON-RPC     │  事件幂等键 + 游标          │
└──────────────────────────────┴────────────────────────────┘
```

为什么把 `chain` 和 `storage` 都放在 `services` 下面：**方向单一**。
命令层永远不知道数据是从 Mock 还是节点来的，服务层永远不知道 UI 长什么样。
R1 换 SQLite、R2 换 Alloy 时，改动都被关在一个模块里。

## 2. 调用链：启动监听

```
OverviewPage.vue 点击「启动监听」
  → api.startListener()
  → #[tauri::command] start_listener
  → watch::spawn(app, state)
      ├─ build_source(&settings)        // Mock 或 Live，构造一次
      ├─ tokio::spawn(run(...))         // 后台任务
      └─ state.install_watcher(handle)  // 记录 stop 信号 + JoinHandle
  ← 返回 AppSnapshot（含 listenerRunning）
```

后台循环：

```
loop {
  select! { sleep(interval) | stop.changed() }
  poll_once(source, store, settings).await
    ├─ source.latest_block()            → 更新 head
    ├─ 计算 [cursor+1, min(head, cursor+span)]
    ├─ for 每个启用地址: source.fetch_logs(range, addr)
    ├─ ChainEvent::from_raw_log(...)    → 解析 topic/data、判定方向
    ├─ store.insert_event(ev)           → 幂等键去重，重复则丢弃
    ├─ store.set_cursor(chain, end)
    └─ app.emit("chainscope://event", ev) / emit("chainscope://status", …)
}
```

前端 `listen("chainscope://event")` 收到后 `prependEvent()`，与 Rust 侧同样的
`id` 去重规则，保证两边一致。

## 3. 并发模型

| 数据 | 锁 | 为什么 |
| --- | --- | --- |
| `settings` | `std::sync::RwLock` | 临界区只做结构体拷贝，不 `.await` |
| `store` | `std::sync::RwLock` | 同上；命令与后台任务共享 |
| `watcher` | `std::sync::Mutex<Option<…>>` | 只做句柄交接，不承载数据 |

三条纪律：

1. **持锁不 await**：`std::sync` 的守卫不是 `Send`，跨 await 持有会让 future 不可 Send，
   编译器会报错——这是 Rust 帮我们拦住的一类死锁。
2. **停止要能等**：`stop()` 先 `take_watcher()` 拿到句柄，再发信号、再 `timeout(5s)` join，
   确保「点了停止，后台真的停了」。只置个 bool 不管 join 是常见泄漏点。
3. **启动要幂等**：`install_watcher` 在已有任务时返回错误，避免两个循环同时推进同一个游标。

## 4. 错误传播

`AppError`（`thiserror`）→ 命令层 `Result<T, AppError>` → 实现 `Serialize` 后
前端 `invoke` 的 reject 收到**可读中文**。分了三类，因为处理方式完全不同：

- `Rpc` / `RpcResponse`：网络或节点拒绝，用户该换端点或降低频率；
- `Decode`：返回结构不符合预期，通常是节点实现差异或我们解析有 bug；
- `InvalidAddress` / `DuplicateAddress`：用户输入问题，界面就地提示。

R0 里 `last_error` 会持久到状态并在总览/侧栏展示，不会静默丢错误。

## 5. 已知的取舍

| 取舍 | 原因 | 何时改 |
| --- | --- | --- |
| 内存存储，重启丢数据 | 先验证 IPC 链路，R1 再上 SQLite | R1 |
| 用 reqwest 直连 JSON-RPC，不用 Alloy | 依赖更少、编译更快，先把 async/错误处理写对 | R2 |
| 只轮询，不订阅 | 订阅的复杂度在连接生命周期与补偿，骨架阶段会被淹没 | R3 / R4 |
| 单链监听 | 多链需要每个链独立的游标与任务，R0 不值得 | R4 之后 |
| Mock 首次运行自动播种示例地址与事件 | 让首屏不是空的；所有数据带 `source: mock` 标注 | 保留，但可在 R1 改为只在空库时播种 |

## 6. 下一阶段（R1）的落点

1. `storage` 换成 `sqlx::SqlitePool`，方法签名保持现在这套（`add_address` / `insert_event` / `cursor`）；
2. 迁移文件加入 `UNIQUE(chain_id, address)` 与 `UNIQUE(chain_id, tx_hash, log_index)`；
3. `AppState` 里的 `RwLock<InMemoryStore>` 换成持有 `SqlitePool`（连接池自身是 `Send + Sync`）；
4. `poll_once` 的入库改成事务内的 `INSERT OR IGNORE`，用影响行数代替 `bool` 判定是否新事件。
