<script setup lang="ts">
import { computed } from "vue";

import EmptyState from "../components/EmptyState.vue";
import EventRow from "../components/EventRow.vue";
import SourceBadge from "../components/SourceBadge.vue";
import StatCard from "../components/StatCard.vue";
import { state, toggleListener } from "../stores/appStore";
import { formatBlock, relativeTime } from "../utils/format";

const emit = defineEmits<{ navigate: [tab: "addresses" | "events" | "settings"] }>();

const snapshot = computed(() => state.snapshot);
const stats = computed(() => state.snapshot?.stats ?? null);
const recent = computed(() => state.events.slice(0, 8));
const running = computed(() => state.snapshot?.listenerRunning ?? false);
const rpcHost = computed(() => {
  const url = state.snapshot?.settings.rpcHttp ?? "";
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
});
</script>

<template>
  <div v-if="snapshot && stats" class="section-gap">
    <div class="page-header">
      <div>
        <h1 class="page-title">总览</h1>
        <p class="page-desc">
          {{ snapshot.settings.chainName }} · chain_id {{ snapshot.settings.chainId }} ·
          {{ rpcHost }}
        </p>
      </div>
      <div class="row">
        <SourceBadge :source="snapshot.settings.source" />
        <button class="btn" :disabled="state.busy" @click="toggleListener">
          <span class="dot" :class="running ? 'dot-on' : 'dot-off'" />
          {{ running ? "停止监听" : "启动监听" }}
        </button>
      </div>
    </div>

    <div v-if="snapshot.settings.source === 'mock'" class="alert alert-warn">
      <span>⚠</span>
      <span>
        当前使用<strong>模拟数据源</strong>：区块与事件由 Rust 本地生成，结构与
        <code>eth_getLogs</code> 一致，但<strong>不来自真实链上</strong>。用于离线演示与开发；真实链路请到
        <a href="#" @click.prevent="emit('navigate', 'settings')">网络设置</a> 切到「链上实时」。
      </span>
    </div>

    <div class="stat-grid">
      <StatCard
        label="监控地址"
        :value="String(stats.enabledAddresses)"
        :hint="`共 ${stats.watchedAddresses} 个，启用 ${stats.enabledAddresses} 个`"
      />
      <StatCard
        label="今日事件"
        :value="String(stats.eventsToday)"
        :hint="`累计 ${stats.totalEvents} 条（UTC 零点口径）`"
      />
      <StatCard
        label="最新区块"
        :value="formatBlock(stats.latestBlock)"
        :hint="stats.lastEventAt ? `最近事件 ${relativeTime(stats.lastEventAt)}` : '尚无事件'"
      />
      <StatCard
        label="监听状态"
        :value="running ? '运行中' : '已停止'"
        :hint="`${snapshot.settings.pollIntervalMs / 1000}s 轮询 · 每轮最多 ${snapshot.settings.maxBlockSpan} 块`"
      />
    </div>

    <div class="grid-2">
      <div class="panel">
        <div class="panel-header">
          <div class="panel-title">最近事件</div>
          <button class="btn btn-sm" @click="emit('navigate', 'events')">查看全部</button>
        </div>

        <EmptyState
          v-if="recent.length === 0"
          title="还没有事件"
          description="启动监听后，Rust 会按游标拉取日志并入库；也可以在地址页添加监控地址。"
        />
        <div v-else class="event-list">
          <EventRow v-for="event in recent" :key="event.id" :event="event" />
        </div>
      </div>

      <div class="panel">
        <div class="panel-header">
          <div class="panel-title">运行参数</div>
          <span class="panel-hint">来自 Rust 内存状态</span>
        </div>

        <table class="table">
          <tbody>
            <tr>
              <td class="muted">数据源</td>
              <td>{{ snapshot.settings.source === "mock" ? "Mock（本地生成）" : "Live（JSON-RPC）" }}</td>
            </tr>
            <tr>
              <td class="muted">网络</td>
              <td>{{ snapshot.settings.chainName }}</td>
            </tr>
            <tr>
              <td class="muted">RPC</td>
              <td class="mono">{{ rpcHost }}</td>
            </tr>
            <tr>
              <td class="muted">轮询间隔</td>
              <td>{{ snapshot.settings.pollIntervalMs }} ms</td>
            </tr>
            <tr>
              <td class="muted">单轮区块跨度</td>
              <td>{{ snapshot.settings.maxBlockSpan }} 块</td>
            </tr>
            <tr>
              <td class="muted">确认数阈值</td>
              <td>{{ snapshot.settings.confirmations }}</td>
            </tr>
          </tbody>
        </table>

        <div class="panel-hint" style="margin-top: 14px">
          R0 只做轮询 + 幂等入库；WebSocket 订阅与断线补偿在 R3 / R4。
        </div>
      </div>
    </div>
  </div>

  <div v-else class="empty">
    <div class="empty-title">{{ state.loading ? "正在加载…" : "还没有拿到应用状态" }}</div>
  </div>
</template>
