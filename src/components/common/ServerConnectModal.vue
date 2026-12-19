<script setup lang="ts">
import { ref } from 'vue';
import {
  checkServerHealth,
  getServerToken,
  getServerUrl,
  isPublicPagesOrigin,
  isTauri,
  setServerToken,
  setServerUrl,
} from '@/core/platform';

const visible = ref(!isTauri && isPublicPagesOrigin() && !getServerUrl());
const serverUrl = ref(getServerUrl());
const serverToken = ref(getServerToken());
const testing = ref(false);
const errorMsg = ref('');
const statusMsg = ref('');

async function testAndSave(): Promise<void> {
  errorMsg.value = '';
  statusMsg.value = '';
  const url = serverUrl.value.trim().replace(/\/+$/, '');
  if (!/^https?:\/\//i.test(url)) {
    errorMsg.value = '请输入以 https:// 或 http:// 开头的服务器地址';
    return;
  }
  testing.value = true;
  try {
    const health = await checkServerHealth(url);
    if (health.authRequired && !serverToken.value.trim()) {
      errorMsg.value = '该服务器需要填写访问密码 / Token';
      return;
    }
    setServerUrl(url);
    setServerToken(serverToken.value);
    statusMsg.value = `已连接至 ${health.name} v${health.version}`;
    window.setTimeout(() => {
      visible.value = false;
      window.location.reload();
    }, 450);
  } catch (err) {
    errorMsg.value = err instanceof Error ? err.message : '无法连接到服务器';
  } finally {
    testing.value = false;
  }
}
</script>

<template>
  <div v-if="visible" class="server-connect-backdrop" role="dialog" aria-modal="true" aria-label="连接 NeoTieba 服务器">
    <div class="server-connect-card">
      <h2>连接到 NeoTieba 服务器</h2>
      <p class="desc">
        当前为静态 PWA 前端，请填写自建 <code>neotieba-server</code> 的 HTTPS 地址与访问密码。
      </p>
      <label class="field">
        <span>服务器地址</span>
        <input
          v-model="serverUrl"
          type="url"
          placeholder="https://tieba-server.example.com"
          autocomplete="url"
        />
      </label>
      <label class="field">
        <span>访问密码 / Token</span>
        <input
          v-model="serverToken"
          type="password"
          placeholder="若服务端未设置密码可留空"
          autocomplete="current-password"
        />
      </label>
      <p v-if="errorMsg" class="msg error">{{ errorMsg }}</p>
      <p v-if="statusMsg" class="msg ok">{{ statusMsg }}</p>
      <div class="actions">
        <button type="button" class="btn-primary" :disabled="testing" @click="testAndSave">
          {{ testing ? '正在连接…' : '测试并连接' }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.server-connect-backdrop {
  position: fixed;
  inset: 0;
  z-index: 3000;
  display: grid;
  place-items: center;
  background: rgba(0, 0, 0, 0.56);
  backdrop-filter: blur(10px);
  padding: 20px;
}

.server-connect-card {
  width: min(440px, 100%);
  border-radius: 14px;
  padding: 24px;
  background: var(--bg-color, #1e2227);
  color: rgba(var(--text-color, 255, 255, 255), 0.92);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.35);
  border: 1px solid rgba(var(--text-color, 255, 255, 255), 0.12);
}

h2 {
  margin: 0 0 8px;
  font-size: 18px;
  font-weight: 600;
}

.desc {
  margin: 0 0 18px;
  font-size: 13px;
  line-height: 1.5;
  opacity: 0.78;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-bottom: 14px;
  font-size: 13px;
}

.field input {
  padding: 9px 12px;
  border-radius: 8px;
  border: 1px solid rgba(var(--text-color, 255, 255, 255), 0.18);
  background: rgba(var(--text-color, 255, 255, 255), 0.06);
  color: inherit;
  font-size: 14px;
  outline: none;
}

.msg {
  margin: 6px 0 10px;
  font-size: 13px;
}

.msg.error {
  color: #f87171;
}

.msg.ok {
  color: #4ade80;
}

.actions {
  display: flex;
  justify-content: flex-end;
  margin-top: 12px;
}

.btn-primary {
  padding: 8px 18px;
  border-radius: 8px;
  border: none;
  background: var(--accent-color, #4f8cff);
  color: #fff;
  font-size: 14px;
  font-weight: 500;
  cursor: pointer;
}

.btn-primary:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
</style>
