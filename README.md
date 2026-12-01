<div align="center">

<img src="docs/assets/logo.svg" width="88" height="88" alt="ChainScope" />

# ChainScope

**EVM 链上地址与事件监控 · 桌面客户端**

添加一个地址，它发生的转账与合约事件会实时出现在你的桌面上。

只读 · 本地优先 · 无需注册

[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.100-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Vue](https://img.shields.io/badge/Vue-3.5-42B883?logo=vue.js&logoColor=white)](https://vuejs.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-6-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org)
[![Platform](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-1f2432)](#)
[![Status](https://img.shields.io/badge/status-alpha-ffbd75)](#)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#许可)

</div>

---

ChainScope 是一个本地运行的 EVM 链上监控工具。它不做钱包、不签名、不发交易，
只做一件事：把你关心的地址上发生的事，实时、可读地摆在你面前。

## 特性

- **地址监控** — 添加任意 EVM 地址并备注，启停、删除即时生效，同一网络内自动去重。
- **实时事件流** — 轮询新区块并按区块区间拉取日志，转账方向、金额、区块号实时入库。
- **趋势视图** — 事件速率与区块高度的实时曲线，悬停可查看任意采样点的数值。
- **双数据源** — 本地模拟 与 真实 RPC 一键切换；离线、无账号也能完整使用。
- **本地执行** — 所有数据只在本机内存中流转，不上传、不注册、不采集。
- **只读边界** — 不生成或存储私钥，不构造交易，代码中不存在签名路径。

## 界面

![ChainScope 总览页](docs/assets/overview.png)

<sub>总览页：事件速率、区块高度与最近事件。图为本地模拟数据源，用于离线演示。</sub>

## 快速开始

前置：Rust toolchain、Node.js 18+、macOS 需 Xcode Command Line Tools。

```bash
git clone https://github.com/zHfUmR/chainscope.git
cd chainscope
npm install
npm run tauri dev
```

打包：

```bash
npm run tauri build
```

## 数据源

| 模式 | 说明 | 依赖 |
| --- | --- | --- |
| Mock | 本地生成与 `eth_getLogs` 同构的日志，结果可复现 | 无网络、无账号 |
| Live | 通过 HTTPS 直连 JSON-RPC 节点读取真实区块与日志 | 一个可访问的 RPC 端点 |

内置的公共端点均为免注册节点：

| 网络 | Chain ID | 端点 |
| --- | --- | --- |
| Ethereum Mainnet | 1 | `https://ethereum-rpc.publicnode.com` |
| Sepolia Testnet | 11155111 | `https://ethereum-sepolia-rpc.publicnode.com` |
| Base Mainnet | 8453 | `https://base-rpc.publicnode.com` |

在「网络设置」里可以换成任意 HTTP RPC，包括自建节点或付费服务。
公共节点存在速率限制；采样间隔与单轮区块跨度可在配置中调整。

## 架构

```mermaid
flowchart LR
  UI[Vue 3 界面] -->|invoke| CMD[commands<br/>参数校验]
  CMD --> SVC[services/watch<br/>轮询 · 游标 · 去重]
  SVC --> SRC{ChainSource}
  SRC --> MOCK[MockSource<br/>本地生成]
  SRC --> RPC[RpcSource<br/>JSON-RPC]
  SVC --> STORE[(InMemoryStore)]
  SVC -->|emit| UI
```

核心是 `ChainSource` 抽象：Mock 与真实节点实现同一组方法，上层业务、命令与界面都不感知数据来源。
事件以 `{chain_id}:{tx_hash}:{log_index}` 作为幂等键，重复补查不会产生重复记录。

| 层 | 位置 | 职责 |
| --- | --- | --- |
| 界面 | `src/` | 页面、组件、状态、IPC 封装 |
| 命令 | `src-tauri/src/commands/` | 参数校验与转发 |
| 服务 | `src-tauri/src/services/` | 轮询调度、游标推进、幂等入库、事件推送 |
| 链交互 | `src-tauri/src/chain/` | 数据源抽象、Mock、JSON-RPC |
| 存储 | `src-tauri/src/storage/` | 地址与事件仓库 |

更细的说明见 [docs/architecture.md](docs/architecture.md) 与 [docs/data-model.md](docs/data-model.md)。

## 目录结构

```
chainscope/
├── src/                      # Vue 3 + TypeScript
│   ├── components/           # 图表、事件行、指标卡
│   ├── pages/                # 总览 / 地址 / 事件 / 设置
│   ├── services/api.ts       # Tauri IPC 封装
│   ├── stores/appStore.ts    # 状态与动作
│   └── styles/theme.css
├── src-tauri/src/            # Rust
│   ├── chain/  commands/  services/
│   ├── storage/  models/  errors/
│   └── state.rs
├── docs/                     # 架构、数据模型、路线图、决策记录
└── AGENTS.md                 # 协作约定
```

## 开发

```bash
# Rust
cd src-tauri
cargo fmt
cargo check --all-targets
cargo test                 # 单元测试，不联网
cargo clippy --all-targets

# 前端
npm run build              # vue-tsc 类型检查 + vite 构建
```

真实 RPC 的集成测试需要外网，默认忽略：

```bash
cd src-tauri && cargo test -- --ignored
```

## 数据与隐私

- 应用不联网上传任何数据，事件与地址仅保存在本机。
- 不读取、不生成、不存储私钥；不发起签名与交易。
- RPC 地址仅用于出站请求，不会被记录到日志。

## 使用边界

ChainScope 是只读的链上数据浏览工具，请在这样的前提下使用：

- **只读** — 不生成或存储私钥，不签名，不发送交易，不托管任何资产。
- **不构成投资建议** — 界面中的数据、趋势与统计只反映已发生的链上事件，不构成任何投资、财务或法律建议。
- **不提供交易功能** — 不做交易撮合、兑换、跟单、抢跑，也不推送买卖信号。
- **遵守 RPC 服务商条款** — 公共节点存在速率限制与使用约束；大用量或商业使用请改用自建节点或已获授权的服务。
- **尊重隐私** — 链上地址是假名标识，请勿将其与自然人身份关联，或用于跟踪、骚扰他人。

## 路线图

| 阶段 | 内容 | 状态 |
| --- | --- | --- |
| Phase 0 | 骨架：IPC、双数据源、事件入库、趋势图 | 已完成 |
| Phase 1 | 本地持久化：SQLite、迁移、重启恢复 | 计划中 |
| Phase 2 | Alloy 接入：类型化地址与 `U256`、ABI 解码 | 计划中 |
| Phase 3 | 订阅、断线补偿、区块重组处理 | 计划中 |
| Phase 4 | 规则与桌面通知 | 计划中 |
| Phase 5 | 签名、安装包、自动更新、CI | 计划中 |
| Phase 6 | 多链与可观测性 | 待评估 |

每个阶段的交付物、验收方式与风险见 [docs/roadmap.md](docs/roadmap.md)。

## 已知限制

- 事件与配置保存在内存中，重启后清空。
- 当前为轮询采集，尚未使用 WebSocket 订阅。
- 单网络监听，尚未支持多链并行。
- 事件金额以 `u128` 解析，超出该范围的极值会被截断。

## 许可

本项目采用双许可，任选其一：

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)

除非你另有明确说明，否则按 Apache-2.0 提交的任何贡献都将同时按上述双许可授权。
