<script setup lang="ts">
import type { ChainEvent } from "../types";
import {
  directionArrow,
  directionLabel,
  eventKindLabel,
  formatBlock,
  relativeTime,
  shortAddress,
} from "../utils/format";

defineProps<{ event: ChainEvent }>();
</script>

<template>
  <div class="event-row">
    <div class="event-dir" :title="directionLabel[event.direction]">
      {{ directionArrow[event.direction] }}
    </div>
    <div class="event-kind">{{ eventKindLabel[event.kind] }}</div>
    <div class="event-addr" :title="event.from ?? ''">
      {{ event.from ? shortAddress(event.from) : shortAddress(event.contract) }}
    </div>
    <div class="event-addr" :title="event.to ?? ''">
      {{ event.to ? shortAddress(event.to) : "—" }}
    </div>
    <div class="event-value">{{ event.valueDisplay ?? "—" }}</div>
    <div class="event-block">{{ formatBlock(event.blockNumber) }}</div>
    <div class="event-time" :title="new Date(event.occurredAt).toLocaleString('zh-CN')">
      {{ relativeTime(event.occurredAt) }}
    </div>
  </div>
</template>

<style scoped>
.event-dir {
  font-weight: 700;
  color: var(--cyan);
}
</style>
