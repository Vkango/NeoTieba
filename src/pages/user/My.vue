<script setup lang="ts">
import { ref, computed, watch, onMounted, onBeforeUnmount, nextTick, inject, provide, type Ref } from 'vue';
import { openUrl } from '@tauri-apps/plugin-opener';
import { isTauri } from '@/core/platform';
import { PAGE_TAB_KEY } from '@/composables/useOpenedThreadHighlight';
import { getCurrentUserBduss, getCurrentUserOrNull, type User } from '@/services/user-manage';
import { useApiStore, useUserStore, useSettingsStore } from '@/stores';
import { useCollectionStore } from '@/stores/collection';
import Reply from '@/components/thread/Reply.vue';
import UserReplyContentDisplay from '@/components/reply/UserReplyContentDisplay.vue';
import Container from '@/components/common/Container.vue';
import LoginFallback, { type LoginFallbackAction } from '@/components/common/LoginFallback.vue';
import { useNarrowLayout } from '@/composables/useNarrowLayout';
import { replaceEmoticonsWithImages } from '@/utils/emoticon2code';
import { getTimeInterval } from '@/utils/helper';
import type { OpenThreadOptions } from '@/types/navigation';
import type { ReplyItem, AtItem, TiebaUser } from '@/types/user';

// Props 定义
interface Props {
  key_: string | number;
}

const props = defineProps<Props>();
provide(PAGE_TAB_KEY, props.key_);

// Emits 定义
interface Emits {
  (e: 'openFavourite'): void;
  (e: 'openHistory'): void;
  (e: 'openLibrary'): void;
  (e: 'openUser', uid: string): void;
  (e: 'openBar', name: string): void;
  (e: 'openThread', id: string | number, options?: OpenThreadOptions): void;
  (e: 'setTabInfo', info: { key: string | number; title: string; icon: string }): void;
}

const emit = defineEmits<Emits>();
const settingsStore = useSettingsStore();

// State 定义
const returnData: Ref<{ user: TiebaUser }> = ref({
  user: {} as TiebaUser
});
const isLoading = ref<boolean>(true);
const isLoggedIn = ref<boolean>(true);
const loadedUserKey = ref<string | null>(null);
const returnData2 = ref<ReplyItem[]>([]);
const returnData3 = ref<AtItem[]>([]);
const currentPage = ref<number>(1);
const isThreadsLoading = ref<boolean>(true);
const atReplyPage = ref<boolean>(true);
const uid = ref<string>('');
const hasMore = ref<boolean>(true);
const selectedMessageKey = ref('');
const messageWorkspace = ref<HTMLElement | null>(null);
const messageContext = ref<HTMLElement | null>(null);
const contextThreadData = ref<any>(null);
const contextLoading = ref(false);
const contextError = ref(false);
const isNarrowMessagePane = ref(false);
const showMessagePreview = computed(() => settingsStore.replyContextPreview && !isNarrow.value && !isNarrowMessagePane.value);
const activeMessageEntries = computed(() => {
  const items = atReplyPage.value ? returnData2.value : returnData3.value;
  return items.map((source: any, index) => ({
    key: `${atReplyPage.value ? 'reply' : 'mention'}-${source.thread_id ?? 'thread'}-${source.post_id ?? source.pid ?? source.time ?? index}-${index}`,
    thread_id: String(source.thread_id ?? ''),
    source,
    user_name: source.replyer?.name_show || source.replyer?.name || '贴吧用户',
    user_portrait: source.replyer?.portrait || '',
    title: String(source.thread_title || source.title || (source.thread_id ? `帖子 ${source.thread_id}` : '无标题帖子')),
    time: Number(source.time ?? source.create_time ?? 0),
    content: String(source.content ?? ''),
  }));
});
const messageGroups = computed(() => {
  const groups: Array<{ key: string; thread_id: string; title: string; entries: typeof activeMessageEntries.value }> = [];
  for (const entry of activeMessageEntries.value) {
    const previous = groups[groups.length - 1];
    if (previous && entry.thread_id && previous.thread_id === entry.thread_id) {
      previous.entries.push(entry);
    } else {
      groups.push({ key: `${entry.thread_id || entry.key}-${entry.key}`, thread_id: entry.thread_id, title: entry.title, entries: [entry] });
    }
  }
  return groups;
});
const selectedMessage = computed(() => activeMessageEntries.value.find(item => item.key === selectedMessageKey.value) ?? null);
const messageContextCache = new Map<string, any | null>();
let messageWorkspaceObserver: ResizeObserver | undefined;
let lastMessageWorkspaceWidth = -1;

// 窄内容区：快捷入口改为纵向入口列表；收藏/历史/归档仍与宽内容区一致开新标签，
// 只有本页自带的“消息”区以页内二级页打开
const containerRef = ref<InstanceType<typeof Container> | null>(null);
const { isNarrow } = useNarrowLayout(() => containerRef.value?.getScrollElement() ?? null);
const messagesOpen = ref(false);
const subOpen = computed(() => isNarrow.value && messagesOpen.value);
watch(isNarrow, narrow => { if (!narrow) messagesOpen.value = false; });

const openServiceCenter = (): void => {
  const url = 'https://tieba.baidu.com/mo/q/hybrid-main-service/uegServiceCenter';
  if (isTauri) void openUrl(url);
  else window.open(url, '_blank', 'noopener,noreferrer');
};

interface MyEntry { id: string; icon: string; label: string; sub?: boolean; action: () => void }
const entries = computed<MyEntry[]>(() => [
  { id: 'favourite', icon: 'favorite', label: '收藏', action: () => emit('openFavourite') },
  { id: 'history', icon: 'history', label: '历史', action: () => emit('openHistory') },
  { id: 'library', icon: 'inventory_2', label: '归档', action: () => emit('openLibrary') },
  { id: 'messages', icon: 'forum', label: '消息', sub: true, action: () => { messagesOpen.value = true; } },
  { id: 'collection', icon: 'collections_bookmark', label: '集锦', action: () => collectionStore.toggleDrawer() },
  { id: 'home', icon: 'gesture', label: '主页', action: () => emit('openUser', uid.value) },
  { id: 'service', icon: 'medical_services', label: '服务', action: openServiceCenter },
]);

// API 实例
const apiStore = useApiStore();
const userStore = useUserStore();
const api = apiStore.getApi();

const updateMessageContextHeight = (): void => {
  const context = messageContext.value;
  const scrollport = messageWorkspace.value?.closest<HTMLElement>('.component-container');
  if (!context || !scrollport) return;
  const viewport = scrollport.getBoundingClientRect();
  const current = context.getBoundingClientRect();
  const top = Math.max(viewport.top + 12, current.top);
  const available = Math.round(Math.max(320, viewport.bottom - top - 12));
  const currentHeight = Number.parseFloat(context.style.getPropertyValue('--message-context-height'));
  if (!Number.isFinite(currentHeight) || Math.abs(currentHeight - available) >= 2) {
    context.style.setProperty('--message-context-height', `${available}px`);
  }
};

const buildMessagePost = (item: NonNullable<typeof selectedMessage.value>): any => {
  const source = item.source;
  const authorId = String(source.replyer?.id ?? source.replyer?.uid ?? source.author_id ?? '0');
  return {
    ...source,
    id: String(source.post_id ?? source.pid ?? source.id ?? item.key),
    author_id: authorId,
    author: {
      id: authorId,
      user_name: source.replyer?.name ?? source.replyer?.user_name ?? '',
      name_show: source.replyer?.name_show ?? source.replyer?.name ?? '贴吧用户',
      portrait: source.replyer?.portrait ?? '',
      level_id: source.replyer?.level_id ?? source.level_id ?? 0,
      ip_address: source.replyer?.ip_address ?? source.ip_address ?? '',
    },
    content: [{ type: 0, text: replaceEmoticonsWithImages(item.content) }],
    time: item.time,
    floor: Number(source.floor ?? source.post_floor ?? source.post_no ?? 0),
    agree: source.agree ?? { agree_num: Number(source.agree_num ?? 0), disagree_num: 0 },
    sub_post_number: Number(source.sub_post_number ?? 0),
  };
};

const makeMessageContext = (response: any | null, item: NonNullable<typeof selectedMessage.value>): any => {
  const data = response?.data;
  const firstPost = Array.isArray(data?.post_list)
    ? data.post_list.find((post: any) => Number(post?.floor) === 1) ?? data.post_list[0]
    : null;
  const users = Array.isArray(data?.user_list) ? [...data.user_list] : [];
  const firstAuthor = firstPost?.author ?? data?.thread?.author
    ?? users.find((user: any) => String(user.id) === String(firstPost?.author_id));
  const enrichedFirstPost = firstPost ? { ...firstPost, author: firstAuthor } : null;
  const messagePost = buildMessagePost(item);
  if (messagePost.author && !users.some((user: any) => String(user.id) === String(messagePost.author_id))) users.push(messagePost.author);
  return {
    ...(response ?? {}),
    data: {
      ...(data ?? {}),
      thread: data?.thread
        ? { ...data.thread, author: data.thread.author ?? firstAuthor }
        : { title: item.title, author: firstAuthor ?? null, reply_num: 0 },
      forum: data?.forum ?? { name: '', avatar: '' },
      user_list: users,
      post_list: [...(enrichedFirstPost ? [enrichedFirstPost] : []), messagePost],
      page: { ...(data?.page ?? {}), has_more: false, total_page: 1 },
    },
  };
};

const loadMessageContext = async (item: NonNullable<typeof selectedMessage.value>): Promise<void> => {
  if (!item.thread_id) return;
  contextThreadData.value = null;
  contextError.value = false;
  contextLoading.value = true;
  try {
    let response = messageContextCache.get(item.thread_id);
    if (response === undefined) {
      const user = userStore.currentUser;
      const fetched = await api.get_post(item.thread_id, 1, 30, 0, false, false, user?.bduss ?? '', 10, user?.stoken ?? '');
      response = fetched?.data ? fetched : null;
      messageContextCache.set(item.thread_id, response);
    }
    if (selectedMessageKey.value === item.key) contextThreadData.value = makeMessageContext(response ?? null, item);
  } catch (error) {
    console.error('加载消息上下文失败:', error);
    messageContextCache.set(item.thread_id, null);
    if (selectedMessageKey.value === item.key) {
      contextError.value = true;
      contextThreadData.value = makeMessageContext(null, item);
    }
  } finally {
    if (selectedMessageKey.value === item.key) contextLoading.value = false;
  }
};

const onThreadClicked = (id: string | number, item?: NonNullable<typeof selectedMessage.value> | null): void => {
  const source = item?.source;
  const floor = Number(source?.floor ?? source?.post_floor ?? source?.post_no ?? 0);
  emit('openThread', id, floor > 0 ? { floor } : undefined);
};

const selectMessage = (item: NonNullable<typeof selectedMessage.value>): void => {
  if (!showMessagePreview.value) {
    onThreadClicked(item.thread_id, item);
    return;
  }
  selectedMessageKey.value = item.key;
  void loadMessageContext(item);
};

watch(activeMessageEntries, entries => {
  if (!entries.some(item => item.key === selectedMessageKey.value)) {
    selectedMessageKey.value = entries[0]?.key ?? '';
    if (showMessagePreview.value && entries[0]) void loadMessageContext(entries[0]);
  }
});
watch(showMessagePreview, enabled => {
  if (enabled && selectedMessage.value) void loadMessageContext(selectedMessage.value);
  void nextTick(updateMessageContextHeight);
});
watch(atReplyPage, () => {
  contextThreadData.value = null;
  contextError.value = false;
});
const collectionStore = useCollectionStore();

import { useShareCard, shareAvatarUrl, userUrl, stripHtml } from '@/services/share-card/useShareCard';
const shareCard = useShareCard();
const handleShare = () => {
  const user = returnData.value.user;
  if (!user?.portrait && !user?.name_show) return;
  shareCard({
    title: user.name_show || user.name || '贴吧用户',
    subtitle: user.name ? user.name : undefined,
    avatar: shareAvatarUrl(user.portrait),
    content: stripHtml(user.intro),
    stats: [
      { label: '吧龄', value: `${user.tb_age || 0}年` },
      { label: '发帖', value: user.post_num || 0 },
      { label: '获赞', value: user.total_agree_num || 0 },
      { label: 'IP', value: user.ip_address || '未知' }
    ],
    qrUrl: userUrl(user.portrait || uid.value)
  });
};

// Inject 定义
const openImageViewer = inject<(url: string) => void>('openImageViewer');
const updateTabMeta = inject<(info: { key: string | number; title: string; icon: string; icon_invert?: boolean }) => void>('updateTabMeta');

const fallbackActions = computed<LoginFallbackAction[]>(() => [
  {
    id: 'history',
    icon: 'history',
    label: '历史',
    onClick: () => history(),
  },
  {
    id: 'library',
    icon: 'inventory_2',
    label: '归档',
    onClick: () => emit('openLibrary'),
  },
  {
    id: 'collection',
    icon: 'collections_bookmark',
    label: '集锦',
    onClick: () => collectionStore.toggleDrawer(),
  },
  {
    id: 'service',
    icon: 'medical_services',
    label: '服务',
    onClick: openServiceCenter,
  },
]);

const getUserKey = (user: User | null): string =>
  user ? `${user.userId}:${user.username}:${user.bduss}` : '';

const loadMyPage = async (): Promise<void> => {
  try {
    isLoading.value = true;
    isThreadsLoading.value = true;
    messagesOpen.value = false;
    selectedMessageKey.value = '';
    contextThreadData.value = null;
    contextError.value = false;
    messageContextCache.clear();

    const user = await getCurrentUserOrNull();
    loadedUserKey.value = getUserKey(user);
    if (!user) {
      isLoggedIn.value = false;
      uid.value = '';
      returnData.value = { user: {} as TiebaUser };
      returnData2.value = [];
      returnData3.value = [];
      hasMore.value = false;
      return;
    }

    isLoggedIn.value = true;
    const cookie = `BDUSS=${user.bduss}; STOKEN=${user.stoken};`;
    const userId = await api.get_self_id(cookie);
    uid.value = userId;

    returnData.value = (await api.user_info(Number(userId), 1)).data;

    returnData2.value = (await api.get_reply_me(user.bduss, 1)).reply_list || [];
    hasMore.value = returnData2.value.length !== 0;
  } catch (error) {
    console.error('加载用户信息失败:', error);
  } finally {
    isLoading.value = false;
    isThreadsLoading.value = false;
    await nextTick();
    messageWorkspaceObserver?.disconnect();
    if (isLoggedIn.value && messageWorkspace.value) {
      messageWorkspaceObserver?.observe(messageWorkspace.value);
      const scrollport = messageWorkspace.value.closest<HTMLElement>('.component-container');
      if (scrollport) messageWorkspaceObserver?.observe(scrollport);
      updateMessageContextHeight();
    }
  }
};

// 初始化加载
onMounted(async (): Promise<void> => {
  updateTabMeta?.({ key: props.key_, title: '我的', icon: '/assets/user.svg', icon_invert: true });
  messageWorkspaceObserver = new ResizeObserver(entries => {
    for (const entry of entries) {
      if (entry.target === messageWorkspace.value && Math.abs(entry.contentRect.width - lastMessageWorkspaceWidth) >= 1) {
        lastMessageWorkspaceWidth = entry.contentRect.width;
        isNarrowMessagePane.value = entry.contentRect.width < 720;
      }
    }
    requestAnimationFrame(updateMessageContextHeight);
  });
  await loadMyPage();
});

watch(
  () => getUserKey(userStore.currentUser),
  (nextKey) => {
    if (loadedUserKey.value === null || nextKey === loadedUserKey.value) return;
    void loadMyPage();
  }
);

onBeforeUnmount(() => messageWorkspaceObserver?.disconnect());

// 切换页面
const switchPage = async (): Promise<void> => {
  if (!isLoggedIn.value) return;
  try {
    currentPage.value = 1;
    isThreadsLoading.value = true;
    const bduss = await getCurrentUserBduss();

    if (atReplyPage.value) {
      const response = await api.get_reply_me(bduss, 1);
      returnData2.value = response.reply_list || [];
      hasMore.value = returnData2.value.length !== 0;
    } else {
      const response = await api.get_at_me(bduss, 1);
      returnData3.value = response.at_list || [];
      hasMore.value = returnData3.value.length !== 0;
    }
  } catch (error) {
    console.error('切换页面失败:', error);
  } finally {
    isLoading.value = false;
    isThreadsLoading.value = false;
  }
};

// 滚动处理
const onScroll = (target: HTMLElement): void => {
  if (!isLoggedIn.value) return;
  updateMessageContextHeight();
  const { scrollTop, clientHeight, scrollHeight } = target;
  if (scrollTop + clientHeight + 20 >= scrollHeight) {
    if (!isThreadsLoading.value && hasMore.value) {
      nextPage();
    }
  }
};

// 加载下一页
const nextPage = async (): Promise<void> => {
  if (!isLoggedIn.value) return;
  try {
    currentPage.value++;
    const bduss = await getCurrentUserBduss();
    isThreadsLoading.value = true;

    if (atReplyPage.value) {
      const response = await api.get_reply_me(bduss, currentPage.value);
      const pageData = response.reply_list;

      if (Array.isArray(pageData) && pageData.length > 0) {
        returnData2.value = [...returnData2.value, ...pageData];
        hasMore.value = pageData.length !== 0;
      } else {
        hasMore.value = false;
      }
    } else {
      const response = await api.get_at_me(bduss, currentPage.value);
      const pageData = response.at_list;

      if (Array.isArray(pageData) && pageData.length > 0) {
        returnData3.value = [...returnData3.value, ...pageData];
        hasMore.value = pageData.length !== 0;
      } else {
        hasMore.value = false;
      }
    }
  } catch (error) {
    console.error('加载下一页失败:', error);
    hasMore.value = false;
  } finally {
    isThreadsLoading.value = false;
  }
};

// 历史记录
const history = (): void => {
  emit('openHistory');
};
</script>

<template>
  <Container ref="containerRef" :tab-key="props.key_" :scroll-key="`my-${props.key_}`" @yscroll="onScroll">
    <transition name="fade1">
      <LoginFallback v-if="!isLoading && !isLoggedIn" icon="person" title="未登录账号" description="登录账号以查看“我的”页面"
        :actions="fallbackActions" />
      <div v-else-if="!isLoading" class="my-root">
        <!-- 窄内容区“消息”二级页顶栏 -->
        <div v-if="subOpen" class="sub-head">
          <RippleButton class="sub-back" title="返回" @click="messagesOpen = false">
            <span class="material-symbols-outlined">arrow_back</span>
          </RippleButton>
          <span class="sub-title">消息</span>
        </div>

        <template v-if="!subOpen">
          <div class="bar-banner">
            <div class="image-container">
              <img class="background-image"
                :src="'https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/' + returnData.user.portrait"
                referrerpolicy="no-referrer">
            </div>
            <div class="banner-content">
              <RemoteImage kind="avatars" class="avatar"
                :src="'https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/' + returnData.user.portrait"
                referrerpolicy="no-referrer"
                @click="openImageViewer && openImageViewer('https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/' + returnData.user.portrait)" />
              <div>
                <div class="title">{{ returnData.user.name_show }} ({{ returnData.user.name }})
                  <RippleButton
                    style="padding: 4px; border-radius: 50%; background: transparent; box-shadow: none; vertical-align: middle;"
                    @click="handleShare" title="生成分享卡片">
                    <span class="material-symbols-outlined" style="font-size: 20px;">share</span>
                  </RippleButton>
                </div>
                <div class="description">{{ returnData.user.intro }}</div>
                <HorizontalMaskScroll class="tags">
                  <Tag>吧龄：{{ returnData.user.tb_age }}年</Tag>
                  <Tag>发帖：{{ returnData.user.post_num }}</Tag>
                  <Tag>获赞：{{ returnData.user.total_agree_num }}</Tag>
                  <Tag>{{ returnData.user.sex == 1 ? '♂' : '♀' }}</Tag>
                  <Tag>IP属地：{{ returnData.user.ip_address == '' ? '未知' : returnData.user.ip_address }}</Tag>
                </HorizontalMaskScroll>
              </div>
            </div>
          </div>

          <!-- 窄内容区：纵向入口列表 -->
          <div v-if="isNarrow" class="entry-list">
            <RippleButton v-for="entry in entries" :key="entry.id" class="entry" @click="entry.action">
              <div class="entry-inner">
                <span class="material-symbols-outlined">{{ entry.icon }}</span>
                <span class="entry-label">{{ entry.label }}</span>
                <span v-if="entry.sub" class="material-symbols-outlined entry-chevron">chevron_right</span>
              </div>
            </RippleButton>
          </div>

          <!-- 宽内容区：快捷入口按钮行 -->
          <div v-else class="pinned-thread-list">
            <RippleButton class="my-btn">
              <div class="button-content" @click="emit('openFavourite')"><span
                  class="material-symbols-outlined">favorite</span>收藏</div>
            </RippleButton>
            <RippleButton class="my-btn">
              <div class="button-content" @click="history()"><span class="material-symbols-outlined">history</span>历史
              </div>
            </RippleButton>
            <RippleButton class="my-btn">
              <div class="button-content" @click="emit('openLibrary')"><span
                  class="material-symbols-outlined">inventory_2</span>归档
              </div>
            </RippleButton>
            <RippleButton class="my-btn">
              <div class="button-content" @click="collectionStore.toggleDrawer()"><span
                  class="material-symbols-outlined">collections_bookmark</span>集锦
              </div>
            </RippleButton>
            <RippleButton class="my-btn">
              <div class="button-content" @click="emit('openUser', uid)"><span
                  class="material-symbols-outlined">gesture</span>主页</div>
            </RippleButton>
            <RippleButton class="my-btn" @click="openServiceCenter">
              <div class="button-content"><span class="material-symbols-outlined">medical_services</span>服务</div>
            </RippleButton>
          </div>
        </template>

        <!-- 消息区：宽内容区常驻；窄内容区仅作为“消息”二级页展示 -->
        <div v-if="!isNarrow || messagesOpen" class="message-section">

          <div class="message-head">
            <div style="font-size: 18px; font-weight: bold;">消息</div>
            <div style="margin-left: auto;">
              <RippleButton class="filter-button" :class="{ selected: atReplyPage }"
                @click="atReplyPage = true; switchPage()"
                style="background-color: transparent; box-shadow: none; padding: 5px 10px; justify-self: left;">
                <div style="display: flex; gap: 10px; align-items: center;">
                  <img src="/assets/reply.svg" width="18px" class="icon_">
                  <span>回复我的</span>
                </div>
              </RippleButton>
              <RippleButton class="filter-button" :class="{ selected: !atReplyPage }"
                @click="atReplyPage = false; switchPage()"
                style="background-color: transparent; box-shadow: none; padding: 5px 10px; justify-self: left;">
                <div style="display: flex; gap: 10px; align-items: center;">
                  <img src="/assets/at.svg" width="18px" class="icon_">
                  <span>提到我的</span>
                </div>
              </RippleButton>
            </div>
          </div>
          <div ref="messageWorkspace" class="message-workspace" :class="{ 'preview-enabled': showMessagePreview }">
            <section class="message-timeline" aria-label="消息时间线">
              <div v-if="!activeMessageEntries.length && !isThreadsLoading" class="message-empty">还没有消息</div>
              <article v-for="group in messageGroups" :key="group.key" class="message-group-card">
                <header class="message-group-header">
                  <span class="material-symbols-outlined">forum</span>
                  <div class="message-group-title">{{ group.title }}</div>
                </header>
                <div class="message-group-body">
                  <div v-for="item in group.entries" :key="item.key" class="message-event"
                    :class="{ selected: selectedMessage?.key === item.key }">
                    <span class="message-event-rail" aria-hidden="true"><span class="message-event-dot"></span></span>
                    <div class="message-event-content" role="button" tabindex="0"
                      :aria-pressed="selectedMessage?.key === item.key" @click="selectMessage(item)"
                      @keydown.enter.prevent="selectMessage(item)" @keydown.space.prevent="selectMessage(item)">
                      <div class="message-event-author">
                        <RemoteImage kind="avatars" class="message-event-avatar"
                          :src="item.user_portrait ? 'https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/' + item.user_portrait : '/assets/person.svg'" />
                        <span>{{ item.user_name }}</span>
                        <time class="message-event-time">{{ item.time ? getTimeInterval(item.time * 1000) : '时间未知'
                          }}</time>
                      </div>
                      <UserReplyContentDisplay :content="[{ type: 0, text: replaceEmoticonsWithImages(item.content) }]"
                        :createTime="String(item.time)" :showTime="false" />
                    </div>
                  </div>
                </div>
              </article>
              <div v-if="!hasMore" class="message-end">到底了</div>
            </section>
            <aside v-if="showMessagePreview" ref="messageContext" class="message-context" aria-label="帖子上下文">
              <template v-if="selectedMessage">
                <header class="message-context-header">
                  <h2>{{ contextThreadData?.data?.thread?.title || selectedMessage.title }}</h2>
                  <RippleButton class="message-context-open"
                    style="background: transparent; box-shadow: none; padding: 5px 8px;"
                    @click="onThreadClicked(selectedMessage.thread_id, selectedMessage)">
                    <div style="display: flex; gap: 10px; align-items: center;"><span>查看完整帖子</span><span
                        class="material-symbols-outlined">arrow_forward</span></div>

                  </RippleButton>
                </header>
                <div class="message-context-body">
                  <div v-if="contextLoading && !contextThreadData" class="message-context-placeholder">正在加载帖子上下文…</div>
                  <template v-else-if="contextThreadData">
                    <p v-if="contextError" class="message-context-error">帖子暂时无法加载，当前仅显示这条消息。</p>
                    <div class="message-context-floors">
                      <Reply v-for="(post, index) in contextThreadData.data.post_list" :key="post.id ?? index"
                        :forum-name="contextThreadData.data.forum.name"
                        :forum-avatar="contextThreadData.data.forum.avatar"
                        :thread-title="contextThreadData.data.thread.title"
                        :thread-author="String(contextThreadData.data.thread.author?.id ?? contextThreadData.data.post_list.find((floor: any) => Number(floor.floor) === 1)?.author_id ?? '')"
                        :thread-author-avatar="contextThreadData.data.thread.author?.portrait || ''"
                        :like="Number(post.agree?.agree_num || 0) - Number(post.agree?.disagree_num || 0)"
                        :user_name="post.author?.name_show || post.author?.user_name || post.name_show || post.user_name || '匿名用户'"
                        :uid="post.author?.id ?? post.author_id ?? 0"
                        :avatar="post.author?.portrait || post.user_portrait || 'default'"
                        :thread_content="post.content?.length === 0 || !Array.isArray(post.content) ? [{ type: 0, text: contextThreadData.data.thread.title }] : post.content"
                        :create_time="Number(post.time ?? post.create_time ?? 0)" :reply_num="0"
                        :tid="selectedMessage.thread_id" :pid="String(post.id)" :floor="Number(post.floor ?? 0)"
                        :is_lz="String(post.author_id) === String(contextThreadData.data.thread.author?.id ?? contextThreadData.data.post_list.find((floor: any) => Number(floor.floor) === 1)?.author_id ?? '')"
                        :level="post.author?.level_id || post.level_id || 0"
                        :ip_address="post.author?.ip_address || post.ip_address || ''"
                        @openUser="emit('openUser', String($event))" />
                    </div>
                  </template>
                </div>
              </template>
              <div v-else class="message-context-placeholder">选择一条消息以查看帖子上下文</div>
            </aside>
          </div>
        </div>
      </div>
    </transition>
    <transition name="fade1">
      <Loading class="loading-box" v-if="isLoading || isThreadsLoading"></Loading>
    </transition>
  </Container>
</template>

<style scoped>
/* 窄内容区“消息”二级页顶栏 */
.sub-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px 4px;
}

.sub-back {
  display: inline-flex;
  padding: 6px;
  border-radius: 50%;
  background: transparent;
  box-shadow: none;
}

.sub-title {
  font-size: 16px;
  font-weight: bold;
}

.entry-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 12px;
}

.entry {
  width: 100%;
  padding: 12px 14px;
  text-align: left;
  background-color: rgba(var(--text-color), 0.04);
  box-shadow: none;
}

.entry-inner {
  display: flex;
  align-items: center;
  gap: 12px;
}

.entry-label {
  flex: 1;
  min-width: 0;
}

.entry-chevron {
  opacity: 0.4;
}

.button-content {
  display: flex;
  gap: 10px;
}

.my-btn {
  width: fit-content;
  height: fit-content;
  background-color: rgba(var(--background-color), 0.3);
}

.tags {
  margin-top: 5px;
}

.thread-filter {
  width: 80%;
  margin: 0 auto;
}

.message-section {
  container-type: inline-size;
  width: 80%;
  margin: 0 auto;
}

.message-workspace {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 18px;
  width: 100%;
  min-width: 0;
  padding: 8px 0 24px;
}

.message-workspace.preview-enabled {
  grid-template-columns: minmax(260px, 0.9fr) minmax(320px, 1.1fr);
  align-items: start;
}

.message-timeline {
  display: flex;
  min-width: 0;
  flex-direction: column;
}

.message-group-card {
  min-width: 0;
  margin-bottom: 14px;
}

.message-group-header {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 2px 0 5px;
  color: rgba(var(--text-color), 0.64);
}

.message-group-header .material-symbols-outlined {
  font-size: 18px;
  opacity: 0.7;
}

.message-group-title {
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.message-group-body {
  padding: 3px 0 5px;
}

.message-event {
  position: relative;
  display: grid;
  grid-template-columns: 22px minmax(0, 1fr);
  margin-bottom: 9px;
}

.message-event-rail {
  position: relative;
  display: flex;
  justify-content: center;
}

.message-event-rail::before {
  position: absolute;
  top: -9px;
  bottom: 0;
  width: 1px;
  background: rgba(var(--primary-color), 0.26);
  content: '';
}

.message-event:first-child .message-event-rail::before {
  top: 17px;
}

.message-event:last-child .message-event-rail::before {
  bottom: -5px;
}

.message-event-dot {
  position: relative;
  z-index: 1;
  flex: 0 0 10px;
  width: 10px;
  height: 10px;
  margin-top: 11px;
  border: 2px solid rgb(var(--primary-color));
  border-radius: 50%;
  background: rgb(var(--background-color));
}

.message-event.selected .message-event-dot {
  background: rgb(var(--primary-color));
  box-shadow: 0 0 0 3px rgba(var(--primary-color), 0.12);
}

.message-event-content {
  min-width: 0;
  padding: 10px 13px 12px;
  border-radius: 10px;
  cursor: pointer;
  transition: background-color 150ms ease;
  background-color: transparent;
}


.message-event-content:focus-visible {
  outline: 2px solid rgba(var(--primary-color), 0.65);
}

.message-event-time {
  margin-left: auto;
  color: rgba(var(--text-color), 0.52);
  font-size: 11px;
  white-space: nowrap;
}

.message-event-author {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 5px;
  color: rgba(var(--text-color), 0.64);
  font-size: 12px;
}

.message-event-avatar {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  flex: 0 0 auto;
}

.message-event-content :deep(.thread) {
  width: 100%;
  padding: 0;
}

.message-event-content :deep(.thread-content) {
  line-height: 1.55;
}

.message-end,
.message-empty {
  padding: 16px 8px;
  color: rgba(var(--text-color), 0.52);
  font-size: 13px;
  text-align: center;
}

.message-context {
  position: sticky;
  top: 24px;
  display: flex;
  min-width: 0;
  height: var(--message-context-height, 320px);
  min-height: 320px;
  flex-direction: column;
  overflow: hidden;
}

.message-context-header {
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.message-context-header h2 {
  min-width: 0;
  margin: 0 0 10px;
  overflow: hidden;
  font-size: 18px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.message-context-open {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  font-size: 13px;
  opacity: 0.72;
  white-space: nowrap;
}

.message-context-open:hover {
  opacity: 1;
}

.message-context-open .material-symbols-outlined {
  font-size: 16px;
}

.message-context-body {
  display: flex;
  min-height: 0;
  flex: 1;
  overflow: hidden;
}

.message-context-floors {
  display: flex;
  width: 100%;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  gap: 10px;
  overflow-y: auto;
}

.message-context-floors :deep(.thread) {
  width: 100%;
  min-width: 0;
  padding: 0;
}

.message-context-placeholder {
  padding: 22px 12px;
  color: rgba(var(--text-color), 0.55);
  font-size: 13px;
  text-align: center;
}

.message-context-error {
  position: absolute;
  z-index: 2;
  top: 8px;
  right: 8px;
  margin: 0;
  padding: 5px 8px;
  border-radius: 5px;
  background: rgba(var(--background-color), 0.82);
  color: rgba(var(--text-color), 0.58);
  font-size: 11px;
}

@container (max-width: 719px) {
  .message-workspace {
    display: block;
  }
}

.message-head {
  display: flex;
  gap: 20px;
  margin-bottom: 10px;
  margin-top: 40px;
  align-items: center;
  flex-wrap: wrap;
}

.thread-list {
  padding: 10px;
  border-radius: 5px;
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-items: center;
  justify-content: center;
}

.pinned-thread-list {
  padding: 10px;
  border-radius: 5px;
  position: relative;
  display: flex;
  flex-direction: row;
  gap: 8px;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
}



.banner-content .description {
  margin-top: 5px;
}

/* 横幅：背景图绝对定位铺底，内容走常规流，横幅随内容撑高（至少 200px），
   窄内容区标题/标签换行变高时不会盖住下方入口列表 */
.banner-content {
  position: relative;
  box-sizing: border-box;
  padding: 75px 45px 15px;
  display: flex;
  gap: 30px;
}

.banner-content>div {
  min-width: 0;
}







.bar-banner .avatar {
  border-radius: 80px;
}

.bar-banner {
  min-height: 200px;
}
</style>
