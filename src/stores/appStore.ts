/**
 * 极简全局状态（不引入 Pinia：目前只有一个页面级数据源，
 * 引入状态库反而多一层要看的东西）。
 *
 * 所有 action 都封装在这里，页面只负责渲染和触发，方便以后换成
 * 路由 + 多窗口时复用同一套调用。
 */
import { reactive } from "vue";

import { api, isTauri, toErrorMessage } from "../services/api";
import type { AppSnapshot, ChainEvent, DataSourceKind, WatchedAddress } from "../types";

interface AppStore {
  snapshot: AppSnapshot | null;
  addresses: WatchedAddress[];
  events: ChainEvent[];
  loading: boolean;
  error: string | null;
  busy: boolean;
}

export const state = reactive<AppStore>({
  snapshot: null,
  addresses: [],
  events: [],
  loading: true,
  error: null,
  busy: false,
});

/**
 * 首页趋势图的数据缓冲。
 *
 * 前端自己维护一个定长环形缓冲，而不是让 Rust 每次算完再传：
 * 图表只需要「最近 N 次采样的结果」，历史点留在前端即可，
 * 后端因此不用关心展示窗口，也避免每帧多一次 IPC 往返。
 */
export interface MetricsState {
  /** 每分钟事件数采样序列，每 3s 一个点。 */
  rate: number[];
  /** 最新区块高度序列。 */
  block: number[];
}

const METRIC_CAP = 60;
const RATE_WINDOW_MS = 60_000;

export const metrics = reactive<MetricsState>({ rate: [], block: [] });

/** 采样一次：速率按"最近 60 秒内的事件数"计算，区块取最新高度。 */
export function sampleMetrics(): void {
  const now = Date.now();
  const rate = state.events.filter((event) => now - event.occurredAt <= RATE_WINDOW_MS).length;
  metrics.rate.push(rate);
  if (metrics.rate.length > METRIC_CAP) metrics.rate.shift();

  const block = state.snapshot?.stats.latestBlock;
  if (block !== null && block !== undefined) {
    metrics.block.push(block);
    if (metrics.block.length > METRIC_CAP) metrics.block.shift();
  }
}

const NOT_IN_TAURI =
  "当前页面不在 Tauri 窗口中运行，无法调用 Rust 命令。请用 `npm run tauri dev` 启动桌面应用。";

export async function refreshSnapshot(): Promise<void> {
  if (!isTauri()) {
    state.loading = false;
    state.error = NOT_IN_TAURI;
    return;
  }
  try {
    state.snapshot = await api.getSnapshot();
    state.error = null;
    sampleMetrics();
  } catch (error) {
    state.error = toErrorMessage(error);
  } finally {
    state.loading = false;
  }
}

export async function refreshAddresses(): Promise<void> {
  if (!isTauri()) return;
  try {
    state.addresses = await api.listAddresses();
  } catch (error) {
    state.error = toErrorMessage(error);
  }
}

export async function refreshEvents(limit = 100): Promise<void> {
  if (!isTauri()) return;
  try {
    state.events = await api.listEvents(limit);
  } catch (error) {
    state.error = toErrorMessage(error);
  }
}

export async function refreshAll(): Promise<void> {
  await Promise.all([refreshSnapshot(), refreshAddresses(), refreshEvents()]);
  sampleMetrics();
}

/** 实时事件：按幂等键去重后再插到最前面，和 Rust 侧的入库语义保持一致。 */
export function prependEvent(event: ChainEvent): void {
  if (state.events.some((e) => e.id === event.id)) return;
  state.events = [event, ...state.events].slice(0, 200);
}

export async function toggleListener(): Promise<void> {
  if (!state.snapshot) return;
  state.busy = true;
  try {
    state.snapshot = state.snapshot.listenerRunning
      ? await api.stopListener()
      : await api.startListener();
    state.error = null;
  } catch (error) {
    state.error = toErrorMessage(error);
  } finally {
    state.busy = false;
  }
}

export async function switchSource(
  source: DataSourceKind,
  rpcHttp?: string,
  chainId?: number,
): Promise<void> {
  state.busy = true;
  try {
    state.snapshot = await api.setDataSource(source, rpcHttp, chainId);
    state.error = null;
    await refreshAll();
  } catch (error) {
    state.error = toErrorMessage(error);
  } finally {
    state.busy = false;
  }
}

export async function addAddress(address: string, label: string): Promise<boolean> {
  try {
    await api.addAddress(address, label);
    await Promise.all([refreshAddresses(), refreshSnapshot()]);
    return true;
  } catch (error) {
    state.error = toErrorMessage(error);
    return false;
  }
}

export async function removeAddress(id: number): Promise<void> {
  try {
    await api.removeAddress(id);
    await Promise.all([refreshAddresses(), refreshSnapshot()]);
  } catch (error) {
    state.error = toErrorMessage(error);
  }
}

export async function setAddressEnabled(id: number, enabled: boolean): Promise<void> {
  try {
    await api.setAddressEnabled(id, enabled);
    await Promise.all([refreshAddresses(), refreshSnapshot()]);
  } catch (error) {
    state.error = toErrorMessage(error);
  }
}

export function dismissError(): void {
  state.error = null;
}
