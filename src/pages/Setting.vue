<script setup lang="ts">
import { onMounted, ref, reactive, computed, inject, watch, type ComputedRef } from 'vue';
import Container from '@/components/common/Container.vue';
import { useNarrowLayout } from '@/composables/useNarrowLayout';
import type { User } from '@/services/user-manage';
import type { SettingItem, MenuSettingItem, InfoItem } from '@/types/settings';
import { useUserStore } from '@/stores';
import { useSettingsStore, type ThreadSaveDefaults } from '@/stores/settings';
import { checkForUpdates } from '@/services/update-check';
import { validateProxy } from '@/utils/settings-policy';
import type { MediaKind } from '@/utils/settings-policy';
import { probeConnection } from '@/core/request';
import { connectionMessage } from '@/utils/settings-policy';
import { invoke } from '@tauri-apps/api/core';
import {
  apiFetch,
  checkServerHealth,
  getServerToken,
  getServerUrl,
  isPublicPagesOrigin,
  isTauri,
  setServerToken,
  setServerUrl,
} from '@/core/platform';
import { archiveGetDir } from '@/core/archive';
import { openUrl, openPath } from '@tauri-apps/plugin-opener';
import { appLogDir } from '@tauri-apps/api/path';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { WALLPAPER_EFFECT_OPTIONS, GLOBAL_FONT_OPTIONS } from '@/stores/settings';

// Props 定义
interface Props {
  key_: string | number;
}

const props = defineProps<Props>();

// Emits 定义
interface Emits {
  (e: 'setTabInfo', info: { key: string | number; title: string; icon: string }): void;
  (e: 'userChanged'): void;
}

const emit = defineEmits<Emits>();

// Inject
const updateTabMeta = inject<(info: { key: string | number; title: string; icon: string; icon_invert?: boolean }) => void>('updateTabMeta');
const sendToast = inject<(title: string, duration: number) => void>('sendToast');
const openGlobalUserManage = inject<() => void>('openUserManage');
const settingsStore = useSettingsStore();
const userStore = useUserStore();
const proxyError = computed(() => { try { validateProxy(settingsStore.useProxy, settingsStore.proxyUrl); return ''; } catch (error) { return String(error); } });
watch(proxyError, error => { if (error) sendToast?.(error, 4000); }, { immediate: true });
watch(() => settingsStore.settingsError, error => { if (error) sendToast?.(error, 4000); });
const selectingWallpaper = ref(false);
const testing = ref(false);
const checkingUpdates = ref(false);
const updateDesc = ref('按构建日期检查正式版及预发布版本');
const archiveDir = ref('');
const archiveDirBusy = ref(false);
const latestReleaseUrl = ref('');
const connectionTestDesc = ref('测试当前网络配置是否可用');
const wallpaperDesc = ref(settingsStore.wallpaperPath ? `当前壁纸：${settingsStore.wallpaperPath.split(/[\\/]/).pop()}` : '选择本地图片作为背景壁纸');
const isMacOS = document.documentElement.classList.contains('macos');
const wallpaperEffectOptions = isMacOS
  ? WALLPAPER_EFFECT_OPTIONS
    .filter(({ value }) => value !== 'mica')
    .map((option) => option.value === 'acrylic' ? { ...option, label: '透明' } : option)
  : /Windows/i.test(navigator.userAgent) ? WALLPAPER_EFFECT_OPTIONS : WALLPAPER_EFFECT_OPTIONS.filter(({ value }) => value === 'image' || value === 'solid');

const systemFonts = ref<Array<{ label: string; value: string }>>(GLOBAL_FONT_OPTIONS);
const systemFontsLoaded = ref(false);
const loadSystemFonts = async (): Promise<void> => {
  if (systemFontsLoaded.value || !isTauri) return;
  systemFontsLoaded.value = true;
  try {
    const families: string[] = await invoke('list_system_fonts');
    const options = [{ label: '默认', value: '' }, ...families.filter(Boolean).map(name => ({ label: name, value: name }))];
    const current = settingsStore.globalFont;
    if (current && !options.some(option => option.value === current)) {
      options.push({ label: `${current}（未安装）`, value: current });
    }
    systemFonts.value = options;
  } catch (error) {
    console.error('枚举系统字体失败:', error);
  }
};

// State 定义
const currentPage = ref<number>(0);
const generalSettingItems: MenuSettingItem[] = [
  { title: '显示', icon: '/assets/personalize.svg', id: 0 },
  { title: '网络', icon: '/assets/network_check.svg', id: 1 },
  ...(!isTauri ? [{ title: '服务器', icon: '/assets/network_check.svg', id: 10 }] : []),
  { title: '保存', icon: '/assets/inbox.svg', id: 8 },
  { title: '快捷键', icon: '/assets/list.svg', id: 9 },
  { title: '关于', icon: '/assets/info.svg', id: 2 },
];

// PWA / Web 端服务器连接设置
const pwaServerUrl = ref(getServerUrl());
const pwaServerToken = ref(getServerToken());
const pwaServerTesting = ref(false);
const pwaServerStatus = ref('');
const pwaServerError = ref('');

const savePwaServerSettings = async (): Promise<void> => {
  pwaServerError.value = '';
  pwaServerStatus.value = '';
  const url = pwaServerUrl.value.trim().replace(/\/+$/, '');
  if (!/^https?:\/\//i.test(url)) {
    pwaServerError.value = '请输入以 https:// 或 http:// 开头的服务器地址';
    return;
  }
  pwaServerTesting.value = true;
  try {
    const health = await checkServerHealth(url);
    setServerUrl(url);
    setServerToken(pwaServerToken.value);
    if (health.authRequired) {
      if (!pwaServerToken.value.trim()) {
        pwaServerError.value = '该服务器需要填写访问密码 / Token';
        return;
      }
      await apiFetch('/api/archive');
    }
    pwaServerUrl.value = url;
    pwaServerStatus.value = `连接成功：${health.name} v${health.version}`;
    sendToast?.('服务器设置已保存并连接成功', 2500);
  } catch (err) {
    pwaServerError.value = err instanceof Error ? err.message : '连接服务器失败';
  } finally {
    pwaServerTesting.value = false;
  }
};

const resetPwaServerToOrigin = (): void => {
  pwaServerError.value = '';
  pwaServerStatus.value = '';
  if (isPublicPagesOrigin()) {
    pwaServerError.value = '当前处于公网静态站点，无法使用同源后端，请手动填写服务器地址';
    return;
  }
  setServerUrl('');
  pwaServerUrl.value = getServerUrl();
  pwaServerStatus.value = '已重置为当前同源地址';
};
const pluginSettings: MenuSettingItem[] = [];
type DisplaySubPageId = 'content-display' | 'appearance' | 'interaction';
interface DisplaySubPage {
  title: string;
  icon: string;
  id: DisplaySubPageId;
}
const displaySubPages: DisplaySubPage[] = [
  { title: '内容显示', icon: 'visibility', id: 'content-display' },
  { title: '外观与背景', icon: 'palette', id: 'appearance' },
  { title: '交互', icon: 'touch_app', id: 'interaction' },
];
const currentDisplaySubPage = ref<DisplaySubPageId | null>(null);
const currentDisplaySubPageTitle = computed(() =>
  displaySubPages.find(item => item.id === currentDisplaySubPage.value)?.title ?? '显示');
const selectDisplaySubPage = (id: DisplaySubPageId): void => {
  currentDisplaySubPage.value = id;
};
const expandedGroups = reactive({ media: true, accent: true, wallpaper: true, customCss: true });
const toggleGroup = (group: keyof typeof expandedGroups): void => {
  expandedGroups[group] = !expandedGroups[group];
};

// 窄内容区：左侧分类栏变为入口列表，点选后在页内进入该分类（二级页），返回回到入口列表；
// 宽内容区保持左右双栏
const containerRef = ref<InstanceType<typeof Container> | null>(null);
const { isNarrow } = useNarrowLayout(() => containerRef.value?.getScrollElement() ?? null);
const narrowOpen = ref(false);
const subOpen = computed(() => isNarrow.value && narrowOpen.value);
const displayDetailOpen = computed(() => currentPage.value === 0 && currentDisplaySubPage.value !== null);
const currentTitle = computed(() =>
  [...generalSettingItems, ...pluginSettings].find(item => item.id === currentPage.value)?.title ?? '设置');
const selectCategory = (id: number): void => {
  currentPage.value = id;
  currentDisplaySubPage.value = null;
  narrowOpen.value = true;
};
watch(isNarrow, narrow => { if (!narrow) narrowOpen.value = false; });

const acknowledgementItems: Array<{ title: string; desc: string; url: string; icon: string; avatar?: string }> = [
  { title: '@HuanCheng65', icon: 'person', avatar: '/assets/HuanCheng65.png', desc: 'TiebaLite 为 NeoTieba 灵感来源, 并在项目初期提供了协议参考 · HuanCheng65/TiebaLite', url: 'https://github.com/HuanCheng65' },
  { title: '@n0099', icon: 'person', avatar: '/assets/n0099.png', desc: '提供了 Tieba Protobuf 文件 · n0099/tbclient.protobuf', url: 'https://github.com/n0099' },
  { title: '@lumina37', icon: 'person', avatar: '/assets/lumina37.png', desc: '提供 Protobuf 协议的 Python 实现 · lumina37/aiotieba', url: 'https://github.com/lumina37' },
  { title: '@clb-128258', icon: 'person', avatar: '/assets/clb-128258.png', desc: '提供协议调用, 并感谢其对协议和实现的相关问题解答 · clb-128258/TiebaDesktop', url: 'https://github.com/clb-128258' },
  { title: 'NeoTieba Contributors', icon: 'people', avatar: '/assets/app-icon.svg', desc: '感谢所有贡献者与协助开发的 AI Agent', url: 'https://github.com/Vkango/NeoTieba/graphs/contributors' },
];
const supportLibraries: Array<{ name: string; url: string }> = [
  { name: 'aiotieba', url: 'https://github.com/lumina37/aiotieba' },
  { name: 'tbclient.protobuf', url: 'https://github.com/n0099/tbclient.protobuf' },
  { name: 'TiebaDesktop', url: 'https://github.com/clb-128258/TiebaDesktop' },
  { name: 'TiebaLite', url: 'https://github.com/HuanCheng65/TiebaLite' },
  { name: 'Vue', url: 'https://vuejs.org' },
  { name: 'Vite', url: 'https://vite.dev' },
  { name: 'Tauri', url: 'https://tauri.app' },
  { name: 'Pinia', url: 'https://pinia.vuejs.org' },
  { name: 'pinia-plugin-persistedstate', url: 'https://github.com/cwahls/pinia-plugin-persistedstate' },
  { name: 'TypeScript', url: 'https://www.typescriptlang.org' },
  { name: 'vue-tsc', url: 'https://github.com/vuejs/language-tools' },
  { name: 'esbuild', url: 'https://esbuild.github.io' },
  { name: 'CryptoJS', url: 'https://github.com/brix/crypto-js' },
  { name: 'DOMPurify', url: 'https://github.com/cure53/DOMPurify' },
  { name: 'html-to-image', url: 'https://github.com/bubkoo/html-to-image' },
  { name: 'unplugin-auto-import', url: 'https://github.com/antfu/unplugin-auto-import' },
  { name: 'unplugin-vue-components', url: 'https://github.com/antfu/unplugin-vue-components' },
  { name: 'Material Symbols', url: 'https://fonts.google.com/icons' },
  { name: 'Tokio', url: 'https://tokio.rs' },
  { name: 'Reqwest', url: 'https://github.com/seanmonstar/reqwest' },
  { name: 'Serde', url: 'https://serde.rs' },
  { name: 'Prost', url: 'https://github.com/tokio-rs/prost' },
  { name: 'thiserror', url: 'https://github.com/dtolnay/thiserror' },
  { name: 'memmap2', url: 'https://docs.rs/memmap2/latest/memmap2/' },
  { name: 'window-vibrancy', url: 'https://github.com/tauri-apps/window-vibrancy' },
  { name: 'Axum', url: 'https://github.com/tokio-rs/axum' },
  { name: 'tower-http', url: 'https://github.com/tower-rs/tower-http' },
  { name: 'toml', url: 'https://github.com/toml-rs/toml' },
];
const currentSettingItems = computed<InfoItem[]>(() => [
  { title: 'NeoTieba', icon: 'rocket', desc: `${__APP_VERSION__} · 构建 ${new Date(__BUILD_TIME__).toLocaleString('zh-CN')} · ${__BUILD_COMMIT__.slice(0, 8)}`, id: 7 },
  { title: '更新历史', icon: 'history', desc: '查看 GitHub Releases' },
  { title: '联系', icon: 'hub', desc: '查看项目地址 (GitHub)' },
  { title: '作者', icon: 'person', desc: 'Vkango' },
  { title: '开放源代码许可', icon: 'gavel', desc: 'GNU AGPL-3.0 · 点击查看完整许可证' },
  { title: '警告', icon: 'warning', desc: '仅供学习交流使用，出现的任何后果作者概不负责。' },
  { title: '检查更新', icon: 'update', desc: updateDesc.value },
  ...(latestReleaseUrl.value ? [{ title: '查看发布 / 下载', icon: 'download', desc: '打开最新发布页面，选择适用的安装包' }] : []),
]);
async function openExternalUrl(url: string) {
  try {
    if (isTauri) await openUrl(url);
    else window.open(url, '_blank', 'noopener,noreferrer');
  } catch (error) { sendToast?.(String(error), 3000); }
}
async function openAboutItem(title: string) {
  try {
    if (title === '检查更新') {
      if (checkingUpdates.value) return;
      checkingUpdates.value = true; updateDesc.value = '检查中...'; latestReleaseUrl.value = '';
      try { const result = await checkForUpdates(); updateDesc.value = result.message; latestReleaseUrl.value = result.url; }
      catch (error) { updateDesc.value = `检查失败：${String(error)}`; }
      finally { checkingUpdates.value = false; }
      return;
    }
    const urls: Record<string, string> = {
      '更新历史': 'https://github.com/Vkango/NeoTieba/releases',
      '联系': 'https://github.com/Vkango/NeoTieba',
      '作者': 'https://github.com/Vkango',
      '开放源代码许可': 'https://github.com/Vkango/NeoTieba/blob/main/LICENSE',
      '查看发布 / 下载': latestReleaseUrl.value,
    };
    if (urls[title]) await openExternalUrl(urls[title]);
  } catch (error) { sendToast?.(String(error), 3000); }
}

const mediaSettings = computed<SettingItem[]>(() => (['avatars', 'videos', 'images', 'audio'] as MediaKind[]).map(kind => ({ id: `media_${kind}`, icon: 'block', title: `禁用${({ avatars: '头像', videos: '视频', images: '帖子配图', audio: '语音' })[kind]}`, type: 'toggle' as const, desc: '启用无图模式时生效', value: settingsStore.mediaPolicy[kind] })));

const customCssDescription = computed(() => {
  if (settingsStore.customCssBusy) return '正在读取 CSS 文件…';
  if (settingsStore.customCssError) return settingsStore.customCssError;
  if (!settingsStore.customCssPath) return '导入外部 .css 文件，自定义字体大小和界面样式';
  const fileName = settingsStore.customCssPath.split(/[\\/]/).pop() || settingsStore.customCssPath;
  return `${settingsStore.customCssEnabled ? '已启用' : '已停用'}：${fileName}`;
});

// 设置项配置
const contentDisplaySettings: ComputedRef<SettingItem[]> = computed(() => [
  { id: 'show_user_id', icon: 'person', title: '同时显示用户名与 ID', type: 'toggle', desc: '在帖子中同时显示用户名和用户 ID', value: settingsStore.showUserId },
  { id: 'only_author', icon: 'person', title: '默认只看楼主', type: 'toggle', desc: '打开帖子时优先只显示楼主内容', value: settingsStore.onlyAuthor },
  { id: 'no_image', icon: 'image_not_supported', title: '无图模式', type: 'toggle', desc: '按下方勾选项禁用媒体，保留表情与壁纸', value: settingsStore.noImage },
  { id: 'image_grid', icon: 'grid_view', title: '图片以网格形式呈现', type: 'toggle', desc: '帖子里的多张图片不再逐张换行，而是等宽网格排列并保留间距；图片下方的文本等内容仍另起一行', value: settingsStore.imageGrid },
]);

const interactionSettings: ComputedRef<SettingItem[]> = computed(() => [
  { id: 'restore_session_on_startup', icon: 'restore', title: '启动时还原上次的标签与分屏', type: 'toggle', desc: '下次打开应用时自动恢复上次关闭前的标签页、分屏布局及帖子阅读楼层', value: settingsStore.restoreSessionOnStartup },
  { id: 'show_collection_rail', icon: 'collections_bookmark', title: '在导航中展示集锦预览', type: 'toggle', desc: '关闭后隐藏左侧头像栏，但仍可将标签拖入左侧区域加入集锦', value: settingsStore.showCollectionRail },
  { id: 'hover_image_preview', icon: 'zoom_in', title: '悬停快速预览图片', type: 'toggle', desc: '鼠标在帖子图片上短暂停留时，在空间更充足的一侧浮动展示大图；两侧空间都不足时自动关闭，点击仍进入完整查看器', value: settingsStore.hoverImagePreview },
  { id: 'reply_context_preview', icon: 'preview', title: '帖子上下文预览', type: 'toggle', desc: '在用户回复页和“我的”消息页右侧预览原帖与选中消息；关闭时点击条目直接打开完整帖子', value: settingsStore.replyContextPreview },
  { id: 'highlight_reply_chain', icon: 'forum', title: '点击高亮楼中楼叙事线', type: 'toggle', desc: '点击楼中楼回复的空白处，保留它与相关回复（逐级回复的上文与后续回应），其余回复压暗，再次点击同一条退出；悬停时若上文已滚出视野，仍在旁边浮窗直接展示这段对话', value: settingsStore.highlightReplyChain },
]);

const themeSettings: ComputedRef<SettingItem[]> = computed(() => [{
  id: 'theme',
  icon: 'palette',
  title: '主题',
  type: 'select',
  desc: '选择应用的显示风格',
  value: settingsStore.theme,
  options: [
    { label: '跟随系统', value: 'auto' },
    { label: '浅色', value: 'light' },
    { label: '深色', value: 'dark' },
  ],
}]);

const accentSettings: ComputedRef<SettingItem[]> = computed(() => [
  {
    id: 'accent_mode', icon: 'color_lens', title: '主题色来源', type: 'select',
    desc: '使用当前吧主题色、壁纸取色或固定自定义颜色', value: settingsStore.accentMode,
    options: [{ label: '吧主题色', value: 'forum' }, { label: '壁纸取色', value: 'wallpaper' }, { label: '自定义主题色', value: 'custom' }],
  },
  ...(settingsStore.accentMode === 'custom' ? [{
    id: 'custom_accent_color', icon: 'colorize', title: '自定义主题色', type: 'color' as const,
    desc: '全局使用此颜色', value: settingsStore.customAccentColor,
  }] : []),
]);

const globalFontSetting: ComputedRef<SettingItem> = computed(() => ({
  id: 'global_font',
  icon: 'text_fields',
  title: '全局字体',
  type: 'select',
  desc: '选择应用界面使用的字体',
  value: settingsStore.globalFont,
  options: systemFonts.value,
}));

const customCssSettings: ComputedRef<SettingItem[]> = computed(() => [
  {
    id: 'custom_css_import',
    icon: 'code',
    title: '导入自定义 CSS',
    type: 'button',
    desc: customCssDescription.value,
    action: 'custom_css_import',
  },
  ...(settingsStore.customCssPath ? [
    {
      id: 'custom_css_enabled',
      icon: 'style',
      title: '启用自定义 CSS',
      type: 'toggle' as const,
      desc: '停用时保留文件路径，重新启用会重新读取文件',
      value: settingsStore.customCssEnabled,
    },
    {
      id: 'custom_css_refresh',
      icon: 'refresh',
      title: '刷新自定义 CSS',
      type: 'button' as const,
      desc: '重新读取原文件中的最新内容',
      action: 'custom_css_refresh',
    },
    {
      id: 'custom_css_remove',
      icon: 'delete',
      title: '移除自定义 CSS',
      type: 'button' as const,
      desc: '清除文件引用并卸载自定义样式',
      action: 'custom_css_remove',
    },
  ] : []),
]);

const backgroundSettings: ComputedRef<SettingItem[]> = computed(() => [
  { id: 'wallpaper_accent', icon: 'contrast', title: '背景亮度', type: 'slider', desc: '亮度越高底色越淡 (0-100)', value: settingsStore.wallpaperAccent ?? 0, min: 0, max: 100 },
  {
    id: 'wallpaper_effect',
    icon: 'blur_on',
    title: '背景选项',
    type: 'select',
    desc: '选择背景模式，切换即时生效',
    value: isMacOS && settingsStore.wallpaperEffect === 'mica' ? 'image' : settingsStore.wallpaperEffect,
    options: wallpaperEffectOptions,
  },
]);

const backgroundDependentSettings: ComputedRef<SettingItem[]> = computed(() => [
  ...(settingsStore.wallpaperEffect === 'image'
    ? [
      { id: 'wallpaper', icon: 'wallpaper', title: '壁纸图片', type: 'button' as const, desc: wallpaperDesc.value, action: 'wallpaper' },
      { id: 'wallpaper_blur', icon: 'blur_on', title: '壁纸模糊', type: 'slider' as const, desc: '数字越大越模糊，0 为不模糊 (0-200)', value: settingsStore.wallpaperBlur ?? 0, min: 0, max: 200 },
      { id: 'wallpaper_remove', icon: 'wallpaper', title: '移除壁纸', type: 'button' as const, desc: '恢复默认背景', action: 'remove_wallpaper' },
    ]
    : []),
  ...(settingsStore.wallpaperEffect === 'solid'
    ? [{
      id: 'wallpaper_solid_color',
      icon: 'colorize',
      title: '纯色背景颜色',
      type: 'color' as const,
      desc: '选择纯色模式的背景颜色',
      value: settingsStore.wallpaperSolidColor,
    }]
    : []),
]);

const networkSettings: ComputedRef<SettingItem[]> = computed(() => [
  { id: 'use_proxy', icon: 'settings', title: '使用代理', type: 'toggle', desc: '让 API 请求走下面填写的代理地址', value: settingsStore.useProxy },
  { id: 'proxy_url', icon: 'link', title: '代理地址', type: 'input', desc: '例如 http://127.0.0.1:7890', value: settingsStore.proxyUrl, placeholder: 'http://127.0.0.1:7890' },
  { id: 'connection_test', icon: 'network_check', title: '连接测试', type: 'button', desc: connectionTestDesc.value, action: 'test' },
  { id: 'devtools', icon: 'bug_report', title: '打开开发者工具', type: 'button', desc: '打开 DevTools 调试窗口', action: 'devtools' },
  { id: 'open_log_dir', icon: 'folder_open', title: '打开日志目录', type: 'button', desc: '查看应用运行日志，反馈问题时可附上日志文件', action: 'open_log_dir' },
]);

// 帖子保存设置：预先编辑默认保存选项 + 离线查看回退策略
// 注意：ts_ 后的 id 部分必须与 ThreadSaveDefaults 的属性名（camelCase）一致，
// updateSetting 直接按 id.slice(3) 写入 store。
const threadSaveSettings: ComputedRef<SettingItem[]> = computed(() => [
  { id: 'ts_onlyAuthor', icon: 'person', title: '只保存楼主', type: 'toggle', desc: '保存时只抓取楼主楼层（服务器侧过滤，页码按只看楼主计）', value: settingsStore.threadSaveDefaults.onlyAuthor },
  { id: 'ts_saveImages', icon: 'image', title: '保存图片', type: 'toggle', desc: '将帖子配图离线存入归档', value: settingsStore.threadSaveDefaults.saveImages },
  { id: 'ts_saveVideoAudio', icon: 'movie', title: '保存视频和音频', type: 'toggle', desc: '体积较大，单文件超过 100MB 自动跳过', value: settingsStore.threadSaveDefaults.saveVideoAudio },
  { id: 'ts_saveSubposts', icon: 'forum', title: '保存楼中楼', type: 'toggle', desc: '抓取全部楼中楼回复，其图片遵循以上媒体选项', value: settingsStore.threadSaveDefaults.saveSubposts },
  { id: 'ts_saveAvatars', icon: 'account_circle', title: '保存用户头像和吧头像', type: 'toggle', desc: '不保存可显著减小归档体积，配合下方联网回退在线时仍可显示。除非要完全离线，否则不建议打开。', value: settingsStore.threadSaveDefaults.saveAvatars },
  { id: 'ts_pageRange', icon: 'filter_alt', title: '默认页码范围', type: 'input', desc: '例如 1,2,1-5；留空保存全部', value: settingsStore.threadSaveDefaults.pageRange, placeholder: '留空保存全部' },
  { id: 'ts_pageConcurrency', icon: 'view_agenda', title: '页面并发数', type: 'slider', desc: '同时拉取的帖子页数，1 为串行（1-8），推荐设置为 1，过多可能会触发风控。', value: settingsStore.threadSaveDefaults.pageConcurrency, min: 1, max: 8, step: 1 },
  { id: 'ts_floorConcurrency', icon: 'layers', title: '楼中楼并发数', type: 'slider', desc: '同时抓取的楼中楼数量，1 为串行（1-8）。', value: settingsStore.threadSaveDefaults.floorConcurrency, min: 1, max: 8, step: 1 },
  { id: 'ts_mediaConcurrency', icon: 'burst_mode', title: '媒体并发数', type: 'slider', desc: '同时下载的图片/视频数量，1 为串行（1-16）。', value: settingsStore.threadSaveDefaults.mediaConcurrency, min: 1, max: 16, step: 1 },
  { id: 'ts_retryCount', icon: 'refresh', title: '失败重试次数', type: 'slider', desc: '网络请求失败后自动重试的次数（0-5）', value: settingsStore.threadSaveDefaults.retryCount, min: 0, max: 5, step: 1 },
  { id: 'archive_online_fallback', icon: 'cloud_download', title: '未保存的内容联网获取', type: 'toggle', desc: '查看已保存帖子时，未归档的页面、楼中楼或媒体（如未保存头像）将自动尝试联网加载', value: settingsStore.archiveOnlineFallback },
]);
const saveContentSettings = computed(() => threadSaveSettings.value.filter(({ id }) =>
  ['ts_onlyAuthor', 'ts_saveImages', 'ts_saveVideoAudio', 'ts_saveSubposts', 'ts_saveAvatars'].includes(id)));
const saveRangeSettings = computed(() => threadSaveSettings.value.filter(({ id }) =>
  ['ts_pageRange', 'ts_pageConcurrency', 'ts_floorConcurrency', 'ts_mediaConcurrency', 'ts_retryCount'].includes(id)));
const offlineSettings = computed(() => threadSaveSettings.value.filter(({ id }) => id === 'archive_online_fallback'));
const saveSettingGroups = computed(() => [
  { title: '保存内容', items: saveContentSettings.value },
  { title: '范围与速度', items: saveRangeSettings.value },
  { title: '离线查看', items: offlineSettings.value },
]);

// Computed
const currentUser: ComputedRef<User | null> = computed(() => userStore.currentUser);

// 生命周期钩子
onMounted(async (): Promise<void> => {
  await userStore.loadUsers();
  void archiveGetDir().then(path => { archiveDir.value = path; }).catch(() => undefined);
  void loadSystemFonts();
  updateTabMeta?.({ key: props.key_, title: "设置", icon: "/assets/settings.svg", icon_invert: true });
});

// 打开用户管理
const openUserManage = (): void => {
  openGlobalUserManage?.();
};

const updateSetting = (id: string, value: string | boolean | number): void => {
  if (id === 'custom_css_enabled') { void settingsStore.setCustomCssEnabled(Boolean(value)); return; }
  if (id.startsWith('media_')) { settingsStore.mediaBlocks = { ...settingsStore.mediaPolicy, [id.slice(5)]: Boolean(value) }; return; }
  if (id.startsWith('ts_')) {
    if (id === 'ts_pageRange') { settingsStore.threadSaveDefaults.pageRange = String(value); return; }
    const numericKeys: ReadonlyArray<keyof ThreadSaveDefaults> = ['pageConcurrency', 'floorConcurrency', 'mediaConcurrency', 'retryCount'];
    const key = id.slice(3) as keyof ThreadSaveDefaults;
    if (numericKeys.includes(key)) {
      settingsStore.threadSaveDefaults[key] = Number(value) as never;
      return;
    }
    settingsStore.threadSaveDefaults[key as Exclude<keyof ThreadSaveDefaults, 'pageRange' | 'pageConcurrency' | 'floorConcurrency' | 'mediaConcurrency' | 'retryCount'>] = Boolean(value);
    return;
  }
  if (id === 'archive_online_fallback') { settingsStore.archiveOnlineFallback = Boolean(value); return; }
  if (id === 'keyboard_enabled') { settingsStore.updateDisplaySetting(id, value); return; }
  if (['show_user_id', 'show_collection_rail', 'restore_session_on_startup', 'hover_image_preview', 'reply_context_preview', 'highlight_reply_chain', 'image_grid', 'only_author', 'no_image', 'theme', 'global_font', 'accent_mode', 'custom_accent_color', 'wallpaper_path', 'wallpaper_accent', 'wallpaper_blur', 'wallpaper_effect', 'wallpaper_solid_color'].includes(id)) {
    settingsStore.updateDisplaySetting(id, value);
    return;
  }

  if (['use_proxy', 'proxy_url'].includes(id)) {
    settingsStore.updateNetworkSetting(id, value);
  }
};

const pickWallpaper = async (): Promise<void> => {
  if (settingsStore.wallpaperBusy || selectingWallpaper.value) return;
  selectingWallpaper.value = true;
  const previous = wallpaperDesc.value;
  wallpaperDesc.value = '正在选择...';
  try {
    const path = await settingsStore.pickWallpaper();
    wallpaperDesc.value = path
      ? `当前壁纸: ${path.split(/[\\/]/).pop() || path}`
      : previous;
  } catch (error) {
    wallpaperDesc.value = '选择壁纸失败';
    sendToast?.(String(error), 3000);
  } finally { selectingWallpaper.value = false; }
};

const removeWallpaper = (): void => {
  settingsStore.removeWallpaper();
  wallpaperDesc.value = '已恢复默认背景';
};

// 连接测试
const testConnection = async (): Promise<void> => {
  if (testing.value) return;
  testing.value = true;
  connectionTestDesc.value = '测试中...';
  const startedAt = performance.now();

  try {
    const status = await probeConnection();
    connectionTestDesc.value = connectionMessage(status, Math.round(performance.now() - startedAt));
  } catch (error) {
    connectionTestDesc.value = error instanceof Error ? error.message : '连接失败';
  } finally { testing.value = false; }
};

const handleSettingAction = (setting: SettingItem): void => {
  if ('action' in setting && setting.action === 'test') {
    testConnection();
  } else if ('action' in setting && setting.action === 'devtools') {
    openDevTools();
  } else if ('action' in setting && setting.action === 'open_log_dir') {
    openLogDir();
  } else if ('action' in setting && setting.action === 'wallpaper') {
    pickWallpaper();
  } else if ('action' in setting && setting.action === 'remove_wallpaper') {
    removeWallpaper();
  } else if ('action' in setting && setting.action === 'custom_css_import') {
    void settingsStore.importCustomCss();
  } else if ('action' in setting && setting.action === 'custom_css_refresh') {
    void settingsStore.refreshCustomCss();
  } else if ('action' in setting && setting.action === 'custom_css_remove') {
    settingsStore.removeCustomCssFile();
  }
};

const chooseArchiveDir = async (): Promise<void> => {
  if (archiveDirBusy.value) return;
  if (!isTauri) {
    sendToast?.('Web 模式下不支持修改服务端归档目录', 2500);
    return;
  }
  try {
    const selected = await openDialog({ directory: true, multiple: false, title: '选择归档保存目录' });
    const path = Array.isArray(selected) ? selected[0] : selected;
    if (!path) return;
    archiveDirBusy.value = true;
    archiveDir.value = await invoke<string>('archive_set_dir', { path });
    sendToast?.('归档保存目录已更新', 2500);
  } catch (error) {
    sendToast?.(`设置归档目录失败：${String(error)}`, 3500);
  } finally { archiveDirBusy.value = false; }
};

const openDevTools = (): void => {
  if (!isTauri) {
    sendToast?.('请使用浏览器快捷键打开开发者工具（F12）', 2500);
    return;
  }
  invoke('toggle_devtools').catch((error) => {
    sendToast?.(`打开开发者工具失败：${String(error)}`, 3000);
  });
};

const openLogDir = async (): Promise<void> => {
  if (!isTauri) {
    sendToast?.('Web 模式下无本地日志目录', 2500);
    return;
  }
  try {
    await openPath(await appLogDir());
  } catch (error) {
    sendToast?.(`打开日志目录失败：${String(error)}`, 3000);
  }
};

// 滚动处理
const onScroll = (_target: HTMLElement): void => {

};


</script>

<template>
  <Container ref="containerRef" class="page" :tab-key="props.key_" :scroll-key="`setting-${props.key_}`"
    @yscroll="onScroll">
    <div class="setting-page" :class="{ narrow: isNarrow }">

      <!-- 窄内容区二级页顶栏 -->
      <div v-if="subOpen" class="sub-head">
        <RippleButton class="sub-back" title="返回"
          @click="displayDetailOpen ? currentDisplaySubPage = null : narrowOpen = false">
          <span class="material-symbols-outlined">arrow_back</span>
        </RippleButton>
        <span class="sub-title">{{ displayDetailOpen ? currentDisplaySubPageTitle : currentTitle }}</span>
      </div>

      <div class="setting-layout">

        <div v-if="!subOpen" class="setting-nav">
          <!-- 用户信息区域 -->
          <div class="setting-user">
            <RippleButton
              style="background-color: transparent; box-shadow: none; padding: 0; width: 100%; min-width: 200px;"
              @click="openUserManage">

              <div v-if="currentUser" style="display: flex; gap: 10px; text-align: left; width: 100%;">
                <RemoteImage kind="avatars" class="avatar" :src="currentUser.avatar || ''"
                  referrerpolicy="no-referrer" />
                <div style="display: flex; flex-direction: column; flex: 1; min-width: 0; margin-top: 5px;">
                  <div
                    style="font-weight: bold; color: rgb(var(--text-color)); font-size: 16px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;">
                    {{ currentUser.user_name || currentUser.username }}
                  </div>
                  <div style="text-align: left; font-size: 13px; color: rgba(var(--text-color), 0.5); ">
                    轻按进入账号管理
                  </div>
                </div>
              </div>

              <div v-else style="display: flex; gap: 10px; text-align: left; width: 100%; align-items: center;">
                <div class="avatar-placeholder">
                  <span class="material-symbols-outlined">person_off</span>
                </div>
                <div style="display: flex; flex-direction: column; flex: 1;">
                  <div style="font-weight: bold; color: rgb(var(--text-color)); font-size: 16px;">
                    未登录
                  </div>
                  <div style="text-align: left; font-size: 13px; color: rgba(var(--text-color), 0.5)">
                    轻按登录账号
                  </div>
                </div>
              </div>
            </RippleButton>
          </div>

          <div class="filter-button" style="padding: 0 8px">通用</div>
          <RippleButton v-for="item in generalSettingItems" :key="item.id" class="filter-button nav-item"
            :class="{ selected: item.id === currentPage && !isNarrow }" @click="selectCategory(item.id)">
            <div class="nav-item-inner">
              <img :src="item.icon" width="16px" class="icon_">
              <span class="nav-item-title">{{ item.title }}</span>
              <span v-if="isNarrow" class="material-symbols-outlined nav-item-chevron">chevron_right</span>
            </div>
          </RippleButton>
        </div>

        <!-- 设置内容区域：窄内容区仅在进入某分类后显示 -->
        <div v-if="!isNarrow || subOpen" class="setting-body">
          <!-- 内容显示 -->
          <div v-if="currentPage === 0 && currentDisplaySubPage === null" class="settings-content">
            <div style="display: flex; text-align: left; gap: 10px; align-items: center; margin-bottom: 20px;">
              <div style="font-size: 22px; font-weight: bold;">显示</div>
            </div>
            <div class="setting-section display-subnav">
              <Item v-for="item in displaySubPages" :key="item.id" :icon="item.icon" :title="item.title"
                :desc="item.id === 'content-display' ? '用户名、图片和帖子内容的显示方式' : item.id === 'appearance' ? '主题、颜色、壁纸、字体和自定义样式' : '集锦预览、悬停预览和楼中楼互动'"
                @click="selectDisplaySubPage(item.id)" />
            </div>
          </div>

          <div v-if="currentPage === 0 && currentDisplaySubPage !== null" class="settings-content">
            <div class="display-detail-head">
              <RippleButton v-if="!subOpen" class="sub-back" title="返回显示设置" @click="currentDisplaySubPage = null">
                <span class="material-symbols-outlined">arrow_back</span>
              </RippleButton>
              <div style="font-size: 22px; font-weight: bold;">{{ currentDisplaySubPageTitle }}</div>
            </div>
            <div v-if="currentDisplaySubPage === 'content-display'" class="setting-section">
              <template v-for="setting in contentDisplaySettings" :key="setting.id">
                <Item :title="setting.title" :desc="setting.desc" :icon="setting.icon" :type="setting.type"
                  :value="'value' in setting ? setting.value : undefined"
                  @update:value="updateSetting(setting.id, $event)"
                  :options="'options' in setting ? setting.options : []"
                  :placeholder="'placeholder' in setting ? setting.placeholder : undefined"
                  :min="'min' in setting ? setting.min : undefined" :max="'max' in setting ? setting.max : undefined"
                  :step="'step' in setting ? setting.step : undefined"
                  :expandable="setting.id === 'no_image' && settingsStore.noImage" :expanded="expandedGroups.media"
                  @click="setting.id === 'no_image' ? toggleGroup('media') : handleSettingAction(setting)" />
                <div v-if="setting.id === 'no_image' && settingsStore.noImage && expandedGroups.media"
                  class="media-setting-group" aria-label="无图模式禁用选项">
                  <Item v-for="mediaSetting in mediaSettings" :key="mediaSetting.id" :title="mediaSetting.title"
                    :desc="mediaSetting.desc" :icon="mediaSetting.icon" :type="mediaSetting.type"
                    :value="'value' in mediaSetting ? mediaSetting.value : undefined"
                    @update:value="updateSetting(mediaSetting.id, $event)" />
                </div>
              </template>
            </div>
            <div v-if="currentDisplaySubPage === 'appearance'" class="setting-section">
              <div class="setting-group">
                <div class="setting-group-label">颜色与主题</div>
                <Item v-for="setting in themeSettings" :key="setting.id" :title="setting.title" :desc="setting.desc"
                  :icon="setting.icon" :type="setting.type" :value="'value' in setting ? setting.value : undefined"
                  :options="'options' in setting ? setting.options : []"
                  @update:value="updateSetting(setting.id, $event)" />
                <Item :title="accentSettings[0].title" :desc="accentSettings[0].desc" :icon="accentSettings[0].icon"
                  :type="accentSettings[0].type"
                  :value="'value' in accentSettings[0] ? accentSettings[0].value : undefined"
                  :options="'options' in accentSettings[0] ? accentSettings[0].options : []"
                  :expandable="settingsStore.accentMode === 'custom'" :expanded="expandedGroups.accent"
                  @click="toggleGroup('accent')" @update:value="updateSetting(accentSettings[0].id, $event)" />
                <div v-if="settingsStore.accentMode === 'custom' && expandedGroups.accent" class="media-setting-group">
                  <Item v-for="setting in accentSettings.slice(1)" :key="setting.id" :title="setting.title"
                    :desc="setting.desc" :icon="setting.icon" :type="setting.type"
                    :value="'value' in setting ? setting.value : undefined"
                    @update:value="updateSetting(setting.id, $event)" />
                </div>
              </div>

              <div class="setting-group">
                <div class="setting-group-label">背景</div>
                <Item :title="backgroundSettings[0].title" :desc="backgroundSettings[0].desc"
                  :icon="backgroundSettings[0].icon" :type="backgroundSettings[0].type"
                  :value="'value' in backgroundSettings[0] ? backgroundSettings[0].value : undefined"
                  :min="'min' in backgroundSettings[0] ? backgroundSettings[0].min : undefined"
                  :max="'max' in backgroundSettings[0] ? backgroundSettings[0].max : undefined"
                  :step="'step' in backgroundSettings[0] ? backgroundSettings[0].step : undefined"
                  @update:value="updateSetting(backgroundSettings[0].id, $event)" />
                <Item :title="backgroundSettings[1].title" :desc="backgroundSettings[1].desc"
                  :icon="backgroundSettings[1].icon" :type="backgroundSettings[1].type"
                  :value="'value' in backgroundSettings[1] ? backgroundSettings[1].value : undefined"
                  :options="'options' in backgroundSettings[1] ? backgroundSettings[1].options : []"
                  :expandable="backgroundDependentSettings.length > 0" :expanded="expandedGroups.wallpaper"
                  @click="toggleGroup('wallpaper')" @update:value="updateSetting(backgroundSettings[1].id, $event)" />
                <div v-if="expandedGroups.wallpaper && backgroundDependentSettings.length" class="media-setting-group">
                  <Item v-for="setting in backgroundDependentSettings" :key="setting.id" :title="setting.title"
                    :desc="setting.desc" :icon="setting.icon" :type="setting.type"
                    :value="'value' in setting ? setting.value : undefined"
                    :min="'min' in setting ? setting.min : undefined" :max="'max' in setting ? setting.max : undefined"
                    :step="'step' in setting ? setting.step : undefined"
                    @update:value="updateSetting(setting.id, $event)" @click="handleSettingAction(setting)" />
                </div>
              </div>

              <div class="setting-group">
                <div class="setting-group-label">全局字体、自定义 CSS</div>
                <Item :title="globalFontSetting.title" :desc="globalFontSetting.desc" :icon="globalFontSetting.icon"
                  :type="globalFontSetting.type"
                  :value="'value' in globalFontSetting ? globalFontSetting.value : undefined"
                  :options="'options' in globalFontSetting ? globalFontSetting.options : []"
                  @update:value="updateSetting(globalFontSetting.id, $event)" />
                <Item icon="code" title="自定义 CSS" :desc="customCssDescription" :expandable="true"
                  :expanded="expandedGroups.customCss" @click="toggleGroup('customCss')" />
                <div v-if="expandedGroups.customCss" class="media-setting-group">
                  <Item v-for="setting in customCssSettings" :key="setting.id" :title="setting.title"
                    :desc="setting.desc" :icon="setting.icon" :type="setting.type"
                    :value="'value' in setting ? setting.value : undefined"
                    @update:value="updateSetting(setting.id, $event)" @click="handleSettingAction(setting)" />
                </div>
              </div>
            </div>

            <div v-if="currentDisplaySubPage === 'interaction'" class="setting-section">
              <Item v-for="setting in interactionSettings" :key="setting.id" :title="setting.title" :desc="setting.desc"
                :icon="setting.icon" :type="setting.type" :value="'value' in setting ? setting.value : undefined"
                @update:value="updateSetting(setting.id, $event)" />
            </div>
          </div>

          <!-- 网络设置 -->
          <div v-if="currentPage === 1" class="settings-content">
            <div style="display: flex; text-align: left; gap: 10px; align-items: center; margin-bottom: 20px;">
              <div style="font-size: 22px; font-weight: bold;">网络</div>
            </div>
            <div class="setting-section">
              <Item v-for="setting in networkSettings" :key="setting.id" :title="setting.title" :desc="setting.desc"
                :icon="setting.icon" :type="setting.type" :value="'value' in setting ? setting.value : undefined"
                @update:value="updateSetting(setting.id, $event)" :options="'options' in setting ? setting.options : []"
                :placeholder="'placeholder' in setting ? setting.placeholder : undefined"
                @click="handleSettingAction(setting)" />
            </div>
          </div>

          <!-- PWA 服务器设置 -->
          <div v-if="currentPage === 10 && !isTauri" class="settings-content">
            <div style="display: flex; text-align: left; gap: 10px; align-items: center; margin-bottom: 20px;">
              <div style="font-size: 22px; font-weight: bold;">服务器</div>
            </div>
            <div class="setting-section">
              <div class="setting-group">
                <div class="setting-group-label">连接配置</div>
                <Item icon="dns" title="服务器地址" desc="自建 neotieba-server 的 HTTPS 或局域网地址" type="input" input-type="url"
                  :value="pwaServerUrl" placeholder="https://tieba-server.example.com"
                  @update:value="pwaServerUrl = String($event)" />
                <Item icon="key" title="访问密码 / Token" desc="若服务端未开启鉴权可留空" type="input" input-type="password"
                  :value="pwaServerToken" placeholder="输入 Token" @update:value="pwaServerToken = String($event)" />
              </div>
              <div class="setting-group">
                <div class="setting-group-label">操作</div>
                <Item icon="network_check" :title="pwaServerTesting ? '正在测试…' : '测试并保存'"
                  :desc="pwaServerError || pwaServerStatus || '验证连通性与 Token 后保存到本地'" type="button"
                  @click="savePwaServerSettings" />
                <Item v-if="!isPublicPagesOrigin()" icon="restore" title="重置为同源地址" desc="内网或 Docker 直连时自动使用当前站点地址"
                  type="button" @click="resetPwaServerToOrigin" />
              </div>
            </div>
          </div>

          <!-- 保存设置 -->
          <div v-if="currentPage === 8" class="settings-content">
            <div style="display: flex; text-align: left; gap: 10px; align-items: center; margin-bottom: 20px;">
              <div style="font-size: 22px; font-weight: bold;">保存</div>
            </div>
            <div class="setting-section">
              <div class="setting-group">
                <div class="setting-group-label">归档位置</div>
                <Item icon="folder_open" title="归档保存目录" :desc="archiveDir || '加载中…'" type="button"
                  @click="chooseArchiveDir" />
              </div>
              <div v-for="group in saveSettingGroups" :key="group.title" class="setting-group">
                <div class="setting-group-label">{{ group.title }}</div>
                <Item v-for="setting in group.items" :key="setting.id" :title="setting.title" :desc="setting.desc"
                  :icon="setting.icon" :type="setting.type" :value="'value' in setting ? setting.value : undefined"
                  @update:value="updateSetting(setting.id, $event)"
                  :placeholder="'placeholder' in setting ? setting.placeholder : undefined"
                  :min="'min' in setting ? setting.min : undefined" :max="'max' in setting ? setting.max : undefined"
                  :step="'step' in setting ? setting.step : undefined" />
              </div>
            </div>
          </div>

          <!-- 快捷键设置 -->
          <div v-if="currentPage === 9" class="settings-content">
            <div style="display: flex; text-align: left; gap: 10px; align-items: center; margin-bottom: 20px;">
              <div style="font-size: 22px; font-weight: bold;">快捷键</div>
            </div>
            <div class="setting-section">
              <Item icon="keyboard" title="启用键盘控制" type="toggle" desc="关闭后所有快捷键失效；按 ? 可随时查看当前键位"
                :value="settingsStore.keyboardEnabled" @update:value="updateSetting('keyboard_enabled', $event)" />
              <HotkeySettings />
            </div>
          </div>

          <!-- 关于 -->
          <div v-if="currentPage === 2" class="settings-content">
            <div style="display: flex; text-align: left; gap: 10px; align-items: center; margin-bottom: 15px;">
              <div style="font-size: 22px; font-weight: bold;">关于</div>
              <div
                style=" display: flex; align-items: center; gap: 10px; background-color: rgba(255,193, 49, 0.15); padding-right: 10px; border-radius: 5px; margin-left: auto;">
                <span
                  style="font-size: 14px; font-weight: bold; padding: 5px 10px; background-color: rgba( 36,200,219, 0.15); border-radius: 5px 0px 0px 5px;">Built
                  with</span>
                <img class="tauri-logo-light" src="/assets/tauri-logo-light.svg" height="20px" alt="Tauri">
                <img class="tauri-logo-dark" src="/assets/tauri-logo.svg" height="20px" alt="Tauri">
              </div>
            </div>
            <div style="display: flex; flex-direction: column; gap: 10px">
              <Item v-for="item in currentSettingItems" :key="item.id" :icon="item.icon" :title="item.title"
                :desc="item.desc" style="width: 100%;" @click="openAboutItem(item.title)"></Item>
            </div>
            <div style="font-size: 16px; font-weight: bold; margin: 20px 0 10px; text-align: left; display: flex;">
              <span>致谢</span>
              <span style="opacity: 0.5; font-size: 14px; margin-left: auto; font-weight: normal;">排名不分前后</span>
            </div>
            <div style="display: flex; flex-direction: column; gap: 10px">
              <Item v-for="item in acknowledgementItems" :key="item.title" :icon="item.icon" :avatar="item.avatar"
                :title="item.title" :desc="item.desc" style="width: 100%;" @click="openExternalUrl(item.url)"></Item>

            </div>
            <div style="font-size: 16px; font-weight: bold; margin: 20px 0 10px; text-align: left;">引用及参考
            </div>
            <div style="display: flex; flex-wrap: wrap; gap: 8px;">
              <RippleButton v-for="lib in supportLibraries" :key="lib.name"
                style="padding: 6px 12px; font-size: 13px; border-radius: 6px; box-shadow: none; background-color: rgba(var(--text-color), 0.06);"
                @click="openExternalUrl(lib.url)">
                {{ lib.name }}
              </RippleButton>
            </div>
          </div>
        </div>
      </div>
    </div>
  </Container>
</template>

<style scoped>
.setting-page {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  box-sizing: border-box;
}

.setting-page.narrow {
  padding: 5% 10%;
}

.setting-layout {
  display: flex;
  flex: 1;
  min-height: 0;
  width: 100%;
  padding-left: 10%;
  gap: 15px;
  margin-top: 10px;
  box-sizing: border-box;
}

.setting-nav {
  display: flex;
  flex-direction: column;
  flex: 0 0 22.22%;
  min-width: 200px;
  min-height: 0;
  gap: 10px;
  overflow-y: auto;
  overflow-x: hidden;
  padding-right: 8px;
  box-sizing: border-box;
  padding: 20px 8px;
}

.setting-user {
  margin-bottom: 10px;
  display: flex;
  align-items: center;
  gap: 10px;
}

.setting-body {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 20px 8px;
  box-sizing: border-box;
}

.setting-body>.settings-content {
  width: 85.7%;
}

.nav-item {
  box-shadow: none;
  padding: 6px 8px;
  font-size: 14px;
  opacity: 1;
}

.nav-item-inner {
  display: flex;
  gap: 10px;
  align-items: center;
}

.nav-item-title {
  flex: 1;
  min-width: 0;
  text-align: left;
}

.nav-item-chevron {
  font-size: 18px;
  opacity: 0.4;
}

.sub-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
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

/* 窄内容区：分类栏变为纵向入口列表（二级页模式），内容区进入分类后才显示 */
@container page (max-width: 720px) {
  .setting-layout {
    flex-direction: column;
    padding-left: 0;
  }

  .setting-nav {
    flex: 1;
    min-width: 0;
    gap: 6px;
  }

  .setting-body {
    flex: 1;
  }

  .setting-body>.settings-content {
    width: 100%;
  }

  .setting-user {
    margin-bottom: 4px;
  }

  .nav-item {
    width: 100%;
    padding: 12px 14px;
    background-color: rgba(var(--text-color), 0.04);
  }
}

.media-setting-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-left: 24px;
  padding-left: 12px;
  border-left: 2px solid rgba(var(--text-color), 0.12);
}

.tauri-logo-dark {
  display: none;
}

:global(:root.dark .tauri-logo-light) {
  display: none;
}

:global(:root.dark .tauri-logo-dark) {
  display: block;
}

.filter-button.selected {
  background-color: rgba(var(--text-color), 0.05);
  font-weight: bold;
}

.filter-button:hover {
  opacity: 0.5;
}

.filter-button {
  background-color: transparent;
  font-weight: normal;
}

.navi-bar {
  text-align: left;
}

.current-user {
  width: 100%;
  padding: 6px 8px;
  border-radius: 5px;
  background-color: rgba(var(--text-color), 0.1);
  gap: 10px;
}

.avatar {
  width: 50px;
  height: 50px;
  border-radius: 50px;
  object-fit: cover;
}

.avatar-placeholder {
  width: 50px;
  height: 50px;
  border-radius: 50px;
  background-color: rgba(var(--text-color), 0.1);
  display: flex;
  align-items: center;
  justify-content: center;
}

.avatar-placeholder .material-symbols-outlined {
  font-size: 28px;
  color: rgba(var(--text-color), 0.4);
}

.settings-content {
  animation: fadeIn 0.3s ease;
}

.display-detail-head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 20px;
}

.display-subnav {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.display-subnav {
  width: 100%;
}

.setting-group {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.setting-group-label {
  margin: 10px 6px 0;
  color: rgba(var(--text-color), 0.52);
  font-size: 12px;
  font-weight: 600;
}

@keyframes fadeIn {
  from {
    opacity: 0;
    transform: translateY(10px);
  }

  to {
    opacity: 1;
    transform: translateY(0);
  }
}

.setting-section {
  display: flex;
  flex-direction: column;
  gap: 10px
}
</style>
