<template>
    <div class="loading">
        <LoadingSpinner />
        <span>Loading...</span>
    </div>
</template>
<script setup lang="ts">
import LoadingSpinner from './LoadingSpinner.vue';
</script>
<style scoped>
.loading {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 10px;
    padding: 8px 15px;
    background-color: rgba(var(--background-color), 0.5);
    width: fit-content;
    border-radius: 50px;
    border: 1px solid rgba(var(--text-color), 0.05);
}

</style>
