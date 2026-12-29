<script setup lang="ts">
import { animate } from 'animejs'
const animations = new Map<Element, ReturnType<typeof animate>>()
function enter(el: Element, done: () => void) {
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    done()
    return
  }
  animations.set(
    el,
    animate(el, {
      opacity: [0, 1],
      translateY: [10, 0],
      duration: 240,
      ease: 'outCubic',
      onComplete: () => {
        animations.delete(el)
        done()
      },
    }),
  )
}
function leave(el: Element, done: () => void) {
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    done()
    return
  }
  animations.set(
    el,
    animate(el, {
      opacity: [1, 0],
      translateY: [0, -5],
      duration: 100,
      ease: 'inCubic',
      onComplete: () => {
        animations.delete(el)
        done()
      },
    }),
  )
}
function cancel(el: Element) {
  animations.get(el)?.revert()
  animations.delete(el)
}
onUnmounted(() => {
  animations.forEach((a) => a.revert())
  animations.clear()
})
</script>
<template>
  <Transition
    mode="out-in"
    :css="false"
    @enter="enter"
    @leave="leave"
    @enter-cancelled="cancel"
    @leave-cancelled="cancel"
    ><slot
  /></Transition>
</template>
