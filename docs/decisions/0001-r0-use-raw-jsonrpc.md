# ADR-0001：R0 用 reqwest 直连 JSON-RPC，而不是 Alloy

- 状态：已采纳（R0）
- 日期：2026-12-01

## 背景

手册的技术选型把 Alloy 定为链交互层。但 R0 的目标是「Tauri + Vue + Rust 可运行，
前端点一下能拿到 Rust 的结果」。此时引入 Alloy 会带来：完整 provider 抽象、
类型化的 `U256`/`Address`、feature 组合、以及一次几百个 crate 的编译。

## 决定

R0 在 `chain/rpc.rs` 里用 `reqwest` 直接发 JSON-RPC（`eth_chainId`、`eth_blockNumber`、
`eth_getLogs`），并把三个方法收敛到 `ChainSource` trait 后面。

## 理由

1. **先把抽象边界定对**：Mock 与 Live 共用同一个 trait，这个边界比某个库更重要；
2. **编译成本可控**：R0 的验证节奏是「改一点、跑一次」，编译时间直接决定学习效率；
3. **错误处理不被库掩盖**：手写一遍才能分清「传输失败 / 节点返回错误 / 解析失败」，
   换成 Alloy 之后这些仍然是同一套 `AppError` 分类；
4. **替换面被限制在一个文件**：`RpcSource` 是唯一实现，R2 换成 Alloy 时
   命令层、服务层、UI 一行都不用动。

## 代价

- 手工解析十六进制与日志结构，`u128` 截断问题（见 `docs/data-model.md` 的不支持清单）；
- 没有 ABI 解码、没有 `U256`、没有自动重试；
- `eth_getLogs` 不返回区块时间，R0 用本地接收时间近似。

## 何时改回 Alloy（R2）

当需要以下任一能力时：类型化地址与 `U256`、ABI 解码、WebSocket 订阅（`Provider::subscribe_logs`）、
多节点 failover。届时 `RpcSource` 整个被替换，`ChainSource` 语义保持。

## 备选方案

| 方案 | 未采纳原因 |
| --- | --- |
| R0 直接上 Alloy | 编译与 API 学习成本压过骨架阶段收益 |
| 用 `ethers-rs` | 已被 Alloy 取代，教程代码版本混杂，风险更高 |
| 用 `web3` crate | 同样面临版本老、类型不统一的问题 |
