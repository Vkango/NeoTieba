<script setup lang="ts">
import { inject } from 'vue';
import RippleButton from '@/components/common/RippleButton.vue';

export interface LoginFallbackAction {
  id: string;
  icon: string;
  label: string;
  onClick: () => void;
}

const props = withDefaults(defineProps<{
  icon?: string;
  title?: string;
  description?: string;
  loginLabel?: string;
  actions?: LoginFallbackAction[];
  actionsLabel?: string;
}>(), {
  icon: 'account_circle',
  title: '未登录账号',
  description: '登录账号以继续使用完整功能',
  loginLabel: '登录账号',
  actions: () => [],
  actionsLabel: '快速入口',
});

const emit = defineEmits<{
  (e: 'login'): void;
}>();

const openUserManage = inject<() => void>('openUserManage');

const handleLogin = (): void => {
  emit('login');
  openUserManage?.();
};
</script>

<template>
  <div class="login-fallback">
    <div class="fallback-card">
      <div class="fallback-icon-wrap" aria-hidden="true">
        <span class="material-symbols-outlined fallback-icon">{{ props.icon }}</span>
      </div>
      <div class="fallback-title">{{ props.title }}</div>
      <div v-if="props.description" class="fallback-desc">{{ props.description }}</div>

      <RippleButton class="fallback-login-btn" @click="handleLogin">
        <div class="fallback-btn-inner">
          <span class="material-symbols-outlined">login</span>
          <span>{{ props.loginLabel }}</span>
        </div>
      </RippleButton>

      <div v-if="props.actions.length > 0" class="fallback-actions-wrap">
        <div class="fallback-divider">
          <span>{{ props.actionsLabel }}</span>
        </div>
        <div class="fallback-actions">
          <template v-for="(action, index) in props.actions" :key="action.id">
            <span v-if="index > 0" class="fallback-action-sep" aria-hidden="true"></span>
            <RippleButton class="fallback-action-btn" @click="action.onClick">
              <div class="fallback-action-inner">
                <span class="material-symbols-outlined fallback-action-icon">{{ action.icon }}</span>
                <span class="fallback-action-label">{{ action.label }}</span>
              </div>
            </RippleButton>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.login-fallback {
  width: 100%;
  min-height: calc(100% - 40px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 32px 20px;
  box-sizing: border-box;
}

.fallback-card {
  width: 100%;
  max-width: 440px;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  padding: 36px 28px;
  box-sizing: border-box;
}

.fallback-icon-wrap {
  width: 64px;
  height: 64px;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  background-color: rgba(var(--primary-color), 0.12);
  color: rgb(var(--primary-color));
  margin-bottom: 16px;
}

.fallback-icon {
  font-size: 32px;
}

.fallback-title {
  font-size: 20px;
  font-weight: 700;
  color: rgb(var(--text-color));
  line-height: 1.35;
}

.fallback-desc {
  margin-top: 8px;
  font-size: 14px;
  line-height: 1.6;
  color: rgba(var(--text-color), 0.6);
  max-width: 340px;
}

.fallback-login-btn {
  margin-top: 22px;
  padding: 10px 24px;
  border-radius: 8px;
  background-color: rgb(var(--primary-color));
  color: var(--on-primary-color, #ffffff);
  box-shadow: none;
  font-weight: 600;
}

.fallback-btn-inner {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

.fallback-btn-inner .material-symbols-outlined {
  font-size: 19px;
}

.fallback-actions-wrap {
  width: 100%;
  margin-top: 50px;
}

.fallback-divider {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
  font-size: 12px;
  color: rgba(var(--text-color), 0.45);
}

.fallback-divider::before,
.fallback-divider::after {
  content: '';
  flex: 1;
  height: 1px;
  background-color: rgba(var(--text-color), 0.1);
}

.fallback-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 100%;
}

.fallback-action-sep {
  width: 1px;
  height: 14px;
  background-color: rgba(var(--text-color), 0.16);
  flex: 0 0 auto;
}

.fallback-action-btn {
  padding: 6px 12px;
  border-radius: 6px;
  background-color: transparent;
  border: none;
  box-shadow: none;
  transition: opacity 0.18s ease;
  opacity: 0.5;
}

.fallback-action-btn:hover {
  border: none;
  opacity: 1;
}

.fallback-action-inner {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
}


.fallback-action-icon {
  font-size: 18px;
  color: rgb(var(--primary-color));
  flex: 0 0 auto;
}

.fallback-action-label {
  font-size: 14px;
  font-weight: 500;
  color: rgb(var(--text-color));
  white-space: nowrap;
}

@container page (max-width: 480px) {
  .fallback-card {
    padding: 28px 18px;
  }
}
</style>
