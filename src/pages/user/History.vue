<script setup lang="ts">
import { computed, inject, onMounted, ref } from 'vue';
import { useHistoryStore, type HistoryItem } from '@/stores/history';
import RemoteImage from '@/components/common/RemoteImage.vue';
import { getTimeInterval } from '@/utils/helper';

type GroupMode = 'time' | 'topic';
type TopicFilter = 'bar' | 'user';
type GroupKind = 'time' | 'bar' | 'user' | 'other';

interface HistoryGroup {
  key: string;
  kind: GroupKind;
  title: string;
  subtitle?: string;
  icon?: string;
  fallbackIcon: string;
  latestTimestamp: number;
  target?: string;
  items: HistoryItem[];
}

const props = defineProps<{
  key_: string | number;
}>();

const emit = defineEmits<{
  (event: 'openThread', id: string): void;
  (event: 'openBar', barName: string): void;
  (event: 'openUser', uid: string): void;
}>();

const updateTabMeta = inject<(info: { key: string | number; title: string; icon: string; icon_invert?: boolean }) => void>('updateTabMeta');
const historyStore = useHistoryStore();
const historyItems = computed(() => [...historyStore.items].sort((a, b) => b.timestamp - a.timestamp));

const groupMode = ref<GroupMode>('time');
const topicFilter = ref<TopicFilter>('bar');

onMounted(() => {
  updateTabMeta?.({ key: props.key_, title: '浏览历史', icon: '/assets/schedule.svg', icon_invert: true });
});

function openItem(item: HistoryItem): void {
  if (item.type === 'thread') {
    emit('openThread', item.target);
    return;
  }
  if (item.type === 'bar') {
    emit('openBar', item.target);
    return;
  }
  emit('openUser', item.target);
}

function openGroupHeader(group: HistoryGroup): void {
  if (!group.target) return;
  if (group.kind === 'bar') {
    emit('openBar', group.target);
    return;
  }
  if (group.kind === 'user') {
    emit('openUser', group.target);
  }
}

function getBarName(item: HistoryItem): string {
  if (item.barName) return item.barName;
  if (item.type === 'bar') return item.target || item.title.replace(/吧$/, '');
  return '';
}

function getBarIcon(item: HistoryItem): string {
  if (item.barIcon) return item.barIcon;
  if (item.type === 'bar' || item.type === 'thread') return item.icon;
  return '';
}

function getAuthorUid(item: HistoryItem): string {
  if (item.authorUid) return item.authorUid;
  if (item.type === 'user') return item.target;
  return '';
}

function getAuthorName(item: HistoryItem): string {
  if (item.authorName) return item.authorName;
  if (item.type === 'user') return item.title.replace(/的贴吧$/, '') || `用户 ${item.target}`;
  return '';
}

function getAuthorIcon(item: HistoryItem): string {
  if (item.authorIcon) return item.authorIcon;
  if (item.type === 'user') return item.icon;
  return '';
}

function getTypeLabel(type: HistoryItem['type']): string {
  if (type === 'bar') return '贴吧';
  if (type === 'user') return '用户';
  return '帖子';
}

function getItemFallbackIcon(type: HistoryItem['type']): string {
  if (type === 'bar') return 'forum';
  if (type === 'user') return 'person';
  return 'article';
}


function getTimeBucket(timestamp: number): { key: string; title: string; subtitle: string; fallbackIcon: string } {
  const date = new Date(timestamp);
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const startOfTarget = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  const diffDays = Math.round((startOfToday - startOfTarget) / 86_400_000);

  const monthDay = `${date.getMonth() + 1}月${date.getDate()}日`;
  const weekday = new Intl.DateTimeFormat('zh-CN', { weekday: 'short' }).format(date);

  if (diffDays === 0) {
    return { key: `day-${startOfTarget}`, title: '今天', subtitle: `${monthDay} · ${weekday}`, fallbackIcon: 'today' };
  }
  if (diffDays === 1) {
    return { key: `day-${startOfTarget}`, title: '昨天', subtitle: `${monthDay} · ${weekday}`, fallbackIcon: 'event' };
  }
  if (diffDays > 1 && diffDays < 7) {
    return { key: `day-${startOfTarget}`, title: monthDay, subtitle: weekday, fallbackIcon: 'date_range' };
  }
  if (date.getFullYear() === now.getFullYear()) {
    return { key: `day-${startOfTarget}`, title: monthDay, subtitle: weekday, fallbackIcon: 'calendar_month' };
  }
  return {
    key: `day-${startOfTarget}`,
    title: `${date.getFullYear()}年${monthDay}`,
    subtitle: weekday,
    fallbackIcon: 'history',
  };
}

function formatEntryTime(timestamp: number, compact = false): string {
  if (compact) {
    return new Intl.DateTimeFormat('zh-CN', {
      hour: '2-digit',
      minute: '2-digit',
    }).format(timestamp);
  }
  return getTimeInterval(timestamp);
}

function formatLatestTime(timestamp: number): string {
  return getTimeInterval(timestamp);
}

function getSecondaryHint(item: HistoryItem, group: HistoryGroup): string {
  const barName = getBarName(item);
  const authorName = getAuthorName(item);
  if (group.kind === 'bar') {
    return item.type === 'thread' && authorName ? authorName : '';
  }
  if (group.kind === 'user') {
    return item.type === 'thread' && barName ? `${barName}吧` : '';
  }
  if (item.type === 'thread') {
    if (barName && authorName) return `${barName}吧 · ${authorName}`;
    if (barName) return `${barName}吧`;
    if (authorName) return authorName;
  }
  return '';
}

const timeGroups = computed<HistoryGroup[]>(() => {
  const map = new Map<string, HistoryGroup>();
  for (const item of historyItems.value) {
    const bucket = getTimeBucket(item.timestamp);
    let group = map.get(bucket.key);
    if (!group) {
      group = {
        key: bucket.key,
        kind: 'time',
        title: bucket.title,
        subtitle: bucket.subtitle,
        fallbackIcon: bucket.fallbackIcon,
        latestTimestamp: item.timestamp,
        items: [],
      };
      map.set(bucket.key, group);
    }
    group.items.push(item);
    if (item.timestamp > group.latestTimestamp) {
      group.latestTimestamp = item.timestamp;
    }
  }
  return [...map.values()].sort((a, b) => b.latestTimestamp - a.latestTimestamp);
});

const topicGroups = computed<HistoryGroup[]>(() => {
  const map = new Map<string, HistoryGroup>();

  const ensureGroup = (
    key: string,
    kind: GroupKind,
    title: string,
    fallbackIcon: string,
    icon?: string,
    target?: string,
  ): HistoryGroup => {
    let group = map.get(key);
    if (!group) {
      group = {
        key,
        kind,
        title,
        icon,
        fallbackIcon,
        latestTimestamp: 0,
        target,
        items: [],
      };
      map.set(key, group);
    } else if (!group.icon && icon) {
      group.icon = icon;
    }
    return group;
  };

  for (const item of historyItems.value) {
    const barName = getBarName(item);
    const barIcon = getBarIcon(item);
    const authorUid = getAuthorUid(item);
    const authorName = getAuthorName(item);
    const authorIcon = getAuthorIcon(item);

    let group: HistoryGroup | null = null;

    if (topicFilter.value === 'bar') {
      if (barName) {
        group = ensureGroup(`bar:${barName}`, 'bar', `${barName}吧`, 'forum', barIcon, barName);
      } else if (item.type === 'user' && authorUid) {
        const standalone = ensureGroup(
          `user:${authorUid}`,
          'user',
          authorName || `用户 ${authorUid}`,
          'person',
          authorIcon,
          authorUid,
        );
        if (item.timestamp > standalone.latestTimestamp) {
          standalone.latestTimestamp = item.timestamp;
        }
        continue;
      } else {
        group = ensureGroup('other:uncategorized', 'other', '其他浏览', 'auto_stories');
      }
    } else if (authorUid) {
      group = ensureGroup(`user:${authorUid}`, 'user', authorName || `用户 ${authorUid}`, 'person', authorIcon, authorUid);
    } else if (item.type === 'bar' && barName) {
      const standalone = ensureGroup(`bar:${barName}`, 'bar', `${barName}吧`, 'forum', barIcon, barName);
      if (item.timestamp > standalone.latestTimestamp) {
        standalone.latestTimestamp = item.timestamp;
      }
      continue;
    } else {
      group = ensureGroup('other:uncategorized', 'other', '其他浏览', 'auto_stories');
    }

    group.items.push(item);
    if (item.timestamp > group.latestTimestamp) {
      group.latestTimestamp = item.timestamp;
    }
  }

  return [...map.values()].sort((a, b) => b.latestTimestamp - a.latestTimestamp);
});

const visibleGroups = computed(() => (groupMode.value === 'time' ? timeGroups.value : topicGroups.value));
</script>

<template>
  <Container :tab-key="props.key_" :scroll-key="`history-${props.key_}`">
    <div class="history-page">
      <div class="history-header">
        <div>
          <h2>浏览历史</h2>
          <p>按时间或话题回顾你最近打开的页面</p>
        </div>
        <RippleButton class="clear-button" @click="historyStore.clearHistory()">
          <div class="clear-button-inner">
            <span class="material-symbols-outlined">delete</span>
            清空
          </div>
        </RippleButton>
      </div>

      <div v-if="historyItems.length > 0" class="history-toolbar">
        <div class="mode-switch" role="tablist" aria-label="历史聚合方式">
          <RippleButton class="filter-button" :class="{ selected: groupMode === 'time' }" role="tab"
            :aria-selected="groupMode === 'time'" @click="groupMode = 'time'">
            <div class="btn-inner">
              <span class="material-symbols-outlined">schedule</span>
              <span>按时间</span>
            </div>
          </RippleButton>
          <RippleButton class="filter-button" :class="{ selected: groupMode === 'topic' }" role="tab"
            :aria-selected="groupMode === 'topic'" @click="groupMode = 'topic'">
            <div class="btn-inner">
              <span class="material-symbols-outlined">category</span>
              <span>按话题</span>
            </div>
          </RippleButton>
        </div>

        <div v-if="groupMode === 'topic'" class="topic-filter-switch" role="group" aria-label="话题视角">
          <button type="button" class="topic-chip" :class="{ active: topicFilter === 'bar' }"
            @click="topicFilter = 'bar'">
            贴吧
          </button>
          <button type="button" class="topic-chip" :class="{ active: topicFilter === 'user' }"
            @click="topicFilter = 'user'">
            用户
          </button>
        </div>
      </div>

      <div v-if="historyItems.length === 0" class="empty-state">
        <span class="material-symbols-outlined">history</span>
        <div>暂无浏览历史</div>
      </div>

      <div v-else-if="visibleGroups.length === 0" class="empty-state">
        <span class="material-symbols-outlined">filter_list_off</span>
        <div>当前筛选下暂无可聚合的记录</div>
      </div>

      <section v-else class="history-timeline" :aria-label="groupMode === 'time' ? '按时间聚合的历史记录' : '按话题聚合的历史记录'">
        <article v-for="group in visibleGroups" :key="group.key" class="history-group-card">
          <header class="history-group-header" :class="{ clickable: Boolean(group.target) }"
            :role="group.target ? 'button' : undefined" :tabindex="group.target ? 0 : undefined"
            @click="openGroupHeader(group)" @keydown.enter.prevent="openGroupHeader(group)"
            @keydown.space.prevent="openGroupHeader(group)">
            <div class="group-icon-wrap" :class="`kind-${group.kind}`">
              <RemoteImage v-if="group.icon" :class="group.kind === 'user' ? 'group-icon-img round' : 'group-icon-img'"
                :kind="group.kind === 'user' ? 'avatars' : 'images'" :src="group.icon" />
              <span v-else class="material-symbols-outlined group-icon-fallback">{{ group.fallbackIcon }}</span>
            </div>
            <div class="group-heading">
              <div class="group-title-row">
                <span class="group-title">{{ group.title }}</span>
              </div>
            </div>
            <span v-if="group.target" class="material-symbols-outlined group-open-icon">arrow_forward</span>
          </header>

          <div v-if="group.items.length > 0" class="history-group-body">
            <div v-for="item in group.items" :key="`${group.key}-${item.id}`" class="timeline-entry">
              <span class="timeline-rail" aria-hidden="true">
                <span class="timeline-dot"></span>
              </span>
              <RippleButton class="timeline-item" @click="openItem(item)">
                <div class="history-row">
                  <div class="item-icon-wrap" :class="`type-${item.type}`">
                    <RemoteImage v-if="item.icon"
                      :class="item.type === 'user' ? 'item-icon-img round' : 'item-icon-img'"
                      :kind="item.type === 'user' ? 'avatars' : 'images'" :src="item.icon" />
                    <span v-else
                      class="material-symbols-outlined item-icon-fallback">{{ getItemFallbackIcon(item.type) }}</span>
                  </div>
                  <div class="item-main">
                    <div class="item-title">{{ item.title }}</div>
                    <div class="item-meta">
                      <span v-if="getSecondaryHint(item, group)"
                        class="item-hint">{{ getSecondaryHint(item, group) }}</span>
                      <span class="item-time">{{ formatEntryTime(item.timestamp, group.kind === 'time') }}</span>
                    </div>
                  </div>
                  <span class="material-symbols-outlined item-arrow">chevron_right</span>
                </div>
              </RippleButton>
            </div>
          </div>
        </article>
      </section>
    </div>
  </Container>
</template>

<style scoped>
.history-page {
  width: min(860px, calc(100% - 40px));
  margin: 0 auto;
  padding: 24px 0 48px;
}

.history-header {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-bottom: 16px;
  flex-wrap: wrap;
}

.history-header h2 {
  margin: 0;
  font-size: 24px;
}

.history-header p {
  margin: 6px 0 0;
  color: rgba(var(--text-color), 0.55);
  font-size: 13px;
}

.clear-button {
  margin-left: auto;
  padding: 8px 12px;
  box-shadow: none;
  background: rgba(var(--text-color), 0.06);
}

.clear-button-inner {
  display: flex;
  align-items: center;
  gap: 8px;
}

.clear-button-inner .material-symbols-outlined {
  font-size: 18px;
}

.history-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 18px;
}

.mode-switch {
  display: flex;
  align-items: center;
  gap: 4px;
}

.filter-button {
  background-color: transparent;
  box-shadow: none;
  padding: 6px 12px;
}

.filter-button .btn-inner {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
}

.filter-button .material-symbols-outlined {
  font-size: 18px;
}

.topic-filter-switch {
  display: flex;
  align-items: center;
  gap: 6px;
}

.topic-chip {
  padding: 5px 12px;
  border: 1px solid rgba(var(--text-color), 0.08);
  border-radius: 999px;
  background: rgba(var(--text-color), 0.035);
  color: rgba(var(--text-color), 0.72);
  font-size: 12px;
  cursor: pointer;
  transition: background-color 150ms ease, border-color 150ms ease, color 150ms ease;
}

.topic-chip:hover {
  background: rgba(var(--text-color), 0.07);
}

.topic-chip.active {
  border-color: rgba(var(--primary-color), 0.45);
  background: rgba(var(--primary-color), 0.12);
  color: rgb(var(--primary-color));
  font-weight: 600;
}

.empty-state {
  height: 260px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: rgba(var(--text-color), 0.48);
}

.empty-state .material-symbols-outlined {
  font-size: 44px;
}

.history-timeline {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.history-group-card {
  min-width: 0;
}

.history-group-header {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 6px 4px 8px;
  border-radius: 10px;
  transition: background-color 150ms ease;
}

.history-group-header.clickable {
  cursor: pointer;
}

.history-group-header.clickable:hover {
  background: rgba(var(--text-color), 0.045);
}

.history-group-header.clickable:focus-visible {
  outline: 2px solid rgba(var(--primary-color), 0.65);
}

.group-icon-wrap {
  width: 36px;
  height: 36px;
  border-radius: 10px;
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  background: rgba(var(--primary-color), 0.12);
  color: rgb(var(--primary-color));
}

.group-icon-wrap.kind-user {
  border-radius: 50%;
}

.group-icon-wrap.kind-other {
  background: rgba(var(--text-color), 0.08);
  color: rgba(var(--text-color), 0.72);
}

.group-icon-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: 10px;
}

.group-icon-img.round {
  border-radius: 50%;
}

.group-icon-fallback {
  font-size: 20px;
}

.group-heading {
  min-width: 0;
  flex: 1;
}

.group-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.group-title {
  font-size: 15px;
  font-weight: 650;
  color: rgb(var(--text-color));
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}


.meta-dot {
  opacity: 0.5;
}

.group-open-icon {
  font-size: 18px;
  color: rgba(var(--text-color), 0.42);
  margin-right: 4px;
}

.history-group-body {
  padding: 2px 0 4px;
}

.timeline-entry {
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr);
  column-gap: 6px;
  position: relative;
  margin-bottom: 8px;
}

.timeline-entry:last-child {
  margin-bottom: 0;
}

.timeline-rail {
  position: relative;
  display: flex;
  justify-content: center;
}

.timeline-rail::before {
  content: '';
  position: absolute;
  top: 37px;
  bottom: -30px;
  width: 1px;
  background: rgba(var(--primary-color), 0.26);
}

.timeline-entry:first-child .timeline-rail::before {
  top: 36px;
}

.timeline-entry:last-child .timeline-rail::before {
  bottom: calc(100% - 25px);
}

.timeline-entry:only-child .timeline-rail::before {
  display: none;
}

.timeline-dot {
  display: block;
  position: relative;
  z-index: 1;
  flex: 0 0 10px;
  width: 10px;
  height: 10px;
  margin-top: 22px;
  border: 2px solid rgb(var(--primary-color));
  border-radius: 50%;
}

.timeline-item {
  width: 100%;
  min-width: 0;
  padding: 10px 12px;
  background: rgba(var(--text-color), 0.04);
  box-shadow: none;
  border-radius: 10px;
}

.timeline-item:hover {
  background: rgba(var(--text-color), 0.07);
}

.timeline-item :deep(.ripple-button-content) {
  width: 100%;
  display: flex;
  align-items: center;
}

.history-row {
  width: 100%;
  min-width: 0;
  display: flex;
  gap: 10px;
  align-items: center;
}

.item-icon-wrap {
  width: 34px;
  height: 34px;
  border-radius: 8px;
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  background: rgba(var(--text-color), 0.07);
  color: rgba(var(--text-color), 0.65);
}

.item-icon-wrap.type-user {
  border-radius: 50%;
}

.item-icon-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: 8px;
}

.item-icon-img.round {
  border-radius: 50%;
}

.item-icon-fallback {
  font-size: 18px;
}

.item-main {
  flex: 1;
  min-width: 0;
  text-align: left;
}

.item-title {
  overflow: hidden;
  color: rgb(var(--text-color));
  font-size: 14px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 4px;
  min-width: 0;
  color: rgba(var(--text-color), 0.5);
  font-size: 12px;
}

.item-type-tag {
  flex: 0 0 auto;
  padding: 1px 6px;
  border-radius: 4px;
  background: rgba(var(--text-color), 0.065);
  color: rgba(var(--text-color), 0.68);
  font-size: 11px;
}

.item-hint {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-time {
  flex: 0 0 auto;
}

.item-arrow {
  color: rgba(var(--text-color), 0.38);
  flex: 0 0 auto;
}
</style>
