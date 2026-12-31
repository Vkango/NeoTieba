<script setup lang="ts">
import { ref, computed, onMounted, onBeforeUnmount, nextTick, inject, provide, watch, type Ref } from 'vue';
import { PAGE_TAB_KEY } from '@/composables/useOpenedThreadHighlight';
import { useApiStore, useUserStore, useSettingsStore } from '@/stores';
import Reply from '@/components/thread/Reply.vue';
import UserReplyContentDisplay from '@/components/reply/UserReplyContentDisplay.vue';
import type { OpenThreadOptions } from '@/types/navigation';
import { sanitize } from '@/utils/sanitizer';
import { getTimeInterval } from '@/utils/helper';

// 类型定义
interface Props {
  uid: number;
  key_: number;
}

interface Emits {
  (e: 'setTabInfo', info: { key: number; title: string; icon: string }): void;
  (e: 'openThread', id: string | number, options?: OpenThreadOptions): void;
  (e: 'openBar', barName: string): void;
  (e: 'openUser', uid: string | number): void;
}

interface UserData {
  user: {
    name_show: string;
    portrait: string;
    [key: string]: any;
  };
}

interface UserCardData {
  data: {
    honor: {
      grade: Record<string, {
        forum_list: string[];
      }>;
    };
  };
}

interface PostItem {
  [key: string]: any;
}

interface ReplyGroup {
  key: string;
  thread_id: string;
  title: string;
  user_name: string;
  user_portrait: string;
  replies: ReplyEntry[];
}

interface ReplyEntry extends PostItem {
  key: string;
  thread_id: string;
  title: string;
  user_name: string;
  user_portrait: string;
  forum_name: string;
  create_time: number;
  replyContent: any[];
  source: PostItem;
}

function mapUserPost(item: any): PostItem {
  const content = Array.isArray(item?.content) ? item.content : [];
  return {
    ...item,
    thread_id: String(item?.thread_id ?? ''),
    user_name: item?.user_name ?? '',
    name_show: item?.name_show ?? item?.user_name ?? '',
    user_portrait: item?.user_portrait ?? '',
    title: item?.title ?? '',
    content: content.map((block: any) => ({
      postContent: Array.isArray(block?.post_content) ? block.post_content : [],
      createTime: Number(block?.create_time ?? 0),
    })),
  };
}

interface FollowBarItem {
  forum_name: string;
  level_id: string | number;
}

// Props & Emits
const props = defineProps<Props>();
provide(PAGE_TAB_KEY, props.key_);
const emit = defineEmits<Emits>();
const settingsStore = useSettingsStore();

// Injects
const openImageViewer = inject<(url: string) => void>('openImageViewer');
const updateTabMeta = inject<(info: {
  key: number;
  title: string;
  icon: string;
  icon_invert?: boolean;
  authorName?: string;
  authorUid?: string;
  authorIcon?: string;
}) => void>('updateTabMeta');

// State
const returnData: Ref<UserData> = ref({ user: { name_show: '', portrait: '' } });
const returnData1: Ref<UserCardData> = ref({ data: { honor: { grade: {} } } });
const returnData2: Ref<PostItem[]> = ref([]);
const isLoading = ref<boolean>(true);
const isThreadsLoading = ref<boolean>(true);
const FollowBarList: Ref<FollowBarItem[]> = ref([]);
const currentPage = ref<number>(1);
const hasMore = ref<boolean>(true);
const userTab = ref<'replies' | 'bars'>('replies');
const replyEntries = computed<ReplyEntry[]>(() => returnData2.value.flatMap((item, itemIndex) => {
  const blocks = item.content.length ? item.content : [{ postContent: [], createTime: Number(item.create_time ?? 0) }];
  return blocks.map((block: any, blockIndex: number) => ({
    key: `${item.thread_id}-${item.post_id ?? item.pid ?? item.create_time ?? itemIndex}-${block.createTime ?? blockIndex}-${blockIndex}`,
    thread_id: String(item.thread_id ?? ''),
    title: item.title || '无标题帖子',
    user_name: `${item.name_show || item.user_name || '贴吧用户'}${item.user_name ? ` (${item.user_name})` : ''}`,
    user_portrait: item.user_portrait || '',
    forum_name: item.forum_name || '',
    create_time: Number(block.createTime ?? item.create_time ?? 0),
    replyContent: Array.isArray(block.postContent) ? block.postContent : [],
    source: item,
  }));
}));
const selectedReply = ref<ReplyEntry | null>(null);
const formatReplyTime = (item: ReplyEntry): string => item.create_time
  ? getTimeInterval(Number(item.create_time) * 1000)
  : '时间未知';
const replyGroups = computed<ReplyGroup[]>(() => {
  const groups: ReplyGroup[] = [];
  for (const entry of replyEntries.value) {
    const threadId = entry.thread_id;
    const previous = groups[groups.length - 1];
    if (previous && threadId && previous.thread_id === threadId) {
      previous.replies.push(entry);
      continue;
    }
    groups.push({
      key: `thread-${threadId || entry.key}-${entry.key}`,
      thread_id: threadId,
      title: entry.title,
      user_name: entry.user_name,
      user_portrait: entry.user_portrait,
      replies: [entry],
    });
  }
  return groups;
});
const replyWorkspace = ref<HTMLElement | null>(null);
const replyContext = ref<HTMLElement | null>(null);
const userPageContainer = ref<{ getScrollElement: () => HTMLElement | null } | null>(null);
const loadingPosition = ref<Record<string, string>>({ left: '30px', bottom: '20px' });
const isNarrowReplyPane = ref(false);
const showReplyPreview = computed(() => settingsStore.replyContextPreview && !isNarrowReplyPane.value);
const contextThreadData = ref<PostItem | null>(null);
const contextLoading = ref(false);
const contextError = ref(false);
const threadContextCache = new Map<string, PostItem | null>();
let replyWorkspaceObserver: ResizeObserver | undefined;
let lastObservedWorkspaceWidth = -1;
let lastObservedScrollportHeight = -1;

const updateLoadingPosition = (): void => {
  const scrollport = userPageContainer.value?.getScrollElement();
  if (!scrollport) return;
  const rect = scrollport.getBoundingClientRect();
  const clientLeft = rect.left + scrollport.clientLeft;
  const clientBottom = rect.top + scrollport.clientTop + scrollport.clientHeight;
  const visibleBottom = Math.min(window.innerHeight, clientBottom);
  loadingPosition.value = {
    left: `${Math.max(0, clientLeft + 30)}px`,
    bottom: `${Math.max(0, window.innerHeight - visibleBottom) + 20}px`,
  };
};

watch(showReplyPreview, enabled => {
  if (enabled && selectedReply.value) void loadOriginalPost(selectedReply.value);
});

const updateReplyContextHeight = (): void => {
  const context = replyContext.value;
  const scrollport = replyWorkspace.value?.closest<HTMLElement>('.component-container');
  if (!context || !scrollport) return;
  const viewport = scrollport.getBoundingClientRect();
  const current = context.getBoundingClientRect();
  const top = Math.max(viewport.top + 12, current.top);
  const available = Math.round(Math.max(320, viewport.bottom - top - 12));
  const currentHeight = Number.parseFloat(context.style.getPropertyValue('--reply-context-height'));
  if (!Number.isFinite(currentHeight) || Math.abs(currentHeight - available) >= 2) {
    context.style.setProperty('--reply-context-height', `${available}px`);
  }
};

// API实例
const apiStore = useApiStore();
const userStore = useUserStore();
const api = apiStore.getApi();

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
    qrUrl: userUrl(user.portrait || String(props.uid))
  });
};

// 加载下一页
const nextPage = async (): Promise<void> => {
  try {
    const page = currentPage.value + 1;
    isThreadsLoading.value = true;

    const response = await api.user_post(props.uid, page);
    const pageData = response?.data?.post_list;

    if (Array.isArray(pageData) && pageData.length > 0) {
      currentPage.value = page;
      returnData2.value = [...returnData2.value, ...pageData.map(mapUserPost)];
      hasMore.value = pageData.length !== 0;
    } else {
      hasMore.value = false;
    }
  } catch (error) {
    console.error('加载下一页失败:', error);
    hasMore.value = false;
  } finally {
    isThreadsLoading.value = false;
  }
};

// 线程点击处理
const onThreadClicked = (id: string | number, item?: ReplyEntry | PostItem | null): void => {
  const source = item && 'source' in item ? item.source : item;
  const floor = Number(source?.floor ?? source?.post_floor ?? source?.post_no ?? 0);
  emit('openThread', id, floor > 0 ? { floor } : undefined);
};

const selectReply = (item: ReplyEntry): void => {
  if (!showReplyPreview.value) {
    onThreadClicked(item.thread_id, item);
    return;
  }
  selectedReply.value = item;
  void loadOriginalPost(item);
};

const buildContextReply = (item: ReplyEntry): PostItem => {
  const source = item.source;
  const authorId = String(source.author_id ?? source.uid ?? '0');
  const author = {
    id: authorId,
    user_name: source.user_name ?? '',
    name_show: source.name_show ?? source.user_name ?? '贴吧用户',
    portrait: source.user_portrait ?? '',
    level_id: source.level_id ?? 0,
    ip_address: source.ip_address ?? '',
  };
  return {
    ...source,
    id: String(source.post_id ?? source.pid ?? source.id ?? item.key),
    author_id: authorId,
    author,
    content: item.replyContent,
    time: item.create_time,
    floor: Number(source.floor ?? source.post_floor ?? source.post_no ?? 0),
    agree: source.agree ?? { agree_num: Number(source.agree_num ?? 0), disagree_num: 0 },
    sub_post_number: Number(source.sub_post_number ?? 0),
  };
};

const makeContextThreadData = (response: PostItem | null, item: ReplyEntry): PostItem => {
  const reply = buildContextReply(item);
  const data = response?.data;
  const firstPost = Array.isArray(data?.post_list)
    ? data.post_list.find((post: any) => Number(post?.floor) === 1) ?? data.post_list[0]
    : null;
  const users = Array.isArray(data?.user_list) ? [...data.user_list] : [];
  const firstPostAuthor = firstPost?.author
    ?? data?.thread?.author
    ?? users.find((user: any) => String(user.id) === String(firstPost?.author_id));
  const enrichedFirstPost = firstPost ? { ...firstPost, author: firstPostAuthor } : null;
  const replyAuthor = reply.author;
  if (replyAuthor && !users.some((user: any) => String(user.id) === String(reply.author_id))) users.push(replyAuthor);
  return {
    ...(response ?? {}),
    data: {
      ...(data ?? {}),
      thread: data?.thread
        ? { ...data.thread, author: data.thread.author ?? firstPostAuthor }
        : { title: item.title, author: firstPostAuthor ?? null, reply_num: 0 },
      forum: data?.forum ?? { name: item.forum_name, avatar: '' },
      user_list: users,
      post_list: [...(enrichedFirstPost ? [enrichedFirstPost] : []), reply],
      page: { ...(data?.page ?? {}), has_more: false, total_page: 1 },
    },
  };
};

const loadOriginalPost = async (item: ReplyEntry): Promise<void> => {
  const threadId = String(item.thread_id ?? '');
  if (!threadId) return;
  contextThreadData.value = null;
  contextError.value = false;
  contextLoading.value = true;
  try {
    let response = threadContextCache.get(threadId);
    if (response === undefined) {
      const user = userStore.currentUser;
      const fetched = await api.get_post(threadId, 1, 30, 0, false, false, user?.bduss ?? '', 10, user?.stoken ?? '');
      response = fetched?.data ? fetched : null;
      threadContextCache.set(threadId, response ?? null);
    }
    if (selectedReply.value?.key === item.key) contextThreadData.value = makeContextThreadData(response ?? null, item);
  } catch (error) {
    console.error('加载回复上下文失败:', error);
    threadContextCache.set(threadId, null);
    if (selectedReply.value?.key === item.key) {
      contextError.value = true;
      contextThreadData.value = makeContextThreadData(null, item);
    }
  } finally {
    if (selectedReply.value?.key === item.key) contextLoading.value = false;
  }
};

// 生命周期
onMounted(async (): Promise<void> => {
  replyWorkspaceObserver = new ResizeObserver(entries => {
    updateLoadingPosition();
    let shouldUpdateContextHeight = false;
    for (const entry of entries) {
      if (entry.target === replyWorkspace.value && Math.abs(entry.contentRect.width - lastObservedWorkspaceWidth) >= 1) {
        lastObservedWorkspaceWidth = entry.contentRect.width;
        isNarrowReplyPane.value = entry.contentRect.width < 720;
        shouldUpdateContextHeight = true;
      } else if (entry.target !== replyWorkspace.value
        && Math.abs(entry.contentRect.height - lastObservedScrollportHeight) >= 1) {
        lastObservedScrollportHeight = entry.contentRect.height;
        shouldUpdateContextHeight = true;
      }
    }
    if (shouldUpdateContextHeight) requestAnimationFrame(updateReplyContextHeight);
  });
  const scrollport = userPageContainer.value?.getScrollElement();
  if (scrollport) replyWorkspaceObserver.observe(scrollport);
  window.addEventListener('resize', updateLoadingPosition);
  window.addEventListener('scroll', updateLoadingPosition, true);
  updateLoadingPosition();
  try {
    isLoading.value = true;
    isThreadsLoading.value = true;

    // 加载用户信息
    const userInfo = await api.user_info(Number(props.uid), 1);
    returnData.value = { ...userInfo.data, user: userInfo.data?.user ?? returnData.value.user };
    console.log('用户信息:', returnData.value);

    // 加载用户卡片
    returnData1.value = await api.userCard(returnData.value.user.portrait);

    // 加载用户帖子
    const postResponse = await api.user_post(props.uid);
    const post_list = postResponse.data.post_list;

    if (Array.isArray(post_list)) {
      returnData2.value = post_list.map(mapUserPost);
      hasMore.value = post_list.length !== 0;
      if (returnData2.value[0]) {
        const firstReply = replyEntries.value[0];
        selectedReply.value = firstReply ?? null;
        if (firstReply && showReplyPreview.value) void loadOriginalPost(firstReply);
      }
    } else {
      hasMore.value = false;
    }

    // 设置标签信息
    const portraitUrl = returnData.value.user.portrait
      ? `https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/${returnData.value.user.portrait}`
      : '/assets/person.svg'; // Use a default icon if portrait is missing

    updateTabMeta?.({
      key: props.key_,
      title: `${returnData.value.user.name_show}的贴吧`,
      icon: portraitUrl,
      icon_invert: !returnData.value.user.portrait,
      authorName: returnData.value.user.name_show || returnData.value.user.name || undefined,
      authorUid: String(props.uid),
      ...(returnData.value.user.portrait ? { authorIcon: portraitUrl } : {})
    });

    // 处理关注吧列表
    try {
      const gradeEntries = Object.entries(returnData1.value.data.honor.grade);
      for (const [level, info] of gradeEntries) {
        for (const forumName of info.forum_list) {
          FollowBarList.value.push({
            forum_name: forumName,
            level_id: level
          });
        }
      }
    } catch (error) {
      console.error('处理关注吧列表失败:', error);
    }
  } catch (error) {
    console.error('加载用户数据失败:', error);
  } finally {
    isLoading.value = false;
    isThreadsLoading.value = false;
    await nextTick();
    if (replyWorkspace.value) {
      replyWorkspaceObserver?.observe(replyWorkspace.value);
      const scrollport = replyWorkspace.value.closest<HTMLElement>('.component-container');
      if (scrollport) replyWorkspaceObserver?.observe(scrollport);
      updateReplyContextHeight();
    }
  }
});

onBeforeUnmount(() => {
  replyWorkspaceObserver?.disconnect();
  window.removeEventListener('resize', updateLoadingPosition);
  window.removeEventListener('scroll', updateLoadingPosition, true);
});

const onScroll = (target: any) => {
  updateReplyContextHeight();
  if ((target.scrollTop + target.clientHeight + 20 >= target.scrollHeight)) {
    if (isThreadsLoading.value || hasMore.value !== true) {
      return;
    }
    nextPage();
  }
}
</script>

<template>
  <Container ref="userPageContainer" class="user-page-container" :tab-key="props.key_"
    :scroll-key="`user-${props.key_}`" @yscroll="onScroll">
    <transition name="fade1">
      <div v-if="!isLoading">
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
              @click="() => openImageViewer && openImageViewer('https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/' + returnData.user.portrait)" />
            <div>
              <div class="title">{{ returnData.user.name_show }} ({{ returnData.user.name }})
                <RippleButton
                  style="padding: 4px; border-radius: 50%; background: transparent; box-shadow: none; vertical-align: middle;"
                  @click="handleShare" title="生成分享卡片">
                  <span class="material-symbols-outlined" style="font-size: 20px;">share</span>
                </RippleButton>
              </div>
              <div class="description" v-html="sanitize(returnData.user.intro == '' ? '没有签名喵' : returnData.user.intro)">
              </div>
              <HorizontalMaskScroll class="tags" :gap="0">
                <Tag>吧龄：{{ returnData.user.tb_age }}年</Tag>
                <Tag>发帖：{{ returnData.user.post_num }}</Tag>
                <Tag>获赞：{{ returnData.user.total_agree_num }}</Tag>
                <Tag>{{ returnData.user.sex == 1 ? '♂' : '♀' }}</Tag>
                <Tag>IP属地：{{ returnData.user.ip_address == '' ? '未知' : returnData.user.ip_address }}</Tag>
              </HorizontalMaskScroll>
            </div>
          </div>
        </div>

        <div class="content">
          <div class="user-main">
            <div class="user-tabs">
              <RippleButton class="filter-button" :class="{ selected: userTab === 'replies' }"
                style="background-color: transparent; box-shadow: none; padding: 5px 10px;"
                @click="userTab = 'replies'">
                <div style="display: flex; gap: 10px; align-items: center;">
                  <img src="/assets/reply.svg" width="18px" class="icon_">
                  <span>回复</span>
                </div>
              </RippleButton>
              <RippleButton class="filter-button" :class="{ selected: userTab === 'bars' }"
                style="background-color: transparent; box-shadow: none; padding: 5px 10px;" @click="userTab = 'bars'">
                <div style="display: flex; gap: 10px; align-items: center;">
                  <img src="/assets/home.svg" width="18px" class="icon_">
                  <span>关注的吧</span>
                </div>
              </RippleButton>
            </div>
            <div v-if="userTab === 'replies'" ref="replyWorkspace" class="reply-workspace"
              :class="{ 'preview-enabled': showReplyPreview }">
              <section class="reply-list" aria-label="回复时间线">
                <div v-if="!returnData2.length && !isThreadsLoading" class="reply-empty">还没有回复</div>
                <article v-for="group in replyGroups" :key="group.key" class="reply-group-card">
                  <header class="reply-group-header">
                    <RemoteImage kind="avatars" class="reply-group-avatar"
                      :src="'https://gss0.bdstatic.com/6LZ1dD3d1sgCo2Kml5_Y_D3/sys/portrait/item/' + group.user_portrait" />
                    <div class="reply-group-heading">
                      <div class="reply-group-user">{{ group.user_name }}</div>
                      <div class="reply-group-title">{{ group.title }}</div>
                    </div>
                  </header>
                  <div class="reply-group-body">
                    <div v-for="(item, replyIndex) in group.replies" :key="item.key" class="group-reply"
                      :class="{ selected: selectedReply?.key === item.key }">
                      <span class="group-reply-rail" aria-hidden="true"><span class="group-reply-dot"></span></span>
                      <div class="group-reply-content" role="button" tabindex="0"
                        :aria-pressed="selectedReply?.key === item.key" @click="selectReply(item)"
                        @keydown.enter.prevent="selectReply(item)" @keydown.space.prevent="selectReply(item)">
                        <time v-if="replyIndex === 0 || formatReplyTime(group.replies[replyIndex - 1]) !== formatReplyTime(item)"
                          class="group-reply-time">
                          {{ formatReplyTime(item) }}
                        </time>
                        <UserReplyContentDisplay :content="item.replyContent" :createTime="String(item.create_time)"
                          :showTime="false" />
                      </div>
                    </div>
                  </div>
                </article>
                <div v-if="!hasMore" class="reply-end">到底了</div>
              </section>
              <aside v-if="showReplyPreview" ref="replyContext" class="reply-context" aria-label="帖子上下文">
                <template v-if="selectedReply">
                  <header class="context-header">
                    <h2>{{ selectedReply.title || '无标题帖子' }}</h2>
                    <RippleButton class="context-open-button"
                      style="background-color: transparent; box-shadow: none; padding: 5px 8px;"
                      @click="onThreadClicked(selectedReply.thread_id, selectedReply)">
                      <div style="display: flex; gap: 10px; align-items: center;">查看完整帖子 <span
                          class="material-symbols-outlined">arrow_forward</span></div>

                    </RippleButton>
                  </header>
                  <div class="context-body">
                    <div v-if="contextLoading && !contextThreadData" class="context-placeholder">正在加载帖子上下文…</div>
                    <template v-else-if="contextThreadData">
                      <p v-if="contextError" class="context-error">原帖暂时无法加载，当前仅显示这条回复。</p>
                      <HorizontalMaskScroll class="context-floor-list">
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
                          :tid="selectedReply.thread_id" :pid="String(post.id)" :floor="Number(post.floor ?? 0)"
                          :is_lz="String(post.author_id) === String(contextThreadData.data.thread.author?.id ?? contextThreadData.data.post_list.find((floor: any) => Number(floor.floor) === 1)?.author_id ?? '')"
                          :level="post.author?.level_id || post.level_id || 0"
                          :ip_address="post.author?.ip_address || post.ip_address || ''"
                          @openUser="emit('openUser', $event)" />
                      </HorizontalMaskScroll>
                    </template>
                  </div>
                </template>
                <div v-else class="context-placeholder context-empty">选择一条回复以查看帖子上下文</div>
              </aside>
            </div>
            <div v-else class="bar-section">
              <div class="bar-buttons">
                <div class="bar-button" data-kb-item v-for="item in FollowBarList"
                  @click="emit('openBar', item.forum_name)">
                  <span class="bar-name">{{ item.forum_name }} </span>
                  <span class="level"
                    :class="{ 'color1': Number(item.level_id) >= 0 && Number(item.level_id) < 4, 'color2': Number(item.level_id) >= 4 && Number(item.level_id) < 10, 'color3': Number(item.level_id) >= 10 && Number(item.level_id) < 16, 'color4': Number(item.level_id) > 16 }">{{
                      item.level_id }}</span>
                </div>
              </div>
              <div v-if="FollowBarList.length < 1">没有关注的吧</div>
            </div>
          </div>
        </div>
      </div>
    </transition>
  </Container>
  <Teleport to="body">
    <transition name="fade1">
      <div v-if="isThreadsLoading" class="user-loading-overlay" :style="loadingPosition" aria-live="polite">
        <Loading class="loading-box user-loading-box"></Loading>
      </div>
    </transition>
  </Teleport>
</template>

<style scoped>
.user-loading-overlay {
  position: fixed;
  z-index: 1000;
  pointer-events: none;
}

.user-loading-overlay :deep(.user-loading-box) {
  position: static;
}

hr {
  opacity: 0.1;
}

.level {
  margin: 10px;
}

.bar-button {
  padding: 10px 15px;
  border: 1px solid rgba(var(--text-color), 0.05);
  border-radius: 5px;
  transition: border-color 0.18s ease, background-color 0.18s ease;
}

.bar-button:hover {
  border-color: rgba(var(--primary-color), 0.5);
}

.bar-button.kb-cursor {
  outline: 2px solid rgba(var(--primary-color), 0.75);
  outline-offset: 2px;
  border-color: rgba(var(--primary-color), 0.75);
}

.user-main {
  width: 80%;
  min-width: 0;
}


.reply-workspace {
  container-type: inline-size;
  width: 100%;
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 18px;
  align-items: start;
  padding: 8px 0 24px;
}

.reply-workspace.preview-enabled {
  grid-template-columns: minmax(260px, 0.9fr) minmax(320px, 1.1fr);
}

.reply-list {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.reply-group-card {
  min-width: 0;
  margin: 0 0 14px;
}

.reply-group-header {
  display: flex;
  align-items: center;
  gap: 10px;
}

.reply-group-avatar {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  flex: 0 0 auto;
}

.reply-group-heading {
  min-width: 0;
  flex: 1;
}

.reply-group-user {
  margin-top: 3px;
  overflow: hidden;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
  opacity: 0.5;
}

.reply-group-title {
  font-size: 13px;
  font-weight: 650;
}


.reply-group-body {
  padding: 3px 0 5px;
}

.group-reply {
  display: grid;
  grid-template-columns: 22px minmax(0, 1fr);
  position: relative;
  margin-bottom: 9px;
}

.group-reply-rail {
  position: relative;
  display: flex;
  justify-content: center;
}

.group-reply-rail::before {
  content: '';
  position: absolute;
  top: -9px;
  bottom: 0px;
  width: 1px;
  background: rgba(var(--primary-color), 0.26);
}

.group-reply:first-child .group-reply-rail::before {
  top: 17px;
}

.group-reply:last-child .group-reply-rail::before {
  bottom: -5px;
}

.group-reply-dot {
  display: block;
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

.group-reply.selected .group-reply-dot {
  border-color: rgb(var(--primary-color));
  background: rgb(var(--primary-color));
  box-shadow: 0 0 0 3px rgba(var(--primary-color), 0.12);
}

.group-reply-content {
  min-width: 0;
  padding: 11px 13px 13px;
  border-radius: 10px;
  color: inherit;
  text-align: left;
  cursor: pointer;
  transition: background-color 150ms ease;
}


.group-reply-content:focus-visible {
  outline: 2px solid rgba(var(--primary-color), 0.65);
}

.group-reply-time {
  display: block;
  margin: 0 0 5px;
  color: rgba(var(--text-color), 0.52);
  font-size: 11px;
}

.group-reply-content :deep(.thread) {
  width: 100%;
  padding: 0;
}

.group-reply-content :deep(.thread-content) {
  line-height: 1.55;
}

.reply-end,
.reply-empty {
  padding: 16px 8px;
  text-align: center;
  color: rgba(var(--text-color), 0.52);
  font-size: 13px;
}

.context-floor-list :deep(.thread) {
  padding: 0;
}

.reply-context {
  position: sticky;
  top: 24px;
  box-sizing: border-box;
  min-width: 0;
  height: var(--reply-context-height, 320px);
  min-height: 320px;
  max-height: none;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.context-label {
  display: flex;
  align-items: center;
  gap: 7px;
  color: rgba(var(--text-color), 0.55);
  font-size: 12px;
}

.context-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
}

.context-header h2 {
  min-width: 0;
  margin: 0;
  margin-bottom: 10px;
  font-size: 18px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}


.context-body {
  display: flex;
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.context-error {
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

.context-floor-list {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 100%;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
}

.context-floor-list :deep(.thread) {
  width: 100%;
  min-width: 0;
}

.context-placeholder {
  padding: 22px 12px;
  color: rgba(var(--text-color), 0.55);
  text-align: center;
  font-size: 13px;
}

.context-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 16px;
  border-top: 1px solid rgba(var(--text-color), 0.09);
}

.context-open-button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex: 0 0 auto;
  white-space: nowrap;
  font-size: 13px;
  opacity: 0.72;
  transition: opacity 0.2s ease;
}

.context-open-button:hover {
  opacity: 1;
}

.context-open-button .material-symbols-outlined {
  font-size: 16px;
}

@container (max-width: 719px) {
  .reply-list {
    display: block;
    box-sizing: border-box;
    width: 100%;
  }

  .reply-workspace {
    display: block;
  }
}

.user-tabs {
  display: flex;
  gap: 4px;
  margin: 10px 0 6px;
}

.bar-section {
  padding: 4px 0;
}

.my-btn {
  width: 200px;
  height: 200px;
}

.tags {
  margin-top: 5px;
}

.thread-filter {
  width: 90%;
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

.content {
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
   窄内容区标题/标签换行变高时不会与下方内容重叠 */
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

.bar-buttons {
  width: 100%;
  background-color: transparent;
  box-shadow: none;
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}
</style>
