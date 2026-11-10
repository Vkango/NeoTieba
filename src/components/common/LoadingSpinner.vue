<template>
  <svg class="loading-spinner" viewBox="0 0 16 16" aria-hidden="true">
    <g class="loading-ring-rotation">
      <path class="loading-ring-arc" fill="none" stroke="rgb(var(--primary-color))" stroke-width="2.25"
        stroke-linecap="round" stroke-dasharray="32.4" stroke-dashoffset="32.4"
        d="M8 1.125A6.875 6.875 0 1 1 1.125 8" />
    </g>
  </svg>
</template>

<style scoped>
.loading-spinner {
  display: block;
  width: 16px;
  height: 16px;
  flex: 0 0 16px;
  overflow: visible;
}

.loading-ring-rotation {
  transform-origin: 50% 50%;
  animation: loading-ring-rotate 1568.63ms linear infinite;
}

.loading-ring-arc {
  transform-origin: 50% 50%;
  animation: loading-ring-fill 1333ms cubic-bezier(.4, 0, .2, 1) infinite,
    loading-ring-orbit 5332ms steps(4) infinite;
}

@keyframes loading-ring-rotate {
  to { transform: rotate(360deg); }
}

@keyframes loading-ring-fill {
  0% { stroke-dashoffset: 32.3; }
  50% { stroke-dashoffset: 0; }
  100% { stroke-dashoffset: -31.9; }
}

@keyframes loading-ring-orbit {
  to { transform: rotate(-360deg); }
}
</style>
