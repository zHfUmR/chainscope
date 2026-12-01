<script setup lang="ts">
import type { DataSourceKind } from "../types";

defineProps<{ source: DataSourceKind }>();
</script>

<template>
  <span class="tag" :class="source === 'mock' ? 'tag-mock' : 'tag-live'">
    {{ source === "mock" ? "模拟数据" : "链上实时" }}
  </span>
</template>
