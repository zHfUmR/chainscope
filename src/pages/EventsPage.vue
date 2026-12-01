<script setup lang="ts">
import { computed, ref } from "vue";

import EmptyState from "../components/EmptyState.vue";
import EventRow from "../components/EventRow.vue";
import { refreshEvents, state } from "../stores/appStore";

type Filter = "all" | "incoming" | "outgoing" | "contract";

const filters: { key: Filter; label: string }[] = [
  { key: "all", label: "全部" },
  { key: "incoming", label: "转入" },
  { key: "outgoing", label: "转出" },
  { key: "contract", label: "合约事件" },
];

const filter = ref<Filter>("all");

const filtered = computed(() => {
  if (filter.value === "all") return state.events;
  if (filter.value === "contract") {
    return state.events.filter((event) => event.kind === "contractEvent");
  }
  return state.events.filter((event) => event.direction === filter.value);
});

void refreshEvents();
</script>

<template>
  <div class="section-gap">
    <div class="page-header">
      <div>
        <h1 class="page-title">交易记录</h1>
        <p class="page-desc">
          按监控地址匹配的链上日志。去重键为 <code>chain:txHash:logIndex</code>，与数据库唯一约束一致。
        </p>
      </div>
      <div class="row">
        <button
          v-for="item in filters"
          :key="item.key"
          class="btn btn-sm"
          :class="{ 'btn-primary': filter === item.key }"
          @click="filter = item.key"
        >
          {{ item.label }}
        </button>
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">事件列表</div>
        <span class="panel-hint">{{ filtered.length }} / {{ state.events.length }} 条</span>
      </div>

      <EmptyState
        v-if="filtered.length === 0"
        title="没有匹配的事件"
        description="启动监听后等待新区块，或切换数据源/筛选条件。"
      />
      <template v-else>
        <div class="event-row" style="color: var(--muted-2); font-size: 11px">
          <div />
          <div>类型</div>
          <div>From</div>
          <div>To</div>
          <div style="text-align: right">数量</div>
          <div style="text-align: right">区块</div>
          <div style="text-align: right">时间</div>
        </div>
        <div class="event-list">
          <EventRow v-for="event in filtered" :key="event.id" :event="event" />
        </div>
      </template>
    </div>
  </div>
</template>
