<script module lang="ts">
  /** Positions over time, in metres and seconds: what the World animates and the motion graphs plot. */
  export interface Trajectory {
    t: number[];
    x: number[];
    y: number[];
  }
</script>

<script lang="ts">
  // The Physics workspace: Library (topics and constants) | World (the scene, 2D or 3D, with its
  // timeline) above the Paper | Inspector (given, unknown, found). Every divider is draggable.
  import { onDestroy } from "svelte";
  import type { Answer, Settings } from "$lib/engine";
  import Paper from "$lib/Paper.svelte";
  import Splitter from "$lib/Splitter.svelte";
  import { layout, LAYOUT_DEFAULTS, saveLayout, clampSize } from "$lib/layout.svelte";
  import { PHYSICS_DEFAULTS, SPEEDS, parsePhysics, type PaperState, type PhysicsState } from "$lib/project";
  import { PHYSICAL_CONSTANTS } from "$lib/constants";

  let {
    settings,
    render,
    onpin,
    onchange,
  }: {
    settings: Settings;
    render: (latex: string) => string;
    onpin: (latex: string, answer: Answer) => void;
    onchange?: () => void;
  } = $props();

  const STORE_KEY = "procalc.physics.v1";

  /** The Library's topics, in the order they arrive. */
  const TOPICS = [
    { id: "kinematics", name: "Kinematics", blurb: "suvat, projectiles, air drag", ready: false },
    { id: "forces", name: "Forces", blurb: "Newton's laws, inclines, pulleys", ready: false },
    { id: "energy", name: "Energy and momentum", blurb: "Work, collisions, springs, circles", ready: false },
    { id: "statics", name: "Statics and rotation", blurb: "Moments, beams, torque", ready: false },
  ];

  let phys = $state<PhysicsState>(load());
  let paper = $state<Paper | undefined>();
  let tab = $state<"topics" | "constants">("topics");
  let search = $state("");
  /** Phase 2 fills this from the chosen topic. */
  let trajectory = $state<Trajectory | null>(null);

  function load(): PhysicsState {
    try {
      return parsePhysics(JSON.parse(localStorage.getItem(STORE_KEY) ?? "null"));
    } catch {
      return { ...PHYSICS_DEFAULTS };
    }
  }

  function changed() {
    try {
      localStorage.setItem(STORE_KEY, JSON.stringify(phys));
    } catch {
      /* storage unavailable: the workspace just won't persist */
    }
    onchange?.();
  }

  export function getState(): PhysicsState {
    return { ...phys };
  }

  export function setState(s: PhysicsState | null) {
    pause();
    phys = s ? parsePhysics(s) : { ...PHYSICS_DEFAULTS };
    time = 0;
    changed();
  }

  export function getPaper(): PaperState | null {
    return paper?.getState() ?? null;
  }

  export function setPaper(s: PaperState) {
    paper?.setState(s);
  }

  export function insert(latex: string) {
    paper?.insert(latex);
  }

  // ---------- Timeline ----------

  let time = $state(0);
  let playing = $state(false);
  let raf = 0;
  let last = 0;

  function frame(now: number) {
    time = Math.min(phys.duration, time + ((now - last) / 1000) * phys.speed);
    last = now;
    if (time >= phys.duration) {
      playing = false;
      return;
    }
    raf = requestAnimationFrame(frame);
  }

  function play() {
    if (time >= phys.duration) time = 0;
    playing = true;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }

  function pause() {
    playing = false;
    cancelAnimationFrame(raf);
  }

  function toStart() {
    pause();
    time = 0;
  }

  function scrub(e: Event) {
    pause();
    time = Number((e.target as HTMLInputElement).value);
  }

  function setDuration(e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    if (!Number.isFinite(v) || v <= 0 || v > 3600) return;
    phys.duration = v;
    time = Math.min(time, v);
    changed();
  }

  function setSpeed(e: Event) {
    phys.speed = Number((e.target as HTMLSelectElement).value);
    changed();
  }

  function setWorld(w: "2d" | "3d") {
    phys.world = w;
    changed();
  }

  onDestroy(() => cancelAnimationFrame(raf));

  // ---------- World (2D) ----------

  /** The part of the world in view, in metres; the stage keeps 1 m the same size both ways. */
  const HOME = { xMin: -1, xMax: 20, yMin: -1, yMax: 10 };
  let box = $state({ ...HOME });
  let stageW = $state(600);
  let stageH = $state(320);

  /** Pixels per metre, and where the origin sits on screen. */
  const k = $derived(Math.min(stageW / (box.xMax - box.xMin), stageH / (box.yMax - box.yMin)));
  const ox = $derived(stageW / 2 - ((box.xMin + box.xMax) / 2) * k);
  const oy = $derived(stageH / 2 + ((box.yMin + box.yMax) / 2) * k);
  const sx = (x: number) => ox + x * k;
  const sy = (y: number) => oy - y * k;

  /** Grid spacing in metres: 1, 2 or 5 × 10ⁿ, about 60 px apart. */
  const step = $derived.by(() => {
    const raw = 60 / k;
    const p = 10 ** Math.floor(Math.log10(raw));
    return [1, 2, 5, 10].map((m) => m * p).find((s) => s >= raw) ?? 10 * p;
  });

  function ticks(lo: number, hi: number): number[] {
    const out: number[] = [];
    for (let v = Math.ceil(lo / step) * step; v <= hi + 1e-9; v += step) out.push(Math.abs(v) < step / 1e6 ? 0 : v);
    return out;
  }

  const visible = $derived({ xMin: -ox / k, xMax: (stageW - ox) / k, yMin: (oy - stageH) / k, yMax: oy / k });
  const xTicks = $derived(ticks(visible.xMin, visible.xMax));
  const yTicks = $derived(ticks(visible.yMin, visible.yMax));

  function label(v: number) {
    const digits = Math.max(0, -Math.floor(Math.log10(step)));
    return v.toFixed(digits).replace("-", "−");
  }

  /** Where the object is at the timeline's time, by straight-line interpolation. */
  const at = $derived.by(() => {
    const tr = trajectory;
    if (!tr || !tr.t.length) return null;
    let i = tr.t.findIndex((t) => t >= time);
    if (i <= 0) return { x: tr.x[i < 0 ? tr.t.length - 1 : 0], y: tr.y[i < 0 ? tr.t.length - 1 : 0], i: i < 0 ? tr.t.length - 1 : 0 };
    const f = (time - tr.t[i - 1]) / (tr.t[i] - tr.t[i - 1] || 1);
    return { x: tr.x[i - 1] + f * (tr.x[i] - tr.x[i - 1]), y: tr.y[i - 1] + f * (tr.y[i] - tr.y[i - 1]), i };
  });

  const pathD = $derived(trajectory ? trajectory.x.map((x, j) => `${j ? "L" : "M"}${sx(x).toFixed(1)},${sy(trajectory!.y[j]).toFixed(1)}`).join("") : "");

  // Drag to pan, wheel to zoom about the pointer, double-click for the home view.
  let drag: { x: number; y: number; box: typeof box } | null = null;

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, box: { ...box } };
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = (e.clientX - drag.x) / k;
    const dy = (e.clientY - drag.y) / k;
    box = { xMin: drag.box.xMin - dx, xMax: drag.box.xMax - dx, yMin: drag.box.yMin + dy, yMax: drag.box.yMax + dy };
  }

  function up() {
    drag = null;
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    const r = (e.currentTarget as Element).getBoundingClientRect();
    const wx = (e.clientX - r.left - ox) / k;
    const wy = (oy - (e.clientY - r.top)) / k;
    const f = Math.exp(e.deltaY * 0.0015);
    // Visible width beyond 1 mm and below 1000 km.
    const w = (box.xMax - box.xMin) * f;
    if (w < 0.001 || w > 1e6) return;
    box = { xMin: wx + (box.xMin - wx) * f, xMax: wx + (box.xMax - wx) * f, yMin: wy + (box.yMin - wy) * f, yMax: wy + (box.yMax - wy) * f };
  }

  function home() {
    box = { ...HOME };
  }

  // ---------- Constants ----------

  const shownConstants = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return PHYSICAL_CONSTANTS;
    return PHYSICAL_CONSTANTS.filter((c) => `${c.name} ${c.keywords} ${c.insert}`.toLowerCase().includes(q));
  });

  // ---------- Panel sizes ----------

  let gridEl = $state<HTMLElement | undefined>();
  let centreEl = $state<HTMLElement | undefined>();

  function setLibrary(w: number) {
    layout.phyLibrary = clampSize(w, 200, 480);
  }

  function setInspector(w: number) {
    layout.phyInspector = clampSize(w, 240, 560);
  }

  function setWorldShare(pct: number) {
    layout.phyWorld = clampSize(pct, 25, 85);
  }

  function worldFromY(y: number) {
    const r = centreEl!.getBoundingClientRect();
    setWorldShare(((y - r.top) / r.height) * 100);
  }
</script>

<div class="phy" bind:this={gridEl} style:--lib="{layout.phyLibrary}px" style:--insp="{layout.phyInspector}px">
  <!-- Library -->
  <aside class="panel library" aria-label="Library">
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "topics"} class:on={tab === "topics"} onclick={() => (tab = "topics")}>Topics</button>
      <button role="tab" aria-selected={tab === "constants"} class:on={tab === "constants"} onclick={() => (tab = "constants")}>Constants</button>
    </div>
    {#if tab === "topics"}
      <div class="label">Mechanics</div>
      <ul class="topics">
        {#each TOPICS as t}
          <li>
            <button class="topic" class:on={phys.topic === t.id} disabled={!t.ready} aria-disabled={!t.ready}>
              <span class="topic-name">{t.name}</span>
              <span class="topic-blurb">{t.blurb}</span>
              {#if !t.ready}<span class="soon">Soon</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      <p class="hint">Pick a topic, give what you know and ask for what you want; its lines go onto the Paper. Kinematics comes first.</p>
    {:else}
      <input class="search" type="search" placeholder="Find a constant…" bind:value={search} aria-label="Find a constant" />
      <ul class="constants">
        {#each shownConstants as c (c.insert)}
          <li>
            <button class="constant" onclick={() => insert(c.insert)} title="Insert {c.name} into the Paper">
              <span class="c-head">
                <span class="c-symbol">{@html render(c.symbol)}</span>
                <span class="c-name">{c.name}</span>
                {#if c.exact}<span class="chip">exact</span>{/if}
              </span>
              <span class="c-value">{@html render(c.value)}</span>
            </button>
          </li>
        {:else}
          <li class="hint">No constant matches “{search}”.</li>
        {/each}
      </ul>
      <p class="hint">Click one to put it on the Paper. Constants keep their symbol until you convert: <code>m_e c_0^2 → MeV</code>.</p>
    {/if}
  </aside>

  <Splitter
    label="Resize the Library"
    onmove={(x) => setLibrary(x - gridEl!.getBoundingClientRect().left - 6)}
    onstep={(dir, big) => setLibrary(layout.phyLibrary + dir * (big ? 80 : 20))}
    onreset={() => setLibrary(LAYOUT_DEFAULTS.phyLibrary)}
    onend={saveLayout}
  />

  <!-- World above the Paper -->
  <div class="centre" bind:this={centreEl} style:--world="{layout.phyWorld}%">
    <section class="panel world" aria-label="World">
      <div class="world-bar">
        <span class="label">World</span>
        <span class="spacer"></span>
        <div class="seg" role="radiogroup" aria-label="World view">
          <button role="radio" aria-checked={phys.world === "2d"} class:on={phys.world === "2d"} onclick={() => setWorld("2d")}>2D</button>
          <button role="radio" aria-checked={phys.world === "3d"} class:on={phys.world === "3d"} onclick={() => setWorld("3d")}>3D</button>
        </div>
        <button class="ghost small" onclick={home} title="Back to the starting view">Reset view</button>
      </div>
      <div class="stage" bind:clientWidth={stageW} bind:clientHeight={stageH}>
        {#if phys.world === "2d"}
          <svg
            width={stageW}
            height={stageH}
            role="img"
            aria-label="The 2D world"
            onpointerdown={down}
            onpointermove={move}
            onpointerup={up}
            onpointercancel={up}
            onwheel={wheel}
            ondblclick={home}
          >
            {#each xTicks as x}
              <line class="grid" class:axis={x === 0} x1={sx(x)} x2={sx(x)} y1="0" y2={stageH} />
            {/each}
            {#each yTicks as y}
              <line class="grid" class:axis={y === 0} y1={sy(y)} y2={sy(y)} x1="0" x2={stageW} />
            {/each}
            {#each xTicks as x}
              {#if x !== 0}<text class="tick" x={sx(x)} y={Math.min(stageH - 6, Math.max(14, sy(0) + 16))} text-anchor="middle">{label(x)}</text>{/if}
            {/each}
            {#each yTicks as y}
              {#if y !== 0}<text class="tick" x={Math.min(stageW - 6, Math.max(6, sx(0) - 6))} y={sy(y) + 4} text-anchor={sx(0) - 6 < 30 ? "start" : "end"}>{label(y)}</text>{/if}
            {/each}
            <text class="tick unit" x={stageW - 8} y={stageH - 8} text-anchor="end">metres</text>
            {#if trajectory}
              <path class="path" d={pathD} />
            {/if}
            {#if at}
              <circle class="body" cx={sx(at.x)} cy={sy(at.y)} r="9" />
            {/if}
          </svg>
          {#if !trajectory}
            <div class="empty">
              <p><b>No scene yet.</b> A topic from the Library sets one up here, and the timeline below plays it.</p>
              <p>Drag to move around, scroll to zoom, double-click to come back.</p>
            </div>
          {/if}
        {:else}
          <div class="empty three">
            <p><b>3D world</b></p>
            <p>The same scene in 3D arrives with kinematics. It loads only when you switch it on, so Math starts no slower.</p>
          </div>
        {/if}
      </div>
      <div class="timeline">
        <button class="icon" onclick={toStart} title="Back to the start" aria-label="Back to the start">⏮</button>
        <button class="icon play" onclick={() => (playing ? pause() : play())} title={playing ? "Pause" : "Play"} aria-label={playing ? "Pause" : "Play"}>
          {playing ? "⏸" : "▶"}
        </button>
        <input class="scrub" type="range" min="0" max={phys.duration} step="any" value={time} oninput={scrub} aria-label="Time" />
        <span class="clock">t = {time.toFixed(2)} s</span>
        <label class="field" title="How long the timeline runs">
          <span>of</span>
          <input type="number" min="0.1" max="3600" step="0.5" value={phys.duration} onchange={setDuration} aria-label="Duration in seconds" />
          <span>s</span>
        </label>
        <select value={phys.speed} onchange={setSpeed} aria-label="Playback speed" title="Playback speed">
          {#each SPEEDS as s}<option value={s}>{s}×</option>{/each}
        </select>
      </div>
    </section>

    <Splitter
      axis="y"
      label="Resize the World and the Paper"
      onmove={worldFromY}
      onstep={(dir, big) => setWorldShare(layout.phyWorld + dir * (big ? 10 : 3))}
      onreset={() => setWorldShare(LAYOUT_DEFAULTS.phyWorld)}
      onend={saveLayout}
    />

    <section class="paper-slot" aria-label="Paper">
      <Paper bind:this={paper} {settings} {render} {onpin} {onchange} storeKey="procalc.physics.paper.v1" />
    </section>
  </div>

  <Splitter
    label="Resize the Inspector"
    onmove={(x) => setInspector(gridEl!.getBoundingClientRect().right - x - 6)}
    onstep={(dir, big) => setInspector(layout.phyInspector - dir * (big ? 80 : 20))}
    onreset={() => setInspector(LAYOUT_DEFAULTS.phyInspector)}
    onend={saveLayout}
  />

  <!-- Inspector -->
  <aside class="panel inspector" aria-label="Inspector">
    <div class="label">What do you want?</div>
    <p class="hint">Once a topic is picked, the quantities you can ask for are listed here: each answer with its units, the formula and the steps.</p>
    {#each [{ name: "Given", blurb: "the values you know" }, { name: "Unknown", blurb: "what you asked for" }, { name: "Found", blurb: "worked out on the way" }] as g}
      <div class="group">
        <div class="group-head"><span class="label">{g.name}</span><span class="group-blurb">{g.blurb}</span></div>
        <p class="none">Nothing yet</p>
      </div>
    {/each}
    <div class="group">
      <div class="label">Units</div>
      <p class="hint">Answers name their units: kg·m/s² comes out as N, J/s as W. N·m stays as it is (it's also torque), and <code>→ kg·m/s^2</code> keeps the units you ask for.</p>
    </div>
  </aside>
</div>

<style>
  .phy {
    display: grid;
    grid-template-columns: var(--lib) auto minmax(0, 1fr) auto var(--insp);
    height: 100%;
    min-height: 0;
    padding: 6px 14px 14px;
    gap: 0;
  }

  .panel {
    background: var(--panel);
    border-radius: var(--radius);
    padding: 14px 16px;
    min-height: 0;
    min-width: 0;
    overflow: auto;
  }

  .label {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--muted);
  }

  .hint {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.45;
    margin: 10px 0 0;
  }

  code {
    font-family: var(--font-mono);
    font-size: 12px;
  }

  .spacer {
    flex: 1;
  }

  .chip,
  .soon {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.4px;
    text-transform: uppercase;
    border-radius: 999px;
    padding: 2px 7px;
    background: var(--bg);
    color: var(--muted);
    flex: none;
  }

  /* Library */
  .tabs,
  .seg {
    display: flex;
    gap: 2px;
    background: var(--bg);
    border-radius: 999px;
    padding: 3px;
  }

  .tabs {
    margin-bottom: 14px;
  }

  .tabs button,
  .seg button {
    flex: 1;
    border: none;
    background: none;
    border-radius: 999px;
    padding: 6px 12px;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
  }

  .tabs button.on,
  .seg button.on {
    background: var(--panel);
    color: var(--ink);
  }

  .topics,
  .constants {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .topic,
  .constant {
    width: 100%;
    text-align: left;
    border: 1px solid var(--line);
    background: none;
    border-radius: var(--radius-sm);
    padding: 9px 12px;
    font: inherit;
    color: var(--ink);
    cursor: pointer;
    display: grid;
    gap: 2px;
    position: relative;
  }

  .topic:disabled {
    cursor: default;
    opacity: 0.6;
  }

  .topic:not(:disabled):hover,
  .constant:hover,
  .topic.on {
    border-color: var(--accent-strong);
  }

  .topic-name {
    font-weight: 650;
  }

  .topic-blurb {
    color: var(--muted);
    font-size: 12.5px;
  }

  .topic .soon {
    position: absolute;
    top: 9px;
    right: 10px;
  }

  .search {
    width: 100%;
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--ink);
    border-radius: 999px;
    padding: 7px 12px;
    font: inherit;
    font-size: 13.5px;
  }

  .c-head {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .c-symbol {
    font-size: 16px;
    min-width: 28px;
  }

  .c-name {
    font-weight: 600;
    font-size: 13.5px;
    flex: 1;
  }

  .c-value {
    color: var(--muted);
    font-size: 12.5px;
    overflow-x: auto;
  }

  /* Centre: World above the Paper */
  .centre {
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }

  .world {
    flex: 0 0 var(--world);
    display: flex;
    flex-direction: column;
    padding: 10px 12px;
    overflow: hidden;
  }

  .world-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px 8px;
  }

  .seg button {
    padding: 4px 12px;
  }

  .ghost {
    background: var(--bg);
    border: none;
    border-radius: 999px;
    padding: 5px 12px;
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
  }

  .stage {
    position: relative;
    flex: 1;
    min-height: 80px;
    border-radius: var(--radius-sm);
    background: var(--bg);
    overflow: hidden;
  }

  .stage svg {
    position: absolute;
    inset: 0;
    cursor: grab;
    touch-action: none;
  }

  .stage svg:active {
    cursor: grabbing;
  }

  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }

  .grid.axis {
    stroke: var(--muted);
    stroke-width: 1.4;
  }

  .tick {
    fill: var(--muted);
    font-size: 11px;
    font-family: var(--font-mono);
    user-select: none;
  }

  .path {
    fill: none;
    stroke: var(--accent-strong);
    stroke-width: 2;
    stroke-dasharray: 5 5;
  }

  .body {
    fill: var(--accent);
    stroke: var(--accent-ink);
    stroke-width: 1.5;
  }

  .empty {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    width: min(420px, calc(100% - 32px));
    text-align: center;
    color: var(--muted);
    font-size: 13.5px;
    line-height: 1.45;
    background: color-mix(in srgb, var(--panel) 88%, transparent);
    border-radius: var(--radius-sm);
    padding: 12px 16px;
    pointer-events: none;
  }

  .empty p {
    margin: 4px 0;
  }

  .empty b {
    color: var(--ink);
  }

  .timeline {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 4px 2px;
    flex-wrap: wrap;
  }

  .icon {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: none;
    background: var(--bg);
    color: var(--ink);
    cursor: pointer;
    font-size: 13px;
    flex: none;
  }

  .icon.play {
    background: var(--accent);
    color: var(--accent-ink);
  }

  .scrub {
    flex: 1;
    min-width: 120px;
    accent-color: var(--accent-strong);
  }

  .clock {
    font-family: var(--font-mono);
    font-size: 12.5px;
    min-width: 88px;
  }

  .field {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--muted);
    font-size: 12.5px;
  }

  .field input {
    width: 62px;
  }

  .timeline input[type="number"],
  .timeline select {
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--ink);
    border-radius: 8px;
    padding: 4px 6px;
    font: inherit;
    font-size: 12.5px;
  }

  .paper-slot {
    flex: 1;
    min-height: 0;
    background: var(--panel);
    border-radius: var(--radius);
    overflow: hidden;
  }

  /* Inspector */
  .group {
    margin-top: 18px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }

  .group-head {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .group-blurb {
    color: var(--muted);
    font-size: 12px;
  }

  .none {
    margin: 6px 0 0;
    font-size: 13px;
    color: var(--muted);
    font-style: italic;
  }

  /* Phones and narrow windows: one column, no dividers. */
  @media (max-width: 860px) {
    .phy {
      display: flex;
      flex-direction: column;
      gap: 12px;
      overflow: auto;
      padding: 6px 16px 16px;
    }

    .phy > :global(.splitter),
    .centre > :global(.splitter) {
      display: none;
    }

    .centre {
      gap: 12px;
    }

    .world {
      flex: none;
      height: 420px;
    }

    .paper-slot {
      flex: none;
      height: 70vh;
    }

    .panel {
      overflow: visible;
    }
  }
</style>
