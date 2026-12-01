# ChainScope

EVM 链上地址与事件监控桌面工具（MVP，**只读**）。

Tauri 2 + Vue 3 + TypeScript + Rust。当前处于 **R0 工程骨架**阶段：
前端能调用 Rust、Rust 能跑监听循环、事件能入库并回推到界面；数据源可在
**Mock（离线）** 与 **Live（真实公共 RPC）** 之间一键切换。

---

## 1. 需要 Web3 账号吗？不需要

这是本项目最容易误解的一点，先讲清楚：

| 你可能以为需要的 | 实际情况 |
| --- | --- |
| 钱包 / 助记词 / 私钥 | **不需要**。只读监控不持有资产控制权，代码里没有任何签名路径 |
| Gas / 测试币 | **不需要**。不发送交易，只读取已经发生的事件 |
| Infura / Alchemy / Ankr 的 API Key | **不是必须**。公共 RPC 端点无需注册即可读取 chain_id、区块和日志 |
| 账号体系 / 登录 | **不需要**。这是本地桌面应用，没有服务端 |

链路读的是**公开数据**：任何能发 HTTP 请求的程序都能读到链上区块与日志。

预置的免 Key 端点（实测可用）：

- `https://ethereum-rpc.publicnode.com`（主网）
- `https://ethereum-sepolia-rpc.publicnode.com`（Sepolia 测试网）
- `https://base-rpc.publicnode.com`（Base）
- `https://cloudflare-eth.com`（主网，备用）

> 公共节点有速率限制、可能被限流或临时不可用，**只适合开发与验证**。
> 需要稳定配额时再换成自建节点或付费服务，届时只改设置页里的 URL。

## 2. 没有网络 / 没有账号也能看到完整界面

项目内建了 `ChainSource` 抽象，`MockSource` 会生成**结构与 `eth_getLogs` 完全一致**的
日志（同样的 `Transfer` 主题哈希、32 字节 ABI 编码的 from/to/value），因此：

- R0（骨架 + IPC）、R1（地址 CRUD）、R5（界面）可以 **100% 离线** 开发与演示；
- R3/R4 的游标推进、幂等去重、断线重放逻辑，可以用 Mock 写确定性测试；
- 唯一需要真实网络的是「证明代码真的连上了链」——即设置页的 **测试连接**
  （读 `chainId` + 最新区块），零账号成本。

Mock 数据一律带 `source: "mock"` 字段，界面顶部会显示「模拟数据」角标，
不会把假数据伪装成链上数据。

## 3. 快速开始

前置：Rust toolchain、Node.js 18+、macOS 需 Xcode Command Line Tools。

```bash
npm install
npm run tauri dev     # 启动桌面应用（首次会编译 Rust 依赖，耗时数分钟）
```

打包：

```bash
npm run tauri build
```

只调前端（浏览器里没有 Tauri IPC，页面会提示「请用 tauri dev 启动」）：

```bash
npm run dev
```

## 4. 验证命令与本次实际结果

```bash
# Rust
cd src-tauri
cargo fmt
cargo check --all-targets
cargo test                 # 单元测试，不联网
cargo test -- --ignored    # 真实 RPC 集成测试（需外网）
cargo clippy --all-targets

# 前端
npm run build              # vue-tsc 类型检查 + vite 构建
```

本仓库在 2026-12-01 的实际执行结果（不是"应该能过"）：

| 命令 | 结果 |
| --- | --- |
| `cargo fmt --check` | 通过 |
| `cargo check --all-targets` | 通过，0 warning |
| `cargo test` | **36 passed / 0 failed / 1 ignored** |
| `cargo test -- --ignored` | 通过：真实公共 RPC 返回 chain_id=1、最新区块 > 0（无需 API Key） |
| `cargo clippy --all-targets` | 0 warning |
| `npm run build` | 通过：`vue-tsc` 无类型错误，产物 90 kB JS / 7 kB CSS |
| `npm run tauri dev` | 窗口启动、Vite 1420 返回 200、进程常驻无 panic |

未验证项（诚实说明）：受当前环境限制无法截图，因此**界面渲染效果未经人眼确认**；
建议第一次运行时自行看一眼总览页与事件推送。

## 5. 目录结构

```
chainscope/
├── src/                      # Vue 3 前端
│   ├── components/           # StatCard / EventRow / SourceBadge / EmptyState
│   ├── pages/                # 总览 / 地址 / 事件 / 设置
│   ├── services/api.ts       # 唯一直接调用 Tauri IPC 的地方
│   ├── stores/appStore.ts    # 极简响应式状态 + action
│   ├── types/                # 与 Rust 模型一一对应
│   ├── utils/format.ts
│   └── styles/theme.css
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs            # Builder、命令注册、状态注入
│   │   ├── state.rs          # AppState：锁与后台任务句柄
│   │   ├── commands/         # IPC 入口（只做校验 + 转发）
│   │   ├── services/watch.rs # 轮询、幂等入库、事件推送
│   │   ├── chain/            # ChainSource trait + Mock + RPC
│   │   ├── storage/          # R0 内存仓库（R1 换 SQLx）
│   │   ├── models/           # 领域模型
│   │   └── errors/           # AppError + 面向用户的错误文案
│   └── Cargo.toml
├── docs/
│   ├── architecture.md
│   ├── data-model.md
│   └── decisions/
└── AGENTS.md
```

## 6. 当前能力与明确的边界

已实现：

- Tauri 2 + Vue 3 + Rust 骨架，`invoke` 双向打通；
- 地址增删改查（内存）、唯一约束、地址格式校验；
- Mock / Live 数据源切换；Live 用 JSON-RPC 读 `eth_chainId` / `eth_blockNumber` / `eth_getLogs`；
- 轮询监听：区块游标推进、按跨度截断、幂等入库、事件实时推送到前端；
- 总览统计、事件列表与筛选、连接探测与错误提示。

**未实现（不要当成已完成）**：

- SQLite 持久化（重启后数据丢失）——R1；
- WebSocket 订阅、断线重连与历史补偿——R3 / R4；
- 区块重组处理、确认数策略——R4；
- 桌面通知、安装包与打包验证——R5 / R6；
- ENS 解析、EIP-55 校验和、多链同时监听。

## 7. 路线图

| 阶段 | 目标 | 状态 |
| --- | --- | --- |
| R0 | Tauri + Vue + Rust 骨架可运行 | ✅ |
| R1 | SQLite 持久化 + 地址 CRUD | 待做 |
| R2 | Alloy Provider 接入（替换 reqwest 直连） | 待做 |
| R3 | 事件订阅 | 待做 |
| R4 | 断线补偿、幂等、reorg 策略 | 待做 |
| R5 | 交易列表、详情、桌面通知 | 待做 |
| R6 | 日志、配置、打包、故障测试 | 待做 |
