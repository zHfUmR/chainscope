import type { Direction, EventKind } from "../types";

export function shortAddress(address: string | null | undefined, head = 6, tail = 4): string {
  if (!address) return "—";
  if (address.length <= head + tail + 3) return address;
  return `${address.slice(0, head)}…${address.slice(-tail)}`;
}

export function shortHash(hash: string): string {
  return shortAddress(hash, 8, 6);
}

/** 相对时间：中文习惯，避免在列表里塞完整时间戳。 */
export function relativeTime(timestamp: number | null | undefined): string {
  if (!timestamp) return "—";
  const diff = Date.now() - timestamp;
  if (diff < 0) return "刚刚";
  const minute = 60_000;
  if (diff < minute) return "刚刚";
  if (diff < 60 * minute) return `${Math.floor(diff / minute)} 分钟前`;
  if (diff < 24 * 60 * minute) return `${Math.floor(diff / (60 * minute))} 小时前`;
  return `${Math.floor(diff / (24 * 60 * minute))} 天前`;
}

export function absoluteTime(timestamp: number | null | undefined): string {
  if (!timestamp) return "—";
  return new Date(timestamp).toLocaleString("zh-CN", { hour12: false });
}

export function formatBlock(block: number | null | undefined): string {
  if (block === null || block === undefined) return "—";
  return block.toLocaleString("en-US");
}

export const eventKindLabel: Record<EventKind, string> = {
  transfer: "Transfer",
  approval: "Approval",
  contractEvent: "合约事件",
};

export const directionLabel: Record<Direction, string> = {
  incoming: "转入",
  outgoing: "转出",
  related: "相关",
  unknown: "未知",
};

export const directionArrow: Record<Direction, string> = {
  incoming: "↓",
  outgoing: "↑",
  related: "•",
  unknown: "?",
};
