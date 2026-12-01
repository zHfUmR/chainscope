<script setup lang="ts">
import { computed, ref, watch } from "vue";

import { api, toErrorMessage } from "../services/api";
import { state, switchSource } from "../stores/appStore";
import type { ChainProbe, DataSourceKind } from "../types";

const source = ref<DataSourceKind>("mock");
const rpc = ref("");
const chainId = ref(1);
const savedHint = ref<string | null>(null);
const localError = ref<string | null>(null);

const probing = ref(false);
const probeResult = ref<ChainProbe | null>(null);
const probeError = ref<string | null>(null);

let hydrated = false;
watch(
  () => state.snapshot,
  (snapshot) => {
    if (!snapshot || hydrated) return;
    source.value = snapshot.settings.source;
    rpc.value = snapshot.settings.rpcHttp;
    chainId.value = snapshot.settings.chainId;
    hydrated = true;
  },
  { immediate: true },
);

const chains = computed(() => state.snapshot?.chains ?? []);

function applyPreset(): void {
  const preset = chains.value.find((item) => item.chainId === chainId.value);
  if (preset) rpc.value = preset.rpcHttp;
}

async function save(): Promise<void> {
  localError.value = null;
  savedHint.value = null;
  await switchSource(source.value, rpc.value, chainId.value);
  if (state.error) {
    localError.value = state.error;
    return;
  }
  savedHint.value = "已保存并同步到后端；若监听正在运行，会按新设置重启任务。";
  window.setTimeout(() => (savedHint.value = null), 4000);
}

async function probe(): Promise<void> {
  probing.value = true;
  probeError.value = null;
  probeResult.value = null;
  try {
    probeResult.value = await api.probeChain(rpc.value);
  } catch (error) {
    probeError.value = toErrorMessage(error);
  } finally {
    probing.value = false;
  }
}
</script>

<template>
  <div class="section-gap">
    <div class="page-header">
      <div>
        <h1 class="page-title">网络设置</h1>
        <p class="page-desc">
          Live 模式只需要一个 HTTP RPC 端点，<strong>不需要注册账号、不需要 API Key、不需要钱包</strong>。
          预置端点均为公共节点，存在速率限制。
        </p>
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">数据源</div>
        <span class="panel-hint">切换后立即生效</span>
      </div>

      <div class="row" style="gap: 12px; align-items: stretch">
        <div
          class="panel grow"
          role="button"
          tabindex="0"
          style="text-align: left; cursor: pointer; border-radius: 12px"
          :style="{ borderColor: source === 'mock' ? '#3f6fd8' : 'var(--line)' }"
          @click="source = 'mock'"
          @keydown.enter="source = 'mock'"
        >
          <div class="row-between">
            <strong>模拟数据（Mock）</strong>
            <span class="tag tag-mock">离线</span>
          </div>
          <p class="panel-hint" style="margin: 6px 0 0">
            本地生成与真实日志同构的事件，断网可用，适合演示与回归测试。
          </p>
        </div>

        <div
          class="panel grow"
          role="button"
          tabindex="0"
          style="text-align: left; cursor: pointer; border-radius: 12px"
          :style="{ borderColor: source === 'live' ? '#3f6fd8' : 'var(--line)' }"
          @click="source = 'live'"
          @keydown.enter="source = 'live'"
        >
          <div class="row-between">
            <strong>链上实时（Live）</strong>
            <span class="tag tag-live">真实 RPC</span>
          </div>
          <p class="panel-hint" style="margin: 6px 0 0">
            通过 HTTPS 直连 JSON-RPC 节点，读取真实区块与事件日志。
          </p>
        </div>
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">RPC 与网络</div>
      </div>

      <div class="row" style="align-items: flex-end; gap: 12px">
        <div class="field" style="width: 240px">
          <label class="field-label" for="chain">预置网络</label>
          <select id="chain" v-model.number="chainId" class="select" @change="applyPreset">
            <option v-for="chain in chains" :key="chain.chainId" :value="chain.chainId">
              {{ chain.name }}（{{ chain.chainId }}）
            </option>
          </select>
        </div>
        <div class="field grow">
          <label class="field-label" for="rpc">RPC HTTP 地址</label>
          <input id="rpc" v-model="rpc" class="input mono" spellcheck="false" />
        </div>
        <button class="btn" :disabled="probing" @click="probe">
          {{ probing ? "探测中…" : "测试连接" }}
        </button>
        <button class="btn btn-primary" @click="save">保存设置</button>
      </div>

      <div v-if="localError" class="alert alert-error" style="margin-top: 12px">
        {{ localError }}
      </div>
      <div v-if="savedHint" class="alert alert-info" style="margin-top: 12px">
        {{ savedHint }}
      </div>

      <div v-if="probeResult" class="alert alert-info" style="margin-top: 12px">
        <span>✓</span>
        <span>
          连接成功：chain_id = {{ probeResult.chainId }}，最新区块
          {{ probeResult.latestBlock.toLocaleString("en-US") }}，往返 {{ probeResult.latencyMs }} ms
          （{{ probeResult.rpcHost }}）
        </span>
      </div>
      <div v-if="probeError" class="alert alert-error" style="margin-top: 12px">
        {{ probeError }}
      </div>

      <div class="panel-hint" style="margin-top: 12px">
        公共端点参考：<code>ethereum-rpc.publicnode.com</code>、<code>cloudflare-eth.com</code>（主网）、
        <code>ethereum-sepolia-rpc.publicnode.com</code>（测试网）。需要更高配额时再换自建节点或
        Infura / Alchemy。
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">采样参数</div>
        <span class="panel-hint">当前会话配置</span>
      </div>
      <table class="table">
        <tbody>
          <tr>
            <td class="muted">轮询间隔</td>
            <td>{{ state.snapshot?.settings.pollIntervalMs ?? "—" }} ms</td>
          </tr>
          <tr>
            <td class="muted">单轮区块跨度</td>
            <td>{{ state.snapshot?.settings.maxBlockSpan ?? "—" }} 块 / 轮</td>
          </tr>
          <tr>
            <td class="muted">首次回看</td>
            <td>{{ state.snapshot?.settings.initialLookback ?? "—" }} 块（启动监听时补查的历史范围）</td>
          </tr>
          <tr>
            <td class="muted">确认数阈值</td>
            <td>{{ state.snapshot?.settings.confirmations }} 块</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
