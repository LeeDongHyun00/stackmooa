// 흐름도: 돌(노드)과 물길(연결선), 그 위를 흐르는 요청(캔버스 한 장).

const DEFAULT_ICON = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16Z";
/** 이보다 좁거나 낮으면 줄이지 않고 틀 안에서 굴려 본다. 글자를 줄이지 않기 위해서다. */
const LEAST = { width: 540, height: 400 };
const MOST_HEIGHT = 780;
/** 큰 돌은 세 줄이 겹치지 않을 만큼 높을 때만 쓴다(tall). 넓어도 낮으면 작은 돌을 쓴다. */
const SIZES = [
  { from: 940, tall: 440, stone: [172, 66], pad: 20, inset: 38, drop: 48, gap: 100, reach: 84 },
  { from: 700, tall: 420, stone: [152, 60], pad: 16, inset: 34, drop: 46, gap: 90, reach: 66 },
  { from: 0, tall: 0, stone: [110, 46], pad: 11, inset: 32, drop: 40, gap: 86, reach: 0 },
];

/**
 * 돌의 자리. 물은 왼쪽 위에서 오른쪽 아래로 흐른다.
 * 사용자에게서 나가는 네 길은 도착하는 곳의 위아래 순서대로 떠나므로 서로 건너지 않는다. 서버 함수의 물은 바로 아래 Data API로 떨어진다.
 */
function placeStones(frameWidth, frameHeight, nodes) {
  const width = Math.max(LEAST.width, frameWidth);
  const height = Math.max(LEAST.height, frameHeight);
  const { stone: [sw, sh], pad, inset, drop, gap, reach } = SIZES.find((one) => width >= one.from && height >= one.tall);
  const tall = Math.min(height, MOST_HEIGHT);
  const start = (height - tall) / 2;
  const free = (width - 4 * sw - pad - 10) / 3;
  const [x0, x1, middleColumn, x3] = [0, 1, 2, 3].map((i) => 3 + sw / 2 + i * (sw + free));
  // 데이터베이스로 모이는 세 물길이 가파르게 꺾이지 않을 만큼 마지막 열을 띄운다.
  const x2 = Math.min(middleColumn, x3 - sw - reach);
  const top = start + inset + sh / 2;
  const vercelEnd = top + sh / 2 + pad - 2;
  const api = vercelEnd + drop + pad + sh / 2;
  const low = start + tall - pad - sh / 2 - 4;
  const middle = (api + low) / 2;
  const functions = x2 - Math.min(26, free * 0.25);
  // 두 돌 사이에 요청 수 글자가 들어갈 만큼은 늘 벌린다.
  const site = Math.min(x1 - free * 0.2, functions - sw - gap);
  const places = {
    client: [x0, (api + middle) / 2 + 8], "vercel.site": [site, top], "vercel.functions": [functions, top],
    "supabase.data_api": [x2, api], "supabase.auth": [x2, middle], "supabase.storage": [x2, low], "supabase.database": [x3, middle],
  };
  // 이 시안에 자리가 없는 노드(Realtime, Edge Functions, 앞으로 늘 종류)는 빈 곳에 차례로 놓는다. 앱에서는 자동 배치가 맡는다.
  const spare = [[x3, low], [x3, api], [x0, low], [site, low]];
  nodes.filter((node) => node.presence !== "absent" && !places[node.kind]).forEach((node, i) => { places[node.kind] = spare[i % spare.length]; });
  const box = (left, right, from, to) => [left - sw / 2 - pad, from, right - left + sw + 2 * pad, to - from];
  const supabaseTop = vercelEnd + drop - 8;
  return {
    width, height, sw, sh, places, compact: sw < 120,
    zones: { vercel: box(site, functions, start, vercelEnd), supabase: box(x2, x3, supabaseTop, start + tall) },
    // Supabase의 이름은 서버 함수에서 떨어지는 물을 피해 오른쪽 열에 둔다.
    names: { vercel: [site - sw / 2 + 4, start + (inset - 20) / 2 + 1], supabase: [x3 - sw / 2 + 4, supabaseTop + (inset - 20) / 2 + 1] },
  };
}

const EXIT = { "supabase.data_api": -12, "supabase.auth": 0, "supabase.storage": 12 };
const ENTER = { "supabase.data_api": -13, "supabase.auth": 0, "supabase.storage": 13 };

function pathBetween({ places, sw, sh }, from, to) {
  const [[x1, y1], [x2, y2]] = [places[from], places[to]];
  if (from === "client" && to === "vercel.site") {
    const [y, end] = [y1 - sh / 2, x2 - sw / 2];
    return `M${x1} ${y} C ${x1} ${y2 + (y - y2) * 0.3}, ${x1 + (end - x1) * 0.25} ${y2}, ${end} ${y2}`;
  }
  if (Math.abs(x2 - x1) < sw) {
    const down = y2 > y1 ? 1 : -1;
    const [begin, end] = [y1 + (down * sh) / 2, y2 - (down * sh) / 2];
    return `M${x1} ${begin} C ${x1} ${(begin + end) / 2}, ${x2} ${(begin + end) / 2}, ${x2} ${end}`;
  }
  const side = x2 > x1 ? 1 : -1;
  const [start, end] = [x1 + (side * sw) / 2, x2 - (side * sw) / 2];
  const [leave, enter] = [y1 + (from === "client" ? EXIT[to] ?? 0 : 0), y2 + (to === "supabase.database" ? ENTER[from] ?? 0 : 0)];
  const bend = (end - start) * 0.48;
  return `M${start} ${leave} C ${start + bend} ${leave}, ${end - bend} ${enter}, ${end} ${enter}`;
}

const ICONS = {
  client: "M12 11.5a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7.5 9c.6-4 3.7-6 7.5-6s6.9 2 7.5 6",
  "vercel.site": "M3.5 5h17v14h-17zM3.5 9.5h17", "vercel.functions": "m8.5 7-5 5 5 5m7-10 5 5-5 5",
  "supabase.data_api": "M4 8h13m-3.5-3.5L17 8l-3.5 3.5M20 16H7m3.5-3.5L7 16l3.5 3.5", "supabase.auth": "M8.5 14.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9Zm4.3-3H21v4m-4-4v3",
  "supabase.storage": "M4 6h6l2 2.5h8V19H4z", "supabase.database": "M5 6.5C5 4.8 8 4 12 4s7 .8 7 2.5S16 9 12 9 5 8.2 5 6.5Zm0 0v11C5 19.2 8 20 12 20s7-.8 7-2.5v-11M5 12c0 1.7 3 2.5 7 2.5s7-.8 7-2.5",
};
/** 곳마다의 그림을 얹은 점토 조각. 돌과 왼쪽 목록이 같은 것을 쓴다. */
const puck = (kind) => h("span", { class: "puck", "aria-hidden": "true" }, h("svg:svg", { viewBox: "0 0 24 24" }, h("svg:path", { d: ICONS[kind] ?? DEFAULT_ICON })));
const SAMPLES = 120;
const SLOWEST_GAP_SEC = 4;
const MIN_ERROR_SHARE = 0.12;
/** 물길 바닥의 폭. 테두리(rim)가 바닥(bed)의 양옆으로 조금 나온다. */
const BED = { rim: 20, bed: 18 };
/** 점토로 만든 물길의 옆면 높이. stage.css의 .beds .side와 같다. */
const BED_SIDE = 4;
/** 돌의 옆면 높이. stage.css의 box-shadow와 같다. */
const STONE_SIDE = 6;
/** 글자는 물길의 테두리와 옆면 밖으로 조금 더 떨어진다. */
const LABEL = { height: 16, away: 8 + BED.rim / 2 + BED_SIDE + 1, clear: BED.rim / 2 + BED_SIDE + 1 };

/** 물길에서 상자까지의 가장 가까운 거리 */
function clearance([x, y], halfWidth, routes) {
  let least = Infinity;
  for (const { points } of routes) for (const [px, py] of points) {
    least = Math.min(least, Math.hypot(Math.max(0, Math.abs(px - x) - halfWidth), Math.max(0, Math.abs(py - y) - LABEL.height / 2)));
  }
  return least;
}

/** 요청 수 글자의 자리. 제 물길 가까이에서 어느 물길, 돌, 영역의 테두리와도 닿지 않는 곳을 고른다. */
function labelSpot(route, textWidth, routes, blocks, edges, bounds) {
  const half = textWidth / 2;
  const hits = (x, y, [left, top, right, bottom]) => x + half > left && x - half < right && y + 8 > top && y - 8 < bottom;
  const options = Array.from({ length: 29 }, (_, i) => 0.15 + i * 0.025).flatMap((at) => {
    const [x, y] = route.points[Math.round(at * SAMPLES)];
    const rows = [0, 6, 12, 18, 26].flatMap((more) => [[x, y - LABEL.away - more, more / 4], [x, y + LABEL.away + more, 3 + more / 4]]);
    const sides = [0, 8].flatMap((more) => [[x + half + LABEL.clear + 1 + more, y, 3 + more / 4], [x - half - LABEL.clear - 1 - more, y, 3 + more / 4]]);
    return [...rows, ...sides].map(([cx, cy, cost]) => ({ x: cx, y: cy, cost: cost + Math.abs(at - 0.5) * 16 }));
  });
  const scored = options.map((one) => {
    const outside = one.x - half < 0 || one.x + half > bounds.width || one.y < 8 || one.y > bounds.height - 8;
    const blocked = blocks.filter((block) => hits(one.x, one.y, block)).length;
    const torn = edges.filter(([left, top, width, height]) => hits(one.x, one.y, [left - 7, top - 5, left + width + 7, top + height + 5]) && !(one.x - half > left + 4 && one.x + half < left + width - 4 && one.y - 8 > top + 2 && one.y + 8 < top + height - 2)).length;
    return { ...one, cost: one.cost + (outside ? 800 : 0) + blocked * 500 + torn * 40 };
  }).sort((a, b) => a.cost - b.cost);
  // 물길까지의 거리는 재는 데 오래 걸린다. 싼 값이 이미 가장 나은 자리를 넘으면 재지 않는다.
  let best = { cost: Infinity };
  for (const one of scored) {
    if (one.cost >= best.cost) break;
    const cost = one.cost + Math.max(0, LABEL.clear - clearance([one.x, one.y], half, routes)) * 25;
    if (cost < best.cost) best = { ...one, cost };
  }
  return best;
}

/** 요청 수를 점 사이의 시간으로 바꾼다. 로그 눈금이라 급증해도 화면이 넘치지 않는다. */
function gapSeconds(perMinute) {
  if (!perMinute) return null;
  return Math.min(SLOWEST_GAP_SEC, 2.4 / Math.log2(1 + perMinute / 2.5));
}

/** 돌에 표시를 다는 상태 */
const isLoud = (state) => state.health !== "ok" && !(state.confidence === "confirmed" && isPlain(state));

class Stage {
  #frame; #canvas; #context; #routes = []; #running = false; #last = 0; #stoneLayer; #routeLayer; #colors = {}; #seed = 7; #plan; #shown = null; #size = "";

  constructor(onPick) {
    this.onPick = onPick;
    this.#canvas = h("canvas", { "aria-hidden": "true" });
    this.#routeLayer = h("svg:svg", { class: "routes", "aria-hidden": "true" });
    this.#stoneLayer = h("div", {});
    this.element = h("div", { class: "stage" }, this.#routeLayer, this.#canvas, this.#stoneLayer);
    this.#frame = h("div", { class: "stage-frame" }, this.element);
    this.#context = this.#canvas.getContext("2d");
    new ResizeObserver(() => requestAnimationFrame(() => this.#resized())).observe(this.#frame);
    document.addEventListener("visibilitychange", () => (document.hidden ? this.stop() : this.start()));
  }

  get frame() { return this.#frame; }

  #resized() {
    const size = `${this.#frame.clientWidth}x${this.#frame.clientHeight}`;
    if (this.#shown && size !== this.#size && this.#frame.clientWidth) this.draw(...this.#shown);
  }

  #fit() {
    const { width, height, compact } = this.#plan;
    this.#size = `${this.#frame.clientWidth}x${this.#frame.clientHeight}`;
    Object.assign(this.element.style, { width: `${width}px`, height: `${height}px` });
    this.element.toggleAttribute("data-compact", compact);
    // 다 보일 때는 자르지 않는다. 돌의 그림자가 틀 밖으로 조금 번진다.
    this.#frame.toggleAttribute("data-scrolls", width > this.#frame.clientWidth || height > this.#frame.clientHeight);
    this.#canvas.width = Math.round(width * devicePixelRatio);
    this.#canvas.height = Math.round(height * devicePixelRatio);
    this.#context.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  }

  draw(topology, expected) {
    this.#shown = [topology, expected];
    const kind = Object.fromEntries(topology.nodes.map((node) => [node.id, node.kind]));
    nodeKinds = kind;
    this.#plan = placeStones(this.#frame.clientWidth, this.#frame.clientHeight, topology.nodes);
    this.#fit();
    const nodes = topology.nodes.filter((node) => node.presence !== "absent");
    const present = new Set(nodes.map((node) => node.id));
    const focused = this.element.contains(document.activeElement) ? document.activeElement.dataset.node : null;
    const states = Object.fromEntries(expected.states.map((state) => [state.target, state]));
    this.#drawZones(topology.groups.filter((group) => this.#plan.zones[group.provider]));
    const flows = Object.fromEntries(expected.flows.map((flow) => [flow.edge, flow]));
    this.#setRoutes(topology.edges.filter((edge) => present.has(edge.from) && present.has(edge.to)).map((edge) => ({ edge, flow: flows[edge.id], d: pathBetween(this.#plan, kind[edge.from], kind[edge.to]) })), (id) => states[id].health !== "unknown");
    this.#stoneLayer.replaceChildren(...nodes.map((node) => this.#stone(node, states[node.id])), ...this.#volumes(nodes, nodes.filter((node) => isLoud(states[node.id]))));
    if (focused) this.#stoneLayer.querySelector(`[data-node="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
    const style = getComputedStyle(document.documentElement);
    this.#colors = { water: style.getPropertyValue("--water"), critical: style.getPropertyValue("--critical") };
    if (isStill()) { this.stop(); this.#drawStill(); } else this.start();
  }

  #drawZones(groups) {
    const { zones, names } = this.#plan;
    this.element.querySelectorAll(":scope > .zone, :scope > .zone-name").forEach((old) => old.remove());
    this.element.prepend(...groups.flatMap(({ id, provider }) => {
      const [left, top, width, height] = zones[provider];
      return [h("div", { class: "zone", style: `left:${left}px;top:${top}px;width:${width}px;height:${height}px` }), h("span", { class: "zone-name", style: `left:${names[provider][0]}px;top:${names[provider][1]}px` }, nodeName(id))];
    }));
  }

  #stone(node, state) {
    const { places, sw, sh } = this.#plan;
    const [x, y] = places[node.kind];
    const loud = isLoud(state);
    // 판단하지 않은 곳은 정상이라고 읽지 않는다.
    const status = loud ? word(`health.${state.health}`) : state.verdict === "clear" ? word("health.ok") : null;
    const label = `${[nodeName(node.id), status].filter(Boolean).join(", ")}. ${say(state.summary)}`;
    return h("button", { class: "stone", type: "button", "data-node": node.id, "data-health": loud ? state.health : "ok", style: `left:${x}px;top:${y}px;width:${sw}px;height:${sh}px`, "aria-label": label, onclick: () => this.onPick?.(node.id) },
      puck(node.kind), h("span", { class: "stone-text" }, h("b", {}, nodeName(node.id)), h("span", { class: "role" }, word(`node_role.${node.kind}`))), loud ? mark(state.health) : null, !loud && state.findingIds.some((id) => !putAway.has(id)) ? h("span", { class: "todo" }) : null);
  }

  #setRoutes(routes, isSolid) {
    const before = Object.fromEntries(this.#routes.map((route) => [route.edge.id, route]));
    const paths = routes.map(({ edge, flow, d }) => h("svg:path", { d, class: ["route", edge.evidence === "assumed" && "assumed", flow.failing && "bad"].filter(Boolean).join(" ") }));
    // 바닥은 돌 밑으로 둥글게 밀어 넣는다. 속이 비치는 돌의 끝은 뺀다.
    const caps = paths.flatMap((path, i) => [[routes[i].edge.from, 0], [routes[i].edge.to, path.getTotalLength()]].filter(([id]) => isSolid(id)).map(([, at]) => path.getPointAtLength(at)));
    // 옆면을 모두 깔고 윗면을 얹어야 길이 모이는 곳이 한 덩어리로 보인다.
    const beds = [["side", BED.rim], ["rim", BED.rim], ["bed", BED.bed]].map(([part, wide]) => h("svg:g", { class: part, "stroke-width": wide }, routes.map(({ d }) => h("svg:path", { d })), caps.map(({ x, y }) => h("svg:circle", { cx: x, cy: y, r: wide / 2 }))));
    this.#routeLayer.replaceChildren(h("svg:g", { class: "beds" }, beds), ...paths);
    this.#routes = routes.map((route, i) => {
      const length = paths[i].getTotalLength();
      const points = Array.from({ length: SAMPLES + 1 }, (_, n) => { const { x, y } = paths[i].getPointAtLength((length * n) / SAMPLES); return [x, y]; });
      const travel = (route.flow.slow ? 3.4 : 1) * (0.7 + length / 210) * (1 + 0.4 * Math.log10(1 + (route.flow.latencyMs ?? 80) / 100));
      return { ...route, length, points, travel, gap: gapSeconds(route.flow.perMinute), drops: before[route.edge.id]?.drops ?? [], wait: before[route.edge.id]?.wait ?? this.#random() * 0.6 };
    });
  }

  #volumes(nodes, marked) {
    const { places, sw, sh, zones, names, width, height } = this.#plan;
    this.#context.font = getComputedStyle(document.documentElement).getPropertyValue("--font-small").replace(/\/\S+/, " ") + getComputedStyle(document.body).fontFamily;
    const stones = nodes.map((node) => places[node.kind]).map(([x, y]) => [x - sw / 2 - 6, y - sh / 2 - 5, x + sw / 2 + 6, y + sh / 2 + STONE_SIDE + 5]);
    const titles = Object.values(names).map(([x, y]) => [x - 4, y - 2, x + 70, y + 22]);
    // 돌의 오른쪽 위에 걸친 표시. stage.css의 .stone .mark와 같은 자리다.
    const marks = marked.map((node) => places[node.kind]).map(([x, y]) => [x + sw / 2 - 19, y - sh / 2 - 7, x + sw / 2 + 6, y - sh / 2 + 18]);
    const blocks = [...stones, ...marks, ...titles];
    return this.#routes.filter(({ edge }) => !edge.to.startsWith("database")).map((route) => {
      const { flow } = route;
      const text = flow.perMinute === null ? word("ui.unknown_volume") : word("ui.per_minute", { count: { type: "count", value: flow.perMinute } });
      const wide = this.#context.measureText(text).width + 4;
      const { x, y } = labelSpot(route, wide, this.#routes, blocks, Object.values(zones), { width, height });
      blocks.push([x - wide / 2 - 4, y - 10, x + wide / 2 + 4, y + 10]);
      return h("span", { class: `volume${flow.failing ? " bad" : ""}`, style: `left:${x}px;top:${y}px`, "aria-hidden": "true" }, text);
    });
  }

  #random() { this.#seed = (this.#seed * 16807) % 2147483647; return this.#seed / 2147483647; }

  start() {
    if (this.#running || isStill() || document.hidden) return;
    this.#running = true;
    this.#last = performance.now();
    requestAnimationFrame((now) => this.#tick(now));
  }

  stop() { this.#running = false; }

  #tick(now) {
    if (!this.#running) return;
    const passed = Math.min(0.1, (now - this.#last) / 1000);
    this.#last = now;
    this.#context.clearRect(0, 0, this.#plan.width, this.#plan.height);
    this.#routes.forEach((route) => this.#advance(route, passed));
    this.#pulse(now);
    requestAnimationFrame((next) => this.#tick(next));
  }

  #advance(route, passed) {
    route.wait -= passed;
    if (route.gap && route.wait <= 0) {
      const share = route.flow.failing ? Math.max(MIN_ERROR_SHARE, route.flow.errorRatio) : 0;
      route.drops.push({ at: 0, failed: this.#random() < share });
      route.wait = route.gap * (0.6 + this.#random() * 0.8);
    }
    route.drops = route.drops.map((drop) => ({ ...drop, at: drop.at + passed / route.travel })).filter((drop) => drop.at < 1);
    route.drops.forEach((drop) => this.#drop(route, drop));
  }

  #drop(route, { at, failed }) {
    const [x, y] = route.points[Math.round(at * SAMPLES)];
    const context = this.#context;
    context.globalAlpha = Math.min(1, at * 8, (1 - at) * 8);
    context.fillStyle = failed ? this.#colors.critical : this.#colors.water;
    context.beginPath();
    if (failed) { context.moveTo(x, y - 7); context.lineTo(x + 7, y); context.lineTo(x, y + 7); context.lineTo(x - 7, y); context.closePath(); }
    else context.arc(x, y, 4.2, 0, Math.PI * 2);
    context.fill();
    context.globalAlpha = 1;
  }

  /** 앱이 1분마다 사이트를 확인하는 신호. 사용자의 요청과 다르게 속이 빈 고리로 그린다. */
  #pulse(now) {
    const route = this.#routes.find(({ edge }) => edge.from === "client" && edge.to.startsWith("site"));
    const phase = (now % 9000) / 1600;
    if (!route || phase > 1) return;
    const [x, y] = route.points[Math.round(phase * SAMPLES)];
    this.#context.strokeStyle = this.#colors.water;
    this.#context.lineWidth = 2;
    this.#context.beginPath();
    this.#context.arc(x, y, 7, 0, Math.PI * 2);
    this.#context.stroke();
  }

  /** 움직임을 줄였을 때: 점을 선 위에 고르게 세워 둔다. */
  #drawStill() {
    this.#context.clearRect(0, 0, this.#plan.width, this.#plan.height);
    for (const route of this.#routes) {
      if (!route.gap) continue;
      const amount = Math.max(1, Math.min(9, Math.round(2.4 / route.gap)));
      const failed = route.flow.failing ? Math.max(1, Math.round(amount * route.flow.errorRatio)) : 0;
      for (let i = 0; i < amount; i += 1) this.#drop(route, { at: (i + 0.8) / (amount + 0.6), failed: i < failed });
    }
  }
}

/** 그림 읽는 법. 홈에서는 단추를 누르면 열린다. */
function legend() {
  const sample = (...shapes) => h("svg:svg", { viewBox: "0 0 34 12", "aria-hidden": "true" }, shapes);
  const dot = (x) => h("svg:circle", { cx: x, cy: 6, r: 3.6, fill: "var(--water)" });
  const item = (picture, key) => h("li", {}, picture, h("span", {}, word(key)));
  return h("ul", { class: "legend" },
    item(sample(dot(5), dot(14), dot(23)), "ui.legend_volume"), item(sample(h("svg:path", { d: "M3 6h12", stroke: "var(--water)", "stroke-width": 1.8, "stroke-linecap": "round" }), dot(21)), "ui.legend_speed"),
    item(sample(h("svg:path", { d: "M17 0 23 6 17 12 11 6Z", fill: "var(--critical)" })), "ui.legend_error"),
    item(sample(h("svg:circle", { cx: 17, cy: 6, r: 4.6, fill: "none", stroke: "var(--water)", "stroke-width": 1.8 })), "ui.legend_probe"),
    item(sample(h("svg:path", { d: "M2 6h30", stroke: "var(--ink-soft)", "stroke-width": 2, "stroke-dasharray": "2 6", "stroke-linecap": "round" })), "ui.legend_assumed"));
}
