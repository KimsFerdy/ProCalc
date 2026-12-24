<script lang="ts">
  // A drag bar between two panels. It reports where the pointer is (clientX for a bar between
  // columns, clientY for one between rows) and the parent turns that into a size. Arrow keys
  // nudge it (Shift for bigger steps) and a double-click puts the default size back.
  let {
    axis = "x",
    label,
    onmove,
    onstep,
    onreset,
    onend,
  }: {
    /** "x": the bar sits between columns and moves left/right. "y": between rows. */
    axis?: "x" | "y";
    label: string;
    onmove: (pos: number) => void;
    /** An arrow key: +1 for right/down, -1 for left/up. The parent turns it into a size. */
    onstep?: (dir: 1 | -1, big: boolean) => void;
    onreset?: () => void;
    /** Called once a drag, a key press or a reset is finished (the place to save). */
    onend?: () => void;
  } = $props();

  let dragging = $state(false);

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const bar = e.currentTarget as HTMLElement;
    bar.setPointerCapture(e.pointerId);
    dragging = true;
    document.body.classList.add(axis === "x" ? "resizing-x" : "resizing-y");
    const move = (m: PointerEvent) => onmove(axis === "x" ? m.clientX : m.clientY);
    const up = () => {
      bar.removeEventListener("pointermove", move);
      bar.removeEventListener("pointerup", up);
      bar.removeEventListener("pointercancel", up);
      document.body.classList.remove("resizing-x", "resizing-y");
      dragging = false;
      onend?.();
    };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", up);
    bar.addEventListener("pointercancel", up);
  }

  function key(e: KeyboardEvent) {
    const back = axis === "x" ? "ArrowLeft" : "ArrowUp";
    const fwd = axis === "x" ? "ArrowRight" : "ArrowDown";
    if (e.key !== back && e.key !== fwd) return;
    // The workspaces use the arrow keys too (the unit circle turns the angle with them).
    e.preventDefault();
    e.stopPropagation();
    onstep?.(e.key === fwd ? 1 : -1, e.shiftKey);
    onend?.();
  }

  function reset() {
    onreset?.();
    onend?.();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="splitter {axis}"
  class:dragging
  role="separator"
  tabindex="0"
  aria-orientation={axis === "x" ? "vertical" : "horizontal"}
  aria-label={label}
  title="{label} (double-click to reset)"
  onpointerdown={down}
  onkeydown={key}
  ondblclick={reset}
></div>

<style>
  .splitter {
    position: relative;
    flex: none;
    touch-action: none;
    outline: none;
  }

  .splitter.x {
    width: 12px;
    cursor: ew-resize;
  }

  .splitter.y {
    height: 12px;
    cursor: ns-resize;
  }

  /* The visible grip: a short rounded line in the middle of the bar. */
  .splitter::after {
    content: "";
    position: absolute;
    border-radius: 2px;
    background: var(--line);
    transition: background 120ms ease;
  }

  .splitter.x::after {
    top: 50%;
    left: 4px;
    width: 4px;
    height: 48px;
    margin-top: -24px;
  }

  .splitter.y::after {
    left: 50%;
    top: 4px;
    width: 48px;
    height: 4px;
    margin-left: -24px;
  }

  .splitter:hover::after,
  .splitter:focus-visible::after,
  .splitter.dragging::after {
    background: var(--accent-strong, var(--muted));
  }

  /* While dragging, keep the resize cursor everywhere and stop text getting selected. */
  :global(body.resizing-x),
  :global(body.resizing-x *) {
    cursor: ew-resize !important;
    user-select: none !important;
  }

  :global(body.resizing-y),
  :global(body.resizing-y *) {
    cursor: ns-resize !important;
    user-select: none !important;
  }
</style>
