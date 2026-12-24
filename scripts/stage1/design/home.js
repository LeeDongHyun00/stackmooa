// 홈 화면 시안. 데모 시나리오의 expected를 시간에 맞춰 그린다.

const player = { id: DATA.demos.some((demo) => demo.id === query.get("scenario")) ? query.get("scenario") : "deploy-regression", at: Number(query.get("t") ?? 0), playing: query.get("hold") !== "1", step: -1 };
const demo = () => DATA.demos.find((one) => one.id === player.id);
const stepIndex = () => demo().steps.findLastIndex((step) => step.atMs <= player.at);

const live = h("p", { class: "hidden-text", role: "status" });
const field = h("div", { class: "field" });
const lead = h("section", { class: "lead" });
const flowTools = h("div", { class: "flow-tools" });
const boardTitle = h("h2", {});
const boardHint = h("p", {});
const today = h("section", { class: "today", "aria-labelledby": "today-title" });
const app = h("div", { class: "app" });
const drawer = h("aside", { class: "drawer", hidden: true, tabindex: "-1" });
const badge = h("span", { class: "badge" });
const connect = h("button", { class: "button", type: "button" });
const service = h("span", { class: "service" });
const checked = h("span", { class: "small soft" });
/** 감시 상태(H-4). 시안에서는 값을 고정한다 */
const DEMO_CHECKED_SEC = 10;
const stage = new Stage((node) => openNode(node));
/** 열려 있는 설명. "legend", "table" 또는 null */
let shownPop = null;
/** 사용자가 펼친 카드. null이면 가장 급한 카드가 펼쳐진다. */
let openId = null;
let opener = null;

// ── 그리기 ────────────────────────────────────────────────

/** 새 상태의 색이 문제가 난 돌에서부터 번진다. */
function flood(tone, target) {
  const from = field.dataset.tone;
  field.querySelectorAll(".flood").forEach((old) => old.remove());
  field.dataset.tone = tone;
  if (from === tone || !from || isStill()) return;
  const stone = target && stage.element.querySelector(`[data-node="${CSS.escape(target)}"]`);
  const box = field.getBoundingClientRect();
  const spot = (stone ?? lead).getBoundingClientRect();
  const [x, y] = [spot.left + spot.width / 2 - box.left, spot.top + spot.height / 2 - box.top];
  const waves = [from, tone].map((name) => h("div", { class: "flood", style: `background:var(--field-${name})` }));
  field.prepend(...waves);
  const motion = waves[1].animate([{ clipPath: `circle(0px at ${x}px ${y}px)` }, { clipPath: `circle(${Math.hypot(box.width, box.height)}px at ${x}px ${y}px)` }], { duration: 900, easing: "cubic-bezier(.45, .05, .25, 1)" });
  motion.onfinish = () => waves.forEach((wave) => wave.remove());
}

function flowTable(topology, flows) {
  const korean = view.locale === "ko";
  const heads = korean ? ["어디에서", "어디로", "요청 수", "실패", "응답 시간"] : ["From", "To", "Requests", "Failed", "Response time"];
  const rows = topology.edges.map((edge) => {
    const flow = flows.find((one) => one.edge === edge.id);
    const volume = flow.perMinute === null ? word("ui.unknown_volume") : word("ui.per_minute", { count: { type: "count", value: flow.perMinute } });
    return [nodeName(edge.from), nodeName(edge.to), volume + (flow.basis === "estimated" ? ` (${word("ui.estimated")})` : ""), flow.errorRatio === null ? "–" : show({ type: "percent", value: flow.errorRatio }), flow.latencyMs === null ? "–" : show({ type: "ms", value: flow.latencyMs })];
  });
  return h("table", { class: "flow-table" }, h("thead", {}, h("tr", {}, heads.map((head) => h("th", { scope: "col" }, head)))), h("tbody", {}, rows.map((row) => h("tr", {}, row.map((cell) => h("td", {}, cell))))));
}

/** 끝난 줄은 나아졌다고 말할 수 있을 때만 정상 표시를 붙인다. */
function entryMark({ kind, severity, message }) {
  if (kind !== "finding.resolved") return severity;
  return message.key === "event.finding.closed" ? "none" : "ok";
}

const timeline = (entries) => entries.map((entry) => ({ at: entry.at, mark: entryMark(entry), text: say(entry.message) }));

// ── 왼쪽 기둥 ───────────────────────────────────────────────

/** 미리 챙길 일의 수는 접어 둔 것을 빼고 다시 센다. */
function withoutPutAway(top, open) {
  const { key, params } = top.detail ?? {};
  const count = open.filter((finding) => finding.nature === "preventive" && finding.severity !== "critical").length;
  if (key?.endsWith("_todo")) return { ...top, detail: count ? { key, params: { ...params, count: { type: "count", value: count } } } : { key: key.replace(/_todo$/, ""), params } };
  if (key !== "headline.todo") return top;
  return { ...top, detail: count ? { key: "headline.todo", params: { count: { type: "count", value: count } } } : null };
}

/** 걸린 문제를 모두 접어 둔 돌에서는 작은 표시를 뺀다. 실패가 보이는 돌은 그대로 둔다. */
function calmed(states, findings) {
  const isLeft = (id) => findings.some((finding) => finding.id === id && finding.status === "open" && !putAway.has(id));
  return states.map((state) => (state.health === "info" && !FAILING_SUMMARIES.includes(state.summary.key) && !state.findingIds.some(isLeft) ? { ...state, health: "ok" } : state));
}

/** 문장이 가리키는 문제가 맨 앞이고, 지금 생긴 일과 위험이 미리 챙길 일보다 앞선다. */
function inOrder(findings, leadId) {
  const rank = (finding) => (finding.id === leadId ? 0 : finding.nature === "incident" || finding.severity === "critical" ? 1 : 2);
  return findings.filter((finding) => finding.status === "open").toSorted((a, b) => rank(a) - rank(b));
}

function openCard(id) {
  openId = id;
  drawLead();
  (id ? document.getElementById(`finding-${id}`) : lead.querySelector(".folded button, .shelf summary"))?.focus({ preventScroll: true });
}

function sentence({ message, detail, tone }, hasFindings) {
  const note = detail ? say(detail) : tone === "calm" && !hasFindings ? word("ui.nothing_to_do") : null;
  return h("div", { class: "say" }, h("h1", { class: "headline display", "data-size": tone === "calm" ? null : "sentence" }, say(message)), note ? h("p", { class: "headline-detail" }, note) : null);
}

function drawLead() {
  const current = demo();
  const { expected, asOf } = current.steps[player.step];
  const { findings } = expected;
  const states = calmed(expected.states, findings);
  const leadId = expected.headline.link?.kind === "finding" ? expected.headline.link.id : null;
  const all = inOrder(findings, leadId);
  const [open, away] = [all.filter((finding) => !putAway.has(finding.id)), all.filter((finding) => putAway.has(finding.id))];
  const top = withoutPutAway(expected.headline, open);
  const shown = open.find((finding) => finding.id === openId) ?? open.find((finding) => finding.id === leadId);
  const source = { minutes: current.minutes, events: current.events, asOf };
  const cards = open.map((finding) => {
    const isHeadline = finding.id === leadId;
    if (finding !== shown) return foldedCard(finding, () => openCard(finding.id), { isHeadline, level: 2 });
    return findingCard(finding, drawLead, { isHeadline, level: 2, chart: minuteChart(finding, source), onCollapse: leadId ? null : () => openCard(null), onPutAway: () => { putAway.add(finding.id); render(); openCard(null); } });
  });
  // 앱이 꺼져 있던 시간은 카드가 말해 주지 않으므로 카드가 문장을 겸할 때도 따로 적는다.
  const gap = leadId && top.detail?.key === "headline.off_gap" ? h("p", { class: "note" }, say(top.detail)) : null;
  const resolved = findings.filter((finding) => finding.status === "resolved").map((finding) => findingCard(finding, undefined, { level: 2 }));
  lead.replaceChildren(...[leadId ? null : sentence(top, findings.length > away.length), ...cards, gap, ...resolved, away.length ? shelf(away, render) : null, shown ? null : partList(states, current.trends, asOf, openNode)].filter(Boolean));
  fitLead();
}

const LEAST_PARTS = 3;
let fontsLoaded = 0;
let fitted = { key: "", crosses: false };

/**
 * 왼쪽 기둥을 높이에 맞춘다. 물가를 넘을지는 상태나 창 크기가 바뀔 때만 정한다. 카드를 여닫을 때마다 바뀌면 화면이 흔들린다.
 */
function fitLead() {
  const overflows = () => lead.scrollHeight > lead.clientHeight + 1;
  const key = [player.id, player.step, view.locale, innerWidth, innerHeight, fontsLoaded].join();
  const card = lead.querySelector("article.finding[data-severity]");
  if (fitted.key !== key) {
    app.removeAttribute("data-cross");
    fitted = { key, crosses: card !== null && overflows() };
  }
  app.toggleAttribute("data-cross", fitted.crosses);
  if (overflows()) lead.querySelector(".minutes")?.remove();
  // 다 넣지 못하면 별일 없는 곳부터 뺀다. 흐름도와 표에는 그대로 남는다.
  while (overflows() && lead.querySelector(".parts li")) lead.querySelector(".parts li:last-child").remove();
  if (lead.querySelectorAll(".parts li").length < LEAST_PARTS) lead.querySelector(".parts")?.remove();
  const isAlone = lead.children.length === 1;
  card?.toggleAttribute("data-fill", Boolean(lead.querySelector(".minutes")) && isAlone);
}

// ── 흐름도 위의 단추와 오늘 있었던 일 ──────────────────────────────

function drawFlowTools({ topology }, { flows }) {
  const toggle = (name) => { shownPop = shownPop === name ? null : name; render(); };
  const button = (name, key) => h("button", { class: "text-button", type: "button", "data-focus": name, "aria-expanded": String(shownPop === name), onclick: () => toggle(name) }, word(key));
  const content = { legend, table: () => flowTable(topology, flows) }[shownPop];
  flowTools.replaceChildren(button("legend", "ui.legend"), button("table", "ui.view_table"), ...(content ? [h("div", { class: "pop" }, content())] : []));
}

function drawToday(expected) {
  const entries = timeline(expected.timeline);
  today.replaceChildren(h("h2", { id: "today-title" }, word("ui.timeline")), entries.length ? timelineList(entries) : h("p", { class: "soft" }, word("ui.no_events")));
}

function render() { keepFocus(draw); }

function draw() {
  const current = demo();
  const step = current.steps[player.step];
  const { expected } = step;
  const { headline: top } = expected;
  const cause = expected.findings.find((finding) => finding.id === top.link?.id);
  nodeKinds = Object.fromEntries(current.topology.nodes.map((node) => [node.id, node.kind]));
  badge.textContent = word("ui.demo_badge");
  connect.textContent = word("action.connect");
  service.textContent = word("demo.service");
  checked.textContent = word("ui.last_checked", { duration: { type: "duration", value: DEMO_CHECKED_SEC } });
  flood(top.tone, cause?.targets[0]);
  if (live.textContent !== say(top.message)) live.textContent = say(top.message);
  drawToday(expected);
  drawLead();
  boardTitle.textContent = word("ui.flow_map");
  boardHint.textContent = word("ui.flow_hint");
  drawFlowTools(current, expected);
  stage.draw(current.topology, { ...expected, states: calmed(expected.states, expected.findings) });
  if (!drawer.hidden) openNode(drawer.dataset.node, true);
  caption.textContent = say(step.caption);
}

// ── 노드 카드(H-3) ──────────────────────────────────────────

function trendsFor(id, asOf) {
  return Object.entries(demo().trends[id] ?? {})
    .map(([metric, { unit, points }]) => ({ metric, unit, points: points.filter(([at]) => at <= Date.parse(asOf)).map(([at, value]) => ({ at, value })) }))
    .filter((trend) => trend.points.length > 1);
}

function openNode(id, isRefresh = false) {
  const step = demo().steps[player.step];
  const state = step.expected.states.find((one) => one.target === id);
  if (!isRefresh) opener = document.activeElement;
  drawer.hidden = false;
  drawer.dataset.node = id;
  drawer.setAttribute("aria-label", nodeName(id));
  const shownHealth = isPlain(state) ? "ok" : state.health;
  drawer.replaceChildren(
    h("button", { class: "button plain close", type: "button", "data-focus": "drawer-close", onclick: closeNode }, word("action.close")),
    h("h2", { class: "title" }, nodeName(id)), h("p", { class: "small soft" }, word(`node_hint.${nodeKinds[id]}`)),
    h("p", { class: "status", style: "margin:16px 0" }, mark(shownHealth), say(state.summary)),
    ...(isUnread(state) ? [] : trendsFor(id, step.asOf)).slice(0, 5).map((trend) => trendBlock(trend.metric, trend.points, trend.unit)));
  if (!isRefresh) drawer.focus();
}

function closeNode() {
  const id = drawer.dataset.node;
  drawer.hidden = true;
  (opener?.isConnected ? opener : stage.element.querySelector(`[data-node="${CSS.escape(id)}"]`))?.focus();
}
addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || document.querySelector("dialog[open]")) return;
  if (!drawer.hidden) closeNode();
  else if (shownPop) { shownPop = null; render(); }
});

// ── 재생 ─────────────────────────────────────────────────

const caption = h("span", { class: "caption" });
const picker = h("select", { "aria-label": "시나리오", onchange: () => startDemo(picker.value) });
const play = h("button", { type: "button", onclick: () => { if (player.at >= demo().durationMs) startDemo(player.id); else player.playing = !player.playing; sync(); } });
const scrub = h("input", { class: "scrub", type: "range", min: 0, step: 100, "aria-label": "재생 위치", oninput: () => { player.at = Number(scrub.value); player.playing = false; sync(); } });

function startDemo(id) {
  Object.assign(player, { id, at: 0, playing: true, step: -1 });
  answers.clear();
  putAway.clear();
  drawer.hidden = true;
  delete field.dataset.tone;
  sync();
}

function sync() {
  const next = stepIndex();
  scrub.max = demo().durationMs;
  scrub.value = player.at;
  const label = player.playing ? "멈추기" : player.at >= demo().durationMs ? "다시 보기" : "재생";
  if (play.textContent !== label) play.textContent = label;
  if (next === player.step) return;
  player.step = next;
  openId = null;
  render();
}

let before = performance.now();
setInterval(() => {
  const now = performance.now();
  if (player.playing && !document.hidden) player.at = Math.min(demo().durationMs, player.at + now - before);
  if (player.at >= demo().durationMs) player.playing = false;
  before = now;
  sync();
}, 100);

applyView();
if (query.get("record") === "1") document.documentElement.dataset.record = "";
picker.append(...DATA.demos.map((one) => h("option", { value: one.id, selected: one.id === player.id }, DATA.texts.ko[one.title.key])));
app.append(field, h("header", { class: "appbar" }, wordmark(), service, checked, h("span", { class: "push" }), badge, connect), h("main", { class: "home" }, lead, h("section", { class: "board" }, h("div", { class: "board-head" }, boardTitle, boardHint, flowTools), stage.frame), today), live);
document.body.append(app, drawer, toolbar(picker, play, scrub, caption));
connect.addEventListener("click", () => { location.href = "splash.html"; });
onViewChange(render);
sync();
// 기둥의 높이는 글꼴에 달렸으므로 글꼴을 받은 뒤와 창 크기가 바뀔 때 다시 맞춘다.
document.fonts.addEventListener("loadingdone", () => { fontsLoaded += 1; render(); });
addEventListener("resize", () => keepFocus(drawLead));
if (query.get("node")) openNode(query.get("node"));
