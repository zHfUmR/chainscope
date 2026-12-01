<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";

import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import AddressesPage from "./pages/AddressesPage.vue";
import EventsPage from "./pages/EventsPage.vue";
import OverviewPage from "./pages/OverviewPage.vue";
import SettingsPage from "./pages/SettingsPage.vue";
import { isTauri } from "./services/api";
import { dismissError, prependEvent, refreshAll, refreshSnapshot, state } from "./stores/appStore";
import type { ChainEvent } from "./types";

type Tab = "overview" | "addresses" | "events" | "settings";

const tabs: { key: Tab; icon: string; label: string }[] = [
  { key: "overview", icon: "▣", label: "总览" },
  { key: "addresses", icon: "◉", label: "地址监控" },
  { key: "events", icon: "⇄", label: "交易记录" },
  { key: "settings", icon: "⚙", label: "网络设置" },
];

const tab = ref<Tab>("overview");
const unlisteners: UnlistenFn[] = [];

onMounted(async () => {
  await refreshAll();
  if (!isTauri()) return;

  unlisteners.push(
    await listen<ChainEvent>("chainscope://event", (event) => {
      prependEvent(event.payload);
    }),
  );
  unlisteners.push(
    await listen<{ running: boolean; lastError: string | null }>("chainscope://status", () => {
      // 每轮轮询后刷新统计；事件本身走上面的 event 频道，避免重复拉列表。
      void refreshSnapshot();
    }),
  );
});

onUnmounted(() => {
  for (const off of unlisteners) off();
  unlisteners.length = 0;
});
</script>

<template>
  <div class="app-shell">
    <aside class="sidebar">
      <div class="brand">
        <div class="brand-title">◈ ChainScope</div>
        <div class="brand-sub">EVM Monitor · R0</div>
      </div>

      <nav class="nav">
        <button
          v-for="item in tabs"
          :key="item.key"
          class="nav-item"
          :class="{ active: tab === item.key }"
          @click="tab = item.key"
        >
          <span class="nav-icon">{{ item.icon }}</span>
          <span>{{ item.label }}</span>
          <span v-if="item.key === 'events' && state.events.length" class="nav-badge">
            {{ state.events.length }}
          </span>
        </button>
      </nav>

      <div class="sidebar-footer">
        <div class="row" style="gap: 6px">
          <span class="dot" :class="state.snapshot?.listenerRunning ? 'dot-on' : 'dot-off'" />
          {{ state.snapshot?.listenerRunning ? "监听运行中" : "监听已停止" }}
        </div>
        <div>{{ state.snapshot?.settings.chainName ?? "—" }}</div>
        <div>{{ state.snapshot?.settings.source === "live" ? "Live · 链上实时" : "Mock · 模拟数据" }}</div>
        <div style="margin-top: 8px">只读监控 · 不接触私钥</div>
      </div>
    </aside>

    <main class="main">
      <div v-if="state.error" class="alert alert-error">
        <span>✕</span>
        <span>{{ state.error }}</span>
        <button class="alert-close" @click="dismissError">×</button>
      </div>

      <OverviewPage v-if="tab === 'overview'" @navigate="tab = $event" />
      <AddressesPage v-else-if="tab === 'addresses'" />
      <EventsPage v-else-if="tab === 'events'" />
      <SettingsPage v-else />
    </main>
  </div>
</template>
