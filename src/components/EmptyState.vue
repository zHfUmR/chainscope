<script setup lang="ts">
defineProps<{
  title: string;
  description?: string;
}>();
</script>

<template>
  <div class="empty">
    <div class="empty-title">{{ title }}</div>
    <div v-if="description">{{ description }}</div>
    <slot />
  </div>
</template>
