import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import ts from 'typescript';

const source = await readFile(new URL('../src/utils/session-restore.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ES2020 } });
const { serializeTabSession, normalizeTabSession } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`);

test('serializes tabs, split groups, widths, and thread reading floor while excluding Welcome', () => {
  const session = serializeTabSession({
    groups: [
      { id: 'group-1', activeKey: 'bar-1' },
      { id: 'group-2', activeKey: 'thread-1', hidden: true },
    ],
    mainGroupId: 'group-1',
    groupWidths: [520, 680],
    splitOpenMode: 'main',
    activeKey: 'bar-1',
    tabs: [
      {
        id: 1, key: 'welcome', renderKey: 'welcome', selected: false,
        icon: '/assets/apps.svg', title: '欢迎', component: { __name: 'Welcome' },
        props: { key_: 'welcome' }, icon_invert: true, show: false, position: 0,
        desc: '欢迎', content: '', groupId: 'group-1',
      },
      {
        id: 2, key: 'bar-1', renderKey: 'bar-1', selected: true,
        icon: '/assets/bar.png', title: '图拉丁吧', component: { __name: 'ViewBarThreads' },
        props: { key_: 'bar-1', barName: '图拉丁' }, icon_invert: false, show: true, position: 1,
        desc: '图拉丁吧', content: '', groupId: 'group-1',
      },
      {
        id: 3, key: 'thread-1', renderKey: 'thread-1', selected: false,
        icon: '/assets/bar.png', title: '帖子标题', component: { __name: 'ViewThread' },
        props: { key_: 'thread-1', tid: '9047774506', navigationRequestId: 3 },
        icon_invert: false, show: true, position: 2,
        desc: '帖子标题', content: '', groupId: 'group-2',
        readingFloor: 42,
      },
    ],
  });

  assert.ok(session);
  assert.equal(session.tabs.length, 2);
  assert.deepEqual(session.groupWidths, [520, 680]);
  assert.equal(session.splitOpenMode, 'main');
  assert.equal(session.activeKey, 'bar-1');
  assert.equal(session.groups[1].hidden, true);
  assert.deepEqual(session.tabs[1].props, {
    key_: 'thread-1',
    tid: '9047774506',
    initialFloor: 42,
  });
});

test('normalizes broken sessions: drops empty groups, unhides when all hidden, fixes activeKey', () => {
  const normalized = normalizeTabSession({
    version: 1,
    groups: [
      { id: 'group-empty', activeKey: 'missing', hidden: true },
      { id: 'group-2', activeKey: 'missing', hidden: true },
    ],
    mainGroupId: 'group-empty',
    groupWidths: [400, 600],
    splitOpenMode: 'auto',
    activeKey: 'missing',
    tabs: [
      {
        key: 'bad-thread',
        componentName: 'ViewThread',
        title: '坏帖子',
        icon: '',
        icon_invert: false,
        groupId: 'group-empty',
        props: { key_: 'bad-thread' }, // missing tid -> dropped
      },
      {
        key: 'home-1',
        componentName: 'Home',
        title: '首页',
        icon: '/assets/home.svg',
        icon_invert: true,
        groupId: 'group-2',
        props: { key_: 'home-1' },
      },
    ],
  });

  assert.ok(normalized);
  assert.equal(normalized.groups.length, 1);
  assert.equal(normalized.groups[0].id, 'group-2');
  assert.equal(normalized.groups[0].hidden, undefined);
  assert.equal(normalized.groups[0].activeKey, 'home-1');
  assert.equal(normalized.mainGroupId, 'group-2');
  assert.deepEqual(normalized.groupWidths, []);
  assert.equal(normalized.activeKey, 'home-1');
});

test('returns null when no restorable tabs exist', () => {
  assert.equal(normalizeTabSession({ version: 1, groups: [], tabs: [] }), null);
  assert.equal(normalizeTabSession({ version: 999, groups: [], tabs: [] }), null);
});
