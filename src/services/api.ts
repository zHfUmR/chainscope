/**
 * Tauri IPC 封装。
 *
 * 只有这一层直接 import `@tauri-apps/api`，页面和组件都调 `api.*`。
 * 好处：以后加日志、加超时、改成 HTTP 后端时只改这个文件。
 */
import { invoke } from "@tauri-apps/api/core";

import type {
  AppSnapshot,
  ChainEvent,
  ChainPreset,
  ChainProbe,
  DataSourceKind,
  WatchedAddress,
} from "../types";

export const api = {
  getSnapshot: () => invoke<AppSnapshot>("get_snapshot"),

  listAddresses: () => invoke<WatchedAddress[]>("list_addresses"),

  addAddress: (address: string, label: string) =>
    invoke<WatchedAddress>("add_address", { address, label }),

  removeAddress: (id: number) => invoke<void>("remove_address", { id }),

  setAddressEnabled: (id: number, enabled: boolean) =>
    invoke<WatchedAddress>("set_address_enabled", { id, enabled }),

  listEvents: (limit = 100) => invoke<ChainEvent[]>("list_events", { limit }),

  listChains: () => invoke<ChainPreset[]>("list_chains"),

  setDataSource: (source: DataSourceKind, rpcHttp?: string, chainId?: number) =>
    invoke<AppSnapshot>("set_data_source", { source, rpcHttp, chainId }),

  probeChain: (rpcHttp: string) => invoke<ChainProbe>("probe_chain", { rpcHttp }),

  startListener: () => invoke<AppSnapshot>("start_listener"),

  stopListener: () => invoke<AppSnapshot>("stop_listener"),
};

/** 把 Tauri 的错误（我们的 AppError 序列化成字符串）转成可展示文本。 */
export function toErrorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

/** 是否运行在 Tauri 窗口内（纯浏览器 `npm run dev` 时没有 IPC）。 */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
