<script setup lang="ts">
/**
 * 轻量 SVG 趋势图（不依赖图表库）。
 *
 * 设计取舍：
 * 1. 只画「折线 + 面积 + hover 十字线」，引入 ECharts/Chart.js 的收益不足以抵消体积与心智成本；
 * 2. viewBox 跟随容器实际像素（ResizeObserver），因此坐标是 1:1 的，
 *    文字不会被非等比缩放拉变形，hover 的取点也不需要额外换算；
 * 3. 曲线用 Catmull-Rom 转三次贝塞尔，比折线顺滑，又不会像三次样条那样过冲。
 */
import { computed, onBeforeUnmount, onMounted, ref } from "vue";

interface Props {
  points: number[];
  /** 主色，用于描边、渐变与端点。 */
  color?: string;
  /** 容器高度（CSS px），同时作为 viewBox 高度。 */
  height?: number;
  /** 紧凑模式：隐藏坐标文字、网格与 tooltip，用于侧栏迷你图。 */
  compact?: boolean;
  /** hover 时展示的数值格式。 */
  format?: (value: number) => string;
  /** 右侧纵轴刻度格式。 */
  formatAxis?: (value: number) => string;
  startLabel?: string;
  endLabel?: string;
}

const props = withDefaults(defineProps<Props>(), {
  color: "#61d6d0",
  height: 200,
  compact: false,
  startLabel: "",
  endLabel: "现在",
});

/** 内层留白：右侧留给纵轴文字，上下留出呼吸空间。 */
const PAD_TOP = 14;
const PAD_BOTTOM = 18;
const PAD_RIGHT = 46;
const PAD_LEFT = 2;

const wrap = ref<HTMLDivElement | null>(null);
const boxWidth = ref(720);
let observer: ResizeObserver | null = null;

onMounted(() => {
  if (!wrap.value) return;
  boxWidth.value = Math.max(160, Math.floor(wrap.value.clientWidth || 720));
  observer = new ResizeObserver((entries) => {
    const width = entries[0]?.contentRect.width ?? 0;
    if (width > 0) boxWidth.value = Math.max(160, Math.floor(width));
  });
  observer.observe(wrap.value);
});

onBeforeUnmount(() => {
  observer?.disconnect();
  observer = null;
});

const VIEW_W = computed(() => boxWidth.value);
const VIEW_H = computed(() => props.height);

/** 每个实例独立的渐变 id，避免同页多图互相覆盖。 */
const gradientId = `trend-${Math.random().toString(36).slice(2, 9)}`;

const points = computed(() => (props.points.length > 0 ? props.points : [0]));

const geometry = computed(() => {
  const width = VIEW_W.value;
  const height = VIEW_H.value;
  const values = points.value;

  const innerW = Math.max(10, width - PAD_LEFT - PAD_RIGHT);
  const innerH = Math.max(8, height - PAD_TOP - PAD_BOTTOM);

  const rawMax = Math.max(...values);
  const rawMin = Math.min(...values);
  // 上下各留 12% 余量，避免折线贴边；全等值时给一个假区间，画成水平线。
  // 边界取整后再用于缩放，这样纵轴刻度是整数，不会出现 "1 / 1 / 0" 这种重复标签。
  const padding =
    rawMax === rawMin ? Math.max(1, Math.abs(rawMax) * 0.2) : (rawMax - rawMin) * 0.12;
  let max = Math.ceil(rawMax + padding);
  let min = Math.floor(Math.max(0, rawMin - padding));
  if (max <= min) max = min + 1;
  const span = max - min;

  const step = values.length > 1 ? innerW / (values.length - 1) : innerW;
  const coords = values.map((value, index) => ({
    x: PAD_LEFT + (values.length > 1 ? index * step : innerW / 2),
    y: PAD_TOP + innerH - ((value - min) / span) * innerH,
    v: value,
  }));

  const line = smoothPath(coords);
  const baseline = height - PAD_BOTTOM;
  const area = `${line} L ${coords[coords.length - 1].x.toFixed(2)} ${baseline} L ${coords[0].x.toFixed(2)} ${baseline} Z`;

  // 小数值域下四舍五入可能得到相同文本，按文本去重，避免两条刻度写同一个数字。
  const ticks = [max, (max + min) / 2, min]
    .map((value) => ({
      y: PAD_TOP + innerH - ((value - min) / span) * innerH,
      text: props.formatAxis ? props.formatAxis(value) : String(Math.round(value)),
    }))
    .filter((tick, index, list) => list.findIndex((item) => item.text === tick.text) === index);

  return { coords, line, area, ticks, last: coords[coords.length - 1] };
});

/** Catmull-Rom 转三次贝塞尔：控制点取相邻点差分的三分之一。 */
function smoothPath(pts: { x: number; y: number }[]): string {
  if (pts.length === 0) return "";
  if (pts.length === 1) return `M ${pts[0].x.toFixed(2)} ${pts[0].y.toFixed(2)}`;

  let d = `M ${pts[0].x.toFixed(2)} ${pts[0].y.toFixed(2)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i - 1] ?? pts[i];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[i + 2] ?? p2;
    const c1x = p1.x + (p2.x - p0.x) / 6;
    const c1y = p1.y + (p2.y - p0.y) / 6;
    const c2x = p2.x - (p3.x - p1.x) / 6;
    const c2y = p2.y - (p3.y - p1.y) / 6;
    d += ` C ${c1x.toFixed(2)} ${c1y.toFixed(2)}, ${c2x.toFixed(2)} ${c2y.toFixed(2)}, ${p2.x.toFixed(2)} ${p2.y.toFixed(2)}`;
  }
  return d;
}

const hover = ref<{ x: number; y: number; v: number } | null>(null);

function onMove(event: MouseEvent): void {
  if (props.compact) return;
  const target = event.currentTarget as SVGRectElement;
  const rect = target.getBoundingClientRect();
  if (rect.width === 0) return;

  const ratio = (event.clientX - rect.left) / rect.width;
  const coords = geometry.value.coords;
  const index = Math.min(coords.length - 1, Math.max(0, Math.round(ratio * (coords.length - 1))));
  hover.value = coords[index];
}

function onLeave(): void {
  hover.value = null;
}

const tooltipStyle = computed(() => {
  if (!hover.value) return undefined;
  return {
    left: `${hover.value.x}px`,
    top: `${hover.value.y}px`,
  };
});

const hoverText = computed(() => {
  if (!hover.value) return "";
  return props.format ? props.format(hover.value.v) : String(hover.value.v);
});
</script>

<template>
  <div ref="wrap" class="trend" :style="{ height: `${height}px` }">
    <svg
      class="trend-svg"
      :viewBox="`0 0 ${VIEW_W} ${VIEW_H}`"
      :width="VIEW_W"
      :height="VIEW_H"
      role="img"
      aria-label="趋势图"
    >
      <defs>
        <linearGradient :id="gradientId" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" :stop-color="color" stop-opacity="0.42" />
          <stop offset="100%" :stop-color="color" stop-opacity="0" />
        </linearGradient>
      </defs>

      <g v-if="!compact" class="trend-grid">
        <line
          v-for="tick in geometry.ticks"
          :key="`grid-${tick.y.toFixed(1)}`"
          :x1="PAD_LEFT"
          :x2="VIEW_W - PAD_RIGHT"
          :y1="tick.y"
          :y2="tick.y"
        />
      </g>

      <path :d="geometry.area" :fill="`url(#${gradientId})`" />
      <path
        :d="geometry.line"
        fill="none"
        :stroke="color"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        class="trend-line"
      />

      <!-- 端点 + 呼吸光晕：让"数据在流动"这件事有视觉反馈 -->
      <circle :cx="geometry.last.x" :cy="geometry.last.y" r="3.5" :fill="color" class="trend-dot" />
      <circle
        :cx="geometry.last.x"
        :cy="geometry.last.y"
        r="7"
        :fill="color"
        opacity="0.18"
        class="trend-halo"
      />

      <g v-if="!compact" class="trend-axis">
        <text
          v-for="tick in geometry.ticks"
          :key="`label-${tick.y.toFixed(1)}`"
          :x="VIEW_W - PAD_RIGHT + 8"
          :y="tick.y + 3.5"
        >
          {{ tick.text }}
        </text>
        <text v-if="startLabel" :x="PAD_LEFT" :y="VIEW_H - 4">{{ startLabel }}</text>
        <text :x="VIEW_W - PAD_RIGHT" :y="VIEW_H - 4" text-anchor="end">{{ endLabel }}</text>
      </g>

      <line
        v-if="hover"
        :x1="hover.x"
        :x2="hover.x"
        :y1="PAD_TOP"
        :y2="VIEW_H - PAD_BOTTOM"
        class="trend-crosshair"
      />
      <circle v-if="hover" :cx="hover.x" :cy="hover.y" r="4" :fill="color" class="trend-cursor" />

      <!-- 透明命中层放在最后，保证能覆盖整块绘图区 -->
      <rect
        v-if="!compact"
        :x="PAD_LEFT"
        y="0"
        :width="Math.max(10, VIEW_W - PAD_LEFT - PAD_RIGHT)"
        :height="VIEW_H"
        fill="transparent"
        @mousemove="onMove"
        @mouseleave="onLeave"
      />
    </svg>

    <div v-if="hover && !compact" class="trend-tooltip" :style="tooltipStyle">
      {{ hoverText }}
    </div>
  </div>
</template>

<style scoped>
.trend {
  position: relative;
  width: 100%;
}

.trend-svg {
  display: block;
  width: 100%;
  height: 100%;
  overflow: visible;
}

.trend-grid line {
  stroke: rgba(122, 145, 180, 0.16);
  stroke-width: 1;
  stroke-dasharray: 3 5;
}

.trend-axis text {
  fill: var(--muted-2);
  font-size: 10px;
  font-family: inherit;
}

.trend-line {
  filter: drop-shadow(0 0 6px rgba(97, 214, 208, 0.3));
}

.trend-dot {
  filter: drop-shadow(0 0 6px currentColor);
}

.trend-halo {
  transform-box: fill-box;
  transform-origin: center;
  animation: trend-pulse 2.4s ease-out infinite;
}

.trend-crosshair {
  stroke: rgba(160, 190, 230, 0.45);
  stroke-width: 1;
  stroke-dasharray: 4 4;
}

.trend-cursor {
  filter: drop-shadow(0 0 8px currentColor);
}

.trend-tooltip {
  position: absolute;
  transform: translate(-50%, -135%);
  padding: 4px 9px;
  border-radius: 7px;
  border: 1px solid #33507a;
  background: rgba(12, 20, 36, 0.94);
  color: var(--text);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
  pointer-events: none;
  white-space: nowrap;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45);
  z-index: 2;
}

@keyframes trend-pulse {
  0% {
    opacity: 0.35;
    transform: scale(0.7);
  }
  70% {
    opacity: 0;
    transform: scale(1.9);
  }
  100% {
    opacity: 0;
    transform: scale(1.9);
  }
}
</style>
