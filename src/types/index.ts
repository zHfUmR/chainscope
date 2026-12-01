/**
 * 与 Rust 侧 `src-tauri/src/models` 一一对应的类型。
 *
 * 约定：Rust 结构体统一使用 `#[serde(rename_all = "camelCase")]`，
 * 因此这里字段名直接写 camelCase，不要在中间再做一层转换——
 * 多一层映射就意味着多一个"模型漂移"的出错点。
 */

export type DataSourceKind = "mock" | "live";

export type EventKind = "transfer" | "approval" | "contractEvent";

export type Direction = "incoming" | "outgoing" | "related" | "unknown";

export interface Settings {
  source: DataSourceKind;
  chainId: number;
  chainName: string;
  rpcHttp: string;
  pollIntervalMs: number;
  maxBlockSpan: number;
  confirmations: number;
  initialLookback: number;
}

export interface ChainPreset {
  chainId: number;
  name: string;
  nativeSymbol: string;
  rpcHttp: string;
  explorer: string;
  isTestnet: boolean;
}

export interface WatchedAddress {
  id: number;
  chainId: number;
  address: string;
  label: string;
  enabled: boolean;
  createdAt: number;
}

export interface ChainEvent {
  id: string;
  chainId: number;
  blockNumber: number;
  txHash: string;
  logIndex: number;
  contract: string;
  kind: EventKind;
  direction: Direction;
  from: string | null;
  to: string | null;
  valueDisplay: string | null;
  matchedAddress: string;
  occurredAt: number;
  confirmations: number;
  source: DataSourceKind;
}

export interface OverviewStats {
  watchedAddresses: number;
  enabledAddresses: number;
  eventsToday: number;
  totalEvents: number;
  latestBlock: number | null;
  lastEventAt: number | null;
  source: DataSourceKind;
  chainName: string;
  chainId: number;
}

export interface AppSnapshot {
  settings: Settings;
  chains: ChainPreset[];
  stats: OverviewStats;
  listenerRunning: boolean;
  lastError: string | null;
}

export interface ChainProbe {
  chainId: number;
  latestBlock: number;
  latencyMs: number;
  rpcHost: string;
}
