import { defineStore } from 'pinia';
import { ref } from 'vue';

export type HistoryItemType = 'thread' | 'bar' | 'user';

export interface HistoryTopicMeta {
    barName?: string;
    barIcon?: string;
    authorName?: string;
    authorUid?: string;
    authorIcon?: string;
}

export interface HistoryItem extends HistoryTopicMeta {
    id: string;
    type: HistoryItemType;
    title: string;
    target: string;
    icon: string;
    timestamp: number;
}

export const useHistoryStore = defineStore('history', () => {
    const items = ref<HistoryItem[]>([]);

    function addHistory(item: Omit<HistoryItem, 'id' | 'timestamp'>): void {
        const id = `${item.type}:${item.target}`;
        const existing = items.value.find(entry => entry.id === id);
        items.value = [
            {
                ...item,
                barName: item.barName || existing?.barName,
                barIcon: item.barIcon || existing?.barIcon,
                authorName: item.authorName || existing?.authorName,
                authorUid: item.authorUid || existing?.authorUid,
                authorIcon: item.authorIcon || existing?.authorIcon,
                id,
                timestamp: Date.now(),
            },
            ...items.value.filter(entry => entry.id !== id),
        ].slice(0, 100);
    }

    function clearHistory(): void {
        items.value = [];
    }

    return {
        items,
        addHistory,
        clearHistory,
    };
}, {
    persist: {
        storage: localStorage,
    },
});
