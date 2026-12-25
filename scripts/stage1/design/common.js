// 시안 화면들이 함께 쓰는 것. 앞에 format.ts와 DATA(문구, 데모)가 붙는다.
// 주소로 상태를 정할 수 있다: ?theme=dark&lang=en&motion=reduce&scenario=deploy-regression&t=17000&hold=1

const query = new URLSearchParams(location.search);
const systemPrefers = (feature) => matchMedia(feature).matches;

const view = {
  theme: query.get("theme") ?? (systemPrefers("(prefers-color-scheme: dark)") ? "dark" : "light"),
  locale: query.get("lang") === "en" ? "en" : "ko",
  motion: query.get("motion") ?? (systemPrefers("(prefers-reduced-motion: reduce)") ? "reduce" : "full"),
};
const listeners = [];
const onViewChange = (work) => listeners.push(work);
const isStill = () => view.motion === "reduce";

function applyView(change = {}) {
  Object.assign(view, change);
  document.documentElement.dataset.theme = view.theme;
  document.documentElement.dataset.motion = view.motion;
  document.documentElement.lang = view.locale;
  listeners.forEach((work) => work());
}

/** 글은 늘 글자로만 넣는다. innerHTML을 쓰지 않는다. */
function h(tag, attributes = {}, ...children) {
  const element = tag.startsWith("svg:") ? document.createElementNS("http://www.w3.org/2000/svg", tag.slice(4)) : document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (value === null || value === undefined || value === false) continue;
    if (name.startsWith("on")) element.addEventListener(name.slice(2), value);
    else element.setAttribute(name, value === true ? "" : value);
  }
  element.append(...children.flat().filter((child) => child !== null && child !== undefined && child !== false));
  return element;
}

/** 다시 그려도 키보드 초점이 남게 한다. 같은 이름(data-focus)의 요소가 없으면 그 요소가 있던 카드로 옮긴다. */
function keepFocus(work) {
  const active = document.activeElement;
  const [key, card] = [active?.closest("[data-focus]")?.dataset.focus, active?.closest("article[id]")?.id];
  work();
  if (active?.isConnected || !(key || card)) return;
  const same = key && document.querySelector(`[data-focus="${CSS.escape(key)}"]`);
  (same || (card && document.getElementById(card)))?.focus({ preventScroll: true });
}

let nodeKinds = {};
function nodeName(id) {
  const kind = nodeKinds[id] ?? `group.${id.split("@")[0]}`;
  return DATA.texts[view.locale][`node.${kind}`];
}
const textContext = () => ({ locale: view.locale, texts: DATA.texts[view.locale], nodeName, timeZone: "Asia/Seoul" });
const say = (message) => formatMessage(message, textContext());
const show = (param) => formatParam(param, textContext());
const word = (key, params) => say({ key, params });
const timeText = (time) => show({ type: "time", value: time });

const FAILING_SUMMARIES = ["summary.failed", "summary.failed_part", "summary.refused", "summary.refused_part", "summary.site_failing", "summary.health_failing"];
/** 요청 수만 적은 정보는 정상으로 그린다. 실패를 적은 글 옆에는 정상 표시를 붙이지 않는다. */
const isPlain = (state) => state.health === "info" && state.summary.key.startsWith("summary.") && !FAILING_SUMMARIES.includes(state.summary.key);

/** 지금 읽지 못하는 곳. 앞서 읽은 값의 선을 그리면 끝점이 지금의 값처럼 보인다. */
const isUnread = (state) => ["summary.unavailable", "summary.place_unknown"].includes(state.summary.key);

// ── 그림 ─────────────────────────────────────────────────

const MARKS = {
  ok: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "m8 12.2 2.8 2.8L16.2 9.4"],
  info: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M12 11v5.5M12 7.6v.2"],
  warning: ["M12 3.2 22 20.5H2Z", "M12 9.5v5M12 17.3v.2"],
  critical: ["M8 2.8h8L21.2 8v8L16 21.2H8L2.8 16V8Z", "M12 7v6.2M12 16.6v.2"],
  unknown: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M9.6 9.4a2.5 2.5 0 1 1 3.4 2.4c-.7.3-1 .8-1 1.6M12 16.7v.2"],
  none: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M8 12h8"],
};

function mark(health, label = null) {
  const [shape, sign] = MARKS[health];
  const hollow = health === "unknown" || health === "none";
  return h("svg:svg", { viewBox: "0 0 24 24", class: `mark mark-${health}`, role: label ? "img" : null, "aria-label": label, "aria-hidden": label ? null : "true" },
    h("svg:path", { d: shape, fill: hollow ? "var(--surface)" : "currentColor", stroke: "currentColor", "stroke-width": hollow ? 2 : 0, "stroke-dasharray": health === "unknown" ? "3 2.4" : null }),
    h("svg:path", { d: sign, fill: "none", stroke: hollow ? "currentColor" : "var(--surface)", "stroke-width": 2.2, "stroke-linecap": "round", "stroke-linejoin": "round" }));
}

/** 심볼 "얹힌 o". 떠오른 o, 받침돌의 순서다. LOGO는 build-logo.ts가 만든 design/logo.js에 있다. */
function symbol(small = false) {
  const { size, paths } = small ? LOGO.small : LOGO.large;
  return h("svg:svg", { viewBox: `0 0 ${size} ${size}`, class: "symbol", "aria-hidden": "true" }, paths.map((d) => h("svg:path", { d, fill: "currentColor" })));
}
/** 글자 로고. 폭이 200px보다 작으면 small을 쓴다. */
function logotype(small = false) {
  const { viewBox, paths } = small ? LOGO.wordSmall : LOGO.word;
  return h("svg:svg", { viewBox, class: "logotype", role: "img", "aria-label": "StackMooa" }, paths.map(({ x, d }) => h("svg:path", { d, transform: `translate(${x} 0)`, fill: "currentColor" })));
}
const wordmark = () => h("span", { class: "wordmark" }, symbol(true), logotype(true));

// ── 시안 도구 ──────────────────────────────────────────────

function toolbar(...extra) {
  const next = { theme: { light: "dark", dark: "light" }, locale: { ko: "en", en: "ko" }, motion: { full: "reduce", reduce: "full" } };
  const label = { theme: { light: "밝은 화면", dark: "어두운 화면" }, locale: { ko: "한국어", en: "English" }, motion: { full: "움직임 켜짐", reduce: "움직임 줄임" } };
  const toggle = (name) => {
    const button = h("button", { type: "button", onclick: () => applyView({ [name]: next[name][view[name]] }) });
    const update = () => { button.textContent = label[name][view[name]]; };
    onViewChange(update);
    update();
    return button;
  };
  return h("div", { class: "tools", role: "group", "aria-label": "시안 도구", lang: "ko" }, h("strong", {}, "시안 도구"), ...extra, toggle("theme"), toggle("locale"), toggle("motion"), h("a", { class: "push", href: "index.html" }, "시안 목록"));
}
