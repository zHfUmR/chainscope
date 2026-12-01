<script setup lang="ts">
import { computed } from "vue";

import EmptyState from "../components/EmptyState.vue";
import EventRow from "../components/EventRow.vue";
import SourceBadge from "../components/SourceBadge.vue";
import StatCard from "../components/StatCard.vue";
import TrendChart from "../components/TrendChart.vue";
import { metrics, state, toggleListener } from "../stores/appStore";
import { formatBlock, relativeTime } from "../utils/format";

const emit = defineEmits<{ navigate: [tab: "addresses" | "events" | "settings"] }>();

const snapshot = computed(() => state.snapshot);
const stats = computed(() => state.snapshot?.stats ?? null);
const recent = computed(() => state.events.slice(0, 8));
const running = computed(() => state.snapshot?.listenerRunning ?? false);
const isMock = computed(() => state.snapshot?.settings.source === "mock");

const rpcHost = computed(() => {
  const url = state.snapshot?.settings.rpcHttp ?? "";
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
});

/** 少于两个点时补一个 0，避免图表只画出一个孤立的圆点。 */
const ratePoints = computed(() =>
  metrics.rate.length >= 2 ? [...metrics.rate] : [0, ...metrics.rate],
);

const blockPoints = computed(() => {
  const list = metrics.block;
  if (list.length === 0) return [];
  // 只有一个采样点时复制一份，画成水平线而不是悬空的圆点
  return list.length === 1 ? [list[0], list[0]] : [...list];
});

const currentRate = computed(() => {
  const list = metrics.rate;
  return list.length > 0 ? list[list.length - 1] : 0;
});

const averageRate = computed(() => {
  if (metrics.rate.length === 0) return 0;
  const sum = metrics.rate.reduce((acc, value) => acc + value, 0);
  return Math.round(sum / metrics.rate.length);
});

function formatRateAxis(value: number): string {
  return String(Math.round(value));
}

function formatRateTip(value: number): string {
  return `${Math.round(value)} 次/分`;
}
</script>

<template>
  <div v-if="snapshot && stats" class="section-gap">
    <div class="page-header">
      <div>
        <div class="row" style="gap: 10px">
          <h1 class="page-title">总览</h1>
          <span class="chip" :class="running ? 'chip-on' : ''">
            <span class="dot" :class="running ? 'dot-on' : 'dot-off'" />
            {{ running ? "监听中" : "已停止" }}
          </span>
          <span class="chip">{{ snapshot.settings.chainName }} · {{ snapshot.settings.chainId }}</span>
        </div>
        <p class="page-desc">地址监听、事件流与网络状态一览</p>
      </div>
      <div class="row">
        <SourceBadge :source="snapshot.settings.source" />
        <button class="btn btn-primary" :disabled="state.busy" @click="toggleListener">
          <span class="dot" :class="running ? 'dot-on' : 'dot-off'" />
          {{ running ? "停止监听" : "启动监听" }}
        </button>
      </div>
    </div>

    <div v-if="isMock" class="alert alert-warn" style="margin-bottom: 0">
      <span>◐</span>
      <span>
        模拟数据源：事件由本地生成，不来自链上。
        <a href="#" @click.prevent="emit('navigate', 'settings')">切换到链上实时 →</a>
      </span>
    </div>

    <div class="kpi-grid">
      <StatCard
        label="监控地址"
        :value="String(stats.enabledAddresses)"
        :hint="`共 ${stats.watchedAddresses} 个，${stats.enabledAddresses} 个启用`"
      />
      <StatCard
        label="今日事件"
        :value="stats.eventsToday.toLocaleString('en-US')"
        :hint="`累计 ${stats.totalEvents.toLocaleString('en-US')} 条`"
      />
      <StatCard
        label="最新区块"
        :value="formatBlock(stats.latestBlock)"
        :hint="stats.lastEventAt ? `最近事件 ${relativeTime(stats.lastEventAt)}` : '暂无事件'"
      />
      <StatCard
        label="平均速率"
        :value="`${averageRate}`"
        hint="次/分 · 近 3 分钟"
      />
    </div>

    <div class="overview-grid">
      <div class="panel">
        <div class="panel-header" style="align-items: flex-start">
          <div>
            <div class="panel-title">事件速率</div>
            <div class="panel-hint">每分钟事件数 · 每 3 秒采样一次</div>
          </div>
          <div class="hero-number">
            {{ currentRate }}<span class="hero-unit">/min</span>
          </div>
        </div>
        <TrendChart
          :points="ratePoints"
          :height="212"
          :format="formatRateTip"
          :format-axis="formatRateAxis"
          start-label="3 分钟前"
        />
      </div>

      <div class="panel">
        <div class="panel-header">
          <div class="panel-title">区块高度</div>
          <span class="panel-hint">最近 {{ blockPoints.length }} 次采样</span>
        </div>

        <div class="block-value">{{ formatBlock(stats.latestBlock) }}</div>

        <div v-if="blockPoints.length" class="block-chart">
          <TrendChart :points="blockPoints" :height="76" color="#78a9ff" compact />
        </div>
        <div v-else class="block-chart placeholder">等待区块数据</div>

        <div class="kv-list">
          <div class="kv">
            <span class="kv-key">数据源</span>
            <span class="kv-value">{{ isMock ? "本地生成" : "JSON-RPC" }}</span>
          </div>
          <div class="kv">
            <span class="kv-key">节点</span>
            <span class="kv-value mono">{{ rpcHost }}</span>
          </div>
          <div class="kv">
            <span class="kv-key">采样间隔</span>
            <span class="kv-value">{{ snapshot.settings.pollIntervalMs / 1000 }}s</span>
          </div>
          <div class="kv">
            <span class="kv-key">区块跨度</span>
            <span class="kv-value">{{ snapshot.settings.maxBlockSpan }}</span>
          </div>
        </div>
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">最近事件</div>
        <button class="btn btn-sm" @click="emit('navigate', 'events')">查看全部</button>
      </div>

      <EmptyState
        v-if="recent.length === 0"
        title="暂无事件"
        description="启动监听后，新事件会实时出现在这里。"
      />
      <div v-else class="event-list">
        <EventRow v-for="event in recent" :key="event.id" :event="event" />
      </div>
    </div>
  </div>

  <div v-else class="empty">
    <div class="empty-title">{{ state.loading ? "正在加载…" : "尚未获取到应用状态" }}</div>
  </div>
</template>
