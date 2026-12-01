# 数据模型（R0 为内存结构，R1 映射为 SQLite 表）

字段命名：Rust 用 `snake_case`，对外序列化用 `camelCase`（`#[serde(rename_all)]`）。
下表给出未来表结构，方便 R1 直接写迁移。

## chains（R0 为常量表 `chain_presets()`）

| 列 | 类型 | 说明 |
| --- | --- | --- |
| chain_id | INTEGER PK | EVM chain id，如 1 / 11155111 |
| name | TEXT | 展示名 |
| native_symbol | TEXT | ETH |
| rpc_http | TEXT | 无 Key 公共端点，禁止写入带 token 的 URL |
| explorer | TEXT | 区块浏览器根地址 |
| is_testnet | INTEGER | 0 / 1 |

## watched_addresses

| 列 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK AUTOINCREMENT | |
| chain_id | INTEGER | |
| address | TEXT | **小写归一化**后存储 |
| label | TEXT | 备注，空时落为「未命名地址」 |
| enabled | INTEGER | 停用后不再查询，但保留历史 |
| created_at | INTEGER | 毫秒时间戳 |

约束：`UNIQUE(chain_id, address)`。
R0 里由 `InMemoryStore::add_address` 做大小写无关的比较实现同一语义。

## blocks_cursor

| 列 | 类型 | 说明 |
| --- | --- | --- |
| chain_id | INTEGER PK | |
| last_processed_block | INTEGER | 已处理的最高区块；下一轮从 +1 开始 |

R0 说明：无游标时**从当前头部开始**，不回填历史（回填属于 R4 的历史补偿）。

## chain_events

| 列 | 类型 | 说明 |
| --- | --- | --- |
| id | TEXT PK | `{chain_id}:{tx_hash}:{log_index}`，与唯一约束等价 |
| chain_id | INTEGER | |
| block_number | INTEGER | |
| tx_hash | TEXT | |
| log_index | INTEGER | 同一交易内的日志序号 |
| contract | TEXT | 发出日志的合约地址（小写） |
| kind | TEXT | `transfer` / `approval` / `contractEvent` |
| direction | TEXT | `incoming` / `outgoing` / `related` / `unknown` |
| from_addr | TEXT NULL | 解码自 topics[1] |
| to_addr | TEXT NULL | 解码自 topics[2] |
| value_raw | TEXT NULL | 原始 32 字节整数的十进制串（R0 未存，建议 R1 补） |
| value_display | TEXT NULL | 已按精度格式化，如 `1,700 USDC` |
| matched_address | TEXT | 触发该事件的监控地址 |
| occurred_at | INTEGER | 毫秒时间戳 |
| confirmations | INTEGER | 入库时的确认数快照 |

约束：`UNIQUE(chain_id, tx_hash, log_index)`；索引 `(matched_address, block_number DESC)`。

## notifications（R5 才需要）

| 列 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | |
| event_id | TEXT FK | |
| channel | TEXT | `desktop` / `in_app` |
| status | TEXT | `pending` / `sent` / `failed` |
| attempts | INTEGER | 重试次数 |
| created_at | INTEGER | |

## 解析规则（R0 已实现，见 `models/event.rs`）

- `topics[0] == 0xddf2…3b3ef` → `Transfer`；`0x8c5b…b925` → `Approval`；其余 → `ContractEvent`（**不丢弃**）。
- 地址取自 `topics[1]` / `topics[2]` 的后 20 字节。
- 金额取自 `data` 的最后一个 32 字节字（u128），按已知代币精度格式化；
  未知合约按 18 位、符号 `tokens` 处理。
- 方向：`to == 监控地址` → 转入；`from == 监控地址` → 转出；否则「相关」。

## 明确不支持（写下来防止以后误用）

- uint256 超过 u128 的极值金额（会溢出截断）——R2 接 Alloy 后改用 `U256`；
- EIP-55 校验和、ENS 名称；
- 代理合约的 ABI 全量解码、内部交易（trace）。
