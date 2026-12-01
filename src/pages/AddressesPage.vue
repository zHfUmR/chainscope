<script setup lang="ts">
import { computed, ref } from "vue";

import EmptyState from "../components/EmptyState.vue";
import { addAddress, refreshAddresses, removeAddress, setAddressEnabled, state } from "../stores/appStore";
import { shortAddress } from "../utils/format";

const address = ref("");
const label = ref("");
const submitting = ref(false);
const formError = ref<string | null>(null);

const chainId = computed(() => state.snapshot?.settings.chainId ?? 1);

async function submit(): Promise<void> {
  formError.value = null;
  const value = address.value.trim();
  if (!value) {
    formError.value = "请填写地址";
    return;
  }
  submitting.value = true;
  const ok = await addAddress(value, label.value);
  submitting.value = false;
  if (ok) {
    address.value = "";
    label.value = "";
  } else {
    formError.value = state.error;
  }
}

void refreshAddresses();
</script>

<template>
  <div class="section-gap">
    <div class="page-header">
      <div>
        <h1 class="page-title">地址监控</h1>
        <p class="page-desc">
          只读监控：不导入私钥、不签名、不发交易。同一 chain_id 下地址唯一。
        </p>
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">添加监控地址</div>
        <span class="panel-hint">当前链 chain_id = {{ chainId }}</span>
      </div>

      <form class="row" style="align-items: flex-end; gap: 12px" @submit.prevent="submit">
        <div class="field grow">
          <label class="field-label" for="addr">地址（0x + 40 位十六进制）</label>
          <input
            id="addr"
            v-model="address"
            class="input"
            placeholder="0x43f3c2464359f30025fa0374a0f080a7e24aafa8"
            spellcheck="false"
          />
        </div>
        <div class="field" style="width: 220px">
          <label class="field-label" for="label">备注</label>
          <input id="label" v-model="label" class="input" placeholder="例如：冷钱包 / 合约" />
        </div>
        <button class="btn btn-primary" type="submit" :disabled="submitting">
          {{ submitting ? "添加中…" : "添加地址" }}
        </button>
      </form>

      <div v-if="formError" class="alert alert-error" style="margin: 12px 0 0">
        {{ formError }}
      </div>
      <div class="panel-hint" style="margin-top: 10px">
        校验在 Rust 侧 `normalize_address` 完成（长度、hex、零地址），前端不做重复实现。
      </div>
    </div>

    <div class="panel">
      <div class="panel-header">
        <div class="panel-title">监控列表</div>
        <span class="panel-hint">{{ state.addresses.length }} 个地址</span>
      </div>

      <EmptyState
        v-if="state.addresses.length === 0"
        title="还没有监控地址"
        description="添加后，监听任务会在每个新区块里按地址查询日志。"
      />
      <table v-else class="table">
        <thead>
          <tr>
            <th>备注</th>
            <th>地址</th>
            <th>链</th>
            <th>状态</th>
            <th style="text-align: right">操作</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="item in state.addresses" :key="item.id">
            <td>{{ item.label }}</td>
            <td class="mono" :title="item.address">{{ shortAddress(item.address) }}</td>
            <td class="muted">{{ item.chainId }}</td>
            <td>
              <span class="tag" :class="item.enabled ? 'tag-live' : ''">
                <span class="dot" :class="item.enabled ? 'dot-on' : 'dot-off'" />
                {{ item.enabled ? "监控中" : "已停用" }}
              </span>
            </td>
            <td style="text-align: right">
              <button class="btn btn-sm" @click="setAddressEnabled(item.id, !item.enabled)">
                {{ item.enabled ? "停用" : "启用" }}
              </button>
              <button
                class="btn btn-sm btn-danger"
                style="margin-left: 8px"
                @click="removeAddress(item.id)"
              >
                删除
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
