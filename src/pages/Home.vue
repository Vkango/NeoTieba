<template>
  <Container :tab-key="props.key_" :scroll-key="`home-${props.key_}`" @yscroll="onScroll">
    <transition name="fade1">
      <LoginFallback v-if="!isLoading && !isLoggedIn" icon="home" title="登录后查看首页" description="登录账号后即可浏览首页推荐" />
      <div v-else-if="!isLoading" class="bgr">
        <div class="list-title">为你推荐</div>
        <div class="thread-list">
          <Thread class="thread--full-width" :tid="item.id" :uid="item.author.id"
            @openUser="emit('openUser', item.author.id)" @openThread="emit('openThread', item.id)"
            v-for="item in threadList" :key="item.id" :thread_title="item.title"
            :media="(item.media || []) as MediaItem[]" :user_name="item.author.display_name || item.author.user_name"
            :avatar="item.author.portrait"
            :thread_content="item.rich_abstract?.length === 0 || !Array.isArray(item.rich_abstract) ? [{ type: 0, text: item.title }] : item.rich_abstract"
            :create_time="item.last_time_int" :reply_num="item.reply_num" :fromBar="item.forum.forum_name"
            :fromBarAvatar="item.forum.forum_avatar"></Thread>
        </div>
      </div>
    </transition>

    <transition name="fade1">
      <Loading class="loading-box" v-if="isThreadsLoading"></Loading>
    </transition>
  </Container>
</template>
<script setup lang="ts">
import { onMounted, ref, watch, inject, type Ref } from 'vue';
import { getCurrentUserOrNull, type User } from '@/services/user-manage';
import { useApiStore, useUserStore } from '@/stores';
import LoginFallback from '@/components/common/LoginFallback.vue';
import type { MediaItem } from '@/types/common';

interface Props {
  key_: string | number;
}

interface Emits {
  (e: 'openThread', id: string | number): void;
  (e: 'setTabInfo', info: { key: string | number; title: string; icon: string }): void;
  (e: 'openUser', uid: string | number): void;
}

interface ThreadAuthor {
  id: string | number;
  display_name?: string;
  user_name: string;
  portrait: string;
}

interface ThreadItem {
  id: string | number;
  title: string;
  media?: any[];
  author: ThreadAuthor;
  rich_abstract?: Array<{ type: number; text: string }>;
  last_time_int: number;
  reply_num: number;
  forum: {
    forum_name: string;
    forum_avatar: string;
  };
}

interface RecommendData {
  thread_list: ThreadItem[];
  [key: string]: any;
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();
const updateTabMeta = inject<(info: { key: string | number; title: string; icon: string; icon_invert?: boolean }) => void>('updateTabMeta');

const returnData: Ref<RecommendData> = ref({ thread_list: [] });
const isLoading = ref<boolean>(true);
const isThreadsLoading = ref<boolean>(true);
const isLoggedIn = ref<boolean>(true);
const threadList: Ref<ThreadItem[]> = ref([]);
const currentPage = ref<number>(1);
const loadedUserKey = ref<string | null>(null);

const apiStore = useApiStore();
const userStore = useUserStore();
const api = apiStore.getApi();

const getUserKey = (user: User | null): string =>
  user ? `${user.userId}:${user.username}:${user.bduss}` : '';

const loadData = async (): Promise<void> => {
  try {
    isThreadsLoading.value = true;

    const user = await getCurrentUserOrNull();
    loadedUserKey.value = getUserKey(user);
    if (!user) {
      isLoggedIn.value = false;
      threadList.value = [];
      return;
    }

    isLoggedIn.value = true;
    const response = await api.getHomeRecommend(user.bduss, user.stoken);
    returnData.value = response.data;

    if ((window as any).pluginManager) {
      returnData.value = await (window as any).pluginManager.dispatchEvent(
        'threadListUpdated',
        returnData.value
      );
    }

    threadList.value = [...threadList.value, ...returnData.value.thread_list];
  } catch (error) {
    console.error('加载推荐内容失败:', error);
  } finally {
    isThreadsLoading.value = false;
  }
};

const reloadHome = async (): Promise<void> => {
  isLoading.value = true;
  threadList.value = [];
  currentPage.value = 1;
  await loadData();
  isLoading.value = false;
};

onMounted(async (): Promise<void> => {
  updateTabMeta?.({ key: props.key_, title: '首页', icon: '/assets/home.svg', icon_invert: true });
  await reloadHome();
});

watch(
  () => getUserKey(userStore.currentUser),
  (nextKey) => {
    if (loadedUserKey.value === null || nextKey === loadedUserKey.value) return;
    void reloadHome();
  }
);

const onScroll = (target: HTMLElement): void => {
  if (!isLoggedIn.value) return;
  const { scrollTop, clientHeight, scrollHeight } = target;
  if (scrollTop + clientHeight + 20 >= scrollHeight) {
    if (!isThreadsLoading.value) {
      nextPage();
    }
  }
};

const nextPage = async (): Promise<void> => {
  currentPage.value++;
  await loadData();
};
</script>
<style scoped>
.bgr {
  width: 80%;
  padding: 0 10px;
  margin: 0 auto;
}

.thread-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
</style>
