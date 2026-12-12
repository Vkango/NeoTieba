import type { SplitGroup, TabItem } from '@/types/common';

export const TAB_SESSION_STORAGE_KEY = 'neotieba-tab-session';
const SESSION_VERSION = 1;

export type RestorableComponentName =
  | 'Search'
  | 'Home'
  | 'FollowBar'
  | 'My'
  | 'Setting'
  | 'Debug'
  | 'ViewThread'
  | 'ViewBarThreads'
  | 'User'
  | 'SearchInBar'
  | 'Favourite'
  | 'History'
  | 'LocalThreads';

const RESTORABLE_COMPONENTS = new Set<RestorableComponentName>([
  'Search',
  'Home',
  'FollowBar',
  'My',
  'Setting',
  'Debug',
  'ViewThread',
  'ViewBarThreads',
  'User',
  'SearchInBar',
  'Favourite',
  'History',
  'LocalThreads',
]);

export interface PersistedTab {
  key: string;
  componentName: RestorableComponentName;
  title: string;
  icon: string;
  icon_invert: boolean;
  groupId: string;
  props: Record<string, unknown>;
  authorIcon?: string;
}

export interface PersistedTabSession {
  version: number;
  groups: SplitGroup[];
  mainGroupId: string;
  groupWidths: number[];
  splitOpenMode: 'auto' | 'main';
  activeKey: string | null;
  tabs: PersistedTab[];
}

export interface SessionSnapshotInput {
  tabs: TabItem[];
  groups: SplitGroup[];
  mainGroupId: string;
  groupWidths: number[];
  splitOpenMode: 'auto' | 'main';
  activeKey: string | null;
}

function getComponentName(component: unknown): string | null {
  if (!component || (typeof component !== 'object' && typeof component !== 'function')) return null;
  const named = component as { __name?: unknown; name?: unknown };
  if (typeof named.__name === 'string' && named.__name) return named.__name;
  if (typeof named.name === 'string' && named.name) return named.name;
  return null;
}

function isRestorableComponentName(name: unknown): name is RestorableComponentName {
  return typeof name === 'string' && RESTORABLE_COMPONENTS.has(name as RestorableComponentName);
}

function sanitizeProps(
  componentName: RestorableComponentName,
  rawProps: Record<string, unknown> | undefined,
  fallbackKey: string,
  readingFloor?: number,
): Record<string, unknown> | null {
  const props = rawProps && typeof rawProps === 'object' ? rawProps : {};
  const key_ = typeof props.key_ === 'number' || typeof props.key_ === 'string'
    ? props.key_
    : fallbackKey;

  switch (componentName) {
    case 'ViewThread': {
      const tid = props.tid;
      if (tid === undefined || tid === null || String(tid).trim() === '') return null;
      const floor = typeof readingFloor === 'number' && Number.isFinite(readingFloor) && readingFloor > 1
        ? Math.floor(readingFloor)
        : (typeof props.initialFloor === 'number' && Number.isFinite(props.initialFloor) && props.initialFloor > 1
          ? Math.floor(props.initialFloor)
          : undefined);
      return {
        key_,
        tid: typeof tid === 'number' ? tid : String(tid),
        ...(props.local ? { local: true } : {}),
        ...(floor ? { initialFloor: floor } : {}),
      };
    }
    case 'ViewBarThreads': {
      const barName = props.barName;
      if (typeof barName !== 'string' || !barName.trim()) return null;
      return { key_, barName };
    }
    case 'User': {
      const uid = props.uid;
      if (uid === undefined || uid === null || String(uid).trim() === '') return null;
      return { key_, uid: typeof uid === 'number' ? uid : String(uid) };
    }
    case 'SearchInBar': {
      const barName = props.barName;
      if (typeof barName !== 'string' || !barName.trim()) return null;
      return {
        key_,
        barName,
        ...(typeof props.barIcon === 'string' && props.barIcon ? { barIcon: props.barIcon } : {}),
      };
    }
    default:
      return { key_ };
  }
}

export function serializeTabSession(input: SessionSnapshotInput): PersistedTabSession | null {
  const orderedTabs = [...input.tabs]
    .filter(tab => tab.show !== false)
    .sort((a, b) => a.position - b.position);

  const tabs: PersistedTab[] = [];
  const seenKeys = new Set<string>();

  for (const tab of orderedTabs) {
    const key = String(tab.key ?? '');
    if (!key || seenKeys.has(key)) continue;
    const componentName = getComponentName(tab.component);
    if (!isRestorableComponentName(componentName)) continue;
    const props = sanitizeProps(componentName, tab.props, key, tab.readingFloor);
    if (!props) continue;

    seenKeys.add(key);
    tabs.push({
      key,
      componentName,
      title: typeof tab.title === 'string' ? tab.title : '',
      icon: typeof tab.icon === 'string' ? tab.icon : '',
      icon_invert: Boolean(tab.icon_invert),
      groupId: typeof tab.groupId === 'string' ? tab.groupId : '',
      props,
      ...(typeof tab.authorIcon === 'string' && tab.authorIcon ? { authorIcon: tab.authorIcon } : {}),
    });
  }

  return normalizeTabSession({
    version: SESSION_VERSION,
    groups: input.groups.map(group => ({
      id: group.id,
      activeKey: group.activeKey,
      ...(group.hidden ? { hidden: true } : {}),
    })),
    mainGroupId: input.mainGroupId,
    groupWidths: [...input.groupWidths],
    splitOpenMode: input.splitOpenMode === 'main' ? 'main' : 'auto',
    activeKey: input.activeKey,
    tabs,
  });
}

export function normalizeTabSession(raw: unknown): PersistedTabSession | null {
  if (!raw || typeof raw !== 'object') return null;
  const data = raw as Partial<PersistedTabSession>;
  if (data.version !== SESSION_VERSION) return null;
  if (!Array.isArray(data.tabs) || !Array.isArray(data.groups)) return null;

  const tabs: PersistedTab[] = [];
  const seenKeys = new Set<string>();

  for (const entry of data.tabs) {
    if (!entry || typeof entry !== 'object') continue;
    const key = typeof entry.key === 'string' ? entry.key : '';
    if (!key || seenKeys.has(key)) continue;
    if (!isRestorableComponentName(entry.componentName)) continue;
    const props = sanitizeProps(entry.componentName, entry.props as Record<string, unknown>, key);
    if (!props) continue;

    seenKeys.add(key);
    tabs.push({
      key,
      componentName: entry.componentName,
      title: typeof entry.title === 'string' ? entry.title : '',
      icon: typeof entry.icon === 'string' ? entry.icon : '',
      icon_invert: Boolean(entry.icon_invert),
      groupId: typeof entry.groupId === 'string' ? entry.groupId : '',
      props,
      ...(typeof entry.authorIcon === 'string' && entry.authorIcon ? { authorIcon: entry.authorIcon } : {}),
    });
  }

  if (tabs.length === 0) return null;

  const rawGroups: SplitGroup[] = [];
  const seenGroupIds = new Set<string>();
  for (const group of data.groups) {
    if (!group || typeof group !== 'object') continue;
    const id = typeof group.id === 'string' && group.id ? group.id : '';
    if (!id || seenGroupIds.has(id)) continue;
    seenGroupIds.add(id);
    rawGroups.push({
      id,
      activeKey: typeof group.activeKey === 'string' ? group.activeKey : null,
      ...(group.hidden ? { hidden: true } : {}),
    });
  }

  if (rawGroups.length === 0) {
    rawGroups.push({ id: 'group-1', activeKey: tabs[0].key });
  }

  const fallbackGroupId = rawGroups[0].id;
  for (const tab of tabs) {
    if (!seenGroupIds.has(tab.groupId)) {
      tab.groupId = fallbackGroupId;
    }
  }

  const occupiedGroupIds = new Set(tabs.map(tab => tab.groupId));
  const groups = rawGroups.filter(group => occupiedGroupIds.has(group.id));
  if (groups.length === 0) return null;

  // Ensure at least one pane is visible on screen.
  if (groups.every(group => group.hidden)) {
    delete groups[0].hidden;
  }

  // Ensure each group's activeKey belongs to a tab inside that group.
  for (const group of groups) {
    const members = tabs.filter(tab => tab.groupId === group.id);
    if (!group.activeKey || !members.some(tab => tab.key === group.activeKey)) {
      group.activeKey = members[0]?.key ?? null;
    }
  }

  // Keep tabs ordered contiguously by group order (matches TabStore invariant).
  const orderedTabs: PersistedTab[] = [];
  for (const group of groups) {
    for (const tab of tabs) {
      if (tab.groupId === group.id) orderedTabs.push(tab);
    }
  }

  const mainGroupId = typeof data.mainGroupId === 'string' && groups.some(g => g.id === data.mainGroupId)
    ? data.mainGroupId
    : groups[0].id;

  const rawWidths = Array.isArray(data.groupWidths) ? data.groupWidths : [];
  const validWidths = rawWidths.length === rawGroups.length
    && groups.length === rawGroups.length
    && rawWidths.every(w => typeof w === 'number' && Number.isFinite(w) && w > 0);
  const groupWidths = validWidths ? rawWidths.map(w => Number(w)) : [];

  const splitOpenMode: 'auto' | 'main' = data.splitOpenMode === 'main' ? 'main' : 'auto';

  const activeTab = typeof data.activeKey === 'string'
    ? orderedTabs.find(tab => tab.key === data.activeKey)
    : undefined;
  const activeGroup = activeTab ? groups.find(g => g.id === activeTab.groupId) : undefined;
  const firstVisibleGroup = groups.find(g => !g.hidden) ?? groups[0];
  const activeKey = activeTab && activeGroup && !activeGroup.hidden
    ? activeTab.key
    : (firstVisibleGroup.activeKey ?? orderedTabs[0].key);

  return {
    version: SESSION_VERSION,
    groups,
    mainGroupId,
    groupWidths,
    splitOpenMode,
    activeKey,
    tabs: orderedTabs,
  };
}

export function saveTabSession(input: SessionSnapshotInput): void {
  try {
    const serialized = serializeTabSession(input);
    if (!serialized) {
      localStorage.removeItem(TAB_SESSION_STORAGE_KEY);
      return;
    }
    localStorage.setItem(TAB_SESSION_STORAGE_KEY, JSON.stringify(serialized));
  } catch (error) {
    console.error('[session-restore] failed to save tab session:', error);
  }
}

export function loadTabSession(): PersistedTabSession | null {
  try {
    const raw = localStorage.getItem(TAB_SESSION_STORAGE_KEY);
    if (!raw) return null;
    return normalizeTabSession(JSON.parse(raw));
  } catch (error) {
    console.error('[session-restore] failed to load tab session:', error);
    return null;
  }
}

export function clearTabSession(): void {
  try {
    localStorage.removeItem(TAB_SESSION_STORAGE_KEY);
  } catch { /* ignore storage errors */ }
}
