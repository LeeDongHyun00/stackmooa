// 점검 카드(펼친 것, 접힌 것), 질문, AI 미리보기, 추세, 타임라인.

const CONSOLE_COPY = {
  ko: { public: "공개해도 되는 데이터인가요?", list: "목록 보기", hide: "목록 접기", decided: "고칠 것", sent: "데모에서는 밖으로 보내지 않아요", send: "보내기", copied: "복사했어요", preview: "이 글을 보내요", masked: "이메일, IP, 토큰은 보내기 전에 가려요. 로그 원문은 넣지 않았어요.", ask: "왜 이런 일이 생겼고, 무엇부터 확인하면 좋을까요? 내 코드와 설정을 모른다는 점을 감안해 확인 순서로 알려 주세요.", resolved: "정상으로 돌아왔어요", table: "표로 보기", chart: "그래프로 보기", nodata: "값을 읽지 못한 구간은 비워 둬요" },
  en: { public: "Is this data meant to be public?", list: "Show list", hide: "Hide list", decided: "To fix", sent: "Nothing leaves the app in demo mode", send: "Send", copied: "Copied", preview: "This is what will be sent", masked: "Emails, IPs and tokens are masked before sending. Raw logs are not included.", ask: "Why might this be happening, and what should I check first? You cannot see my code or settings, so please give me an order of things to check.", resolved: "Back to normal", table: "View as table", chart: "View as chart", nodata: "Gaps mean the value could not be read" },
};
const copy = (name) => CONSOLE_COPY[view.locale][name];

function aiText(finding) {
  const lines = finding.evidence.map((one) => `- ${say(one.label)}: ${show(one.value)}${one.compare ? ` (${say(one.compare.label)} ${show(one.compare.value)})` : ""}`);
  const subjects = finding.question ? finding.question.subjects.map((one) => `- ${one.label}`) : [];
  return [say(finding.title), say(finding.impact), "", `${word("ui.evidence")}:`, ...lines, ...(subjects.length ? ["", ...subjects] : []), "", copy("ask")].join("\n");
}

function openPreview(finding, canSend) {
  const status = h("p", { class: "note", role: "status" }, canSend ? copy("sent") : "");
  const text = aiText(finding);
  const copyText = async () => {
    try { await navigator.clipboard.writeText(text); status.textContent = copy("copied"); } catch { getSelection().selectAllChildren(dialog.querySelector("pre")); }
  };
  const dialog = h("dialog", { "aria-labelledby": "preview-title", onclose: () => dialog.remove() },
    h("h2", { class: "title", id: "preview-title" }, copy("preview")), h("pre", { tabindex: "0" }, text), h("p", { class: "small soft" }, copy("masked")), h("p", { class: "small soft" }, word("ui.ai_note")),
    h("div", { class: "row", style: "margin-top:16px" }, canSend ? h("button", { class: "button main", disabled: true }, copy("send")) : null,
      h("button", { class: `button${canSend ? "" : " main"}`, onclick: copyText }, word("action.copy_for_ai")), h("button", { class: "button plain", onclick: () => dialog.close() }, word("action.close"))), status);
  document.body.append(dialog);
  dialog.showModal();
}

// ── 접어 두기(A-15) ─────────────────────────────────────────

/** 접어 둔 문제의 ID. 화면 안에서만 기억한다. 앱에서는 finding_fold 명령이 저장한다. */
const putAway = new Set();
const canPutAway = ({ nature, severity, question }) => nature === "preventive" && severity !== "critical" && !question;

/** 접어 둔 일의 목록. 홈의 문장과 개수에서는 빠지고 여기에만 남는다. */
function shelf(findings, redraw) {
  const takeOut = (finding) => { putAway.delete(finding.id); keepFocus(redraw); };
  return h("details", { class: "shelf" }, h("summary", { "data-focus": "shelf" }, word("ui.put_away", { count: { type: "count", value: findings.length } })),
    h("ul", {}, findings.map((finding) => h("li", {}, h("span", {}, say(finding.title)),
      h("button", { class: "text-button", type: "button", "data-focus": `${finding.id}|open`, onclick: () => takeOut(finding) }, word("action.unfold"))))));
}

function helpButtons(finding, first = true) {
  return h("div", { class: "row next" },
    h("button", { class: `button${first ? " main" : ""}`, "data-focus": `${finding.id}|ai`, onclick: () => openPreview(finding, true) }, word("action.ask_ai")),
    h("button", { class: "button", "data-focus": `${finding.id}|copy`, onclick: () => openPreview(finding, false) }, word("action.copy_for_ai")),
    finding.docs.slice(0, 1).map((doc) => h("a", { class: "button link", href: doc.url, target: "_blank", rel: "noreferrer", title: word(doc.labelKey) }, word("action.open_docs"))));
}

function answerButtons(question, answer, onAnswer, focusKey, label) {
  return h("div", { class: "answers", role: "group", "aria-label": label }, ["intended", "not_intended", "unsure"].map((one) => {
    const key = question.prompt.key === "question.public" && one === "intended" ? "answer.public_intended" : `answer.${one}`;
    return h("button", { type: "button", "aria-pressed": String(answer === one), "data-focus": `${focusKey}|${one}`, onclick: () => onAnswer(one) }, word(key));
  }));
}

/** 답은 화면 안에서만 기억한다. 앱에서는 intent_answer 명령이 저장한다. */
const answers = new Map();

const isOfficial = (finding) => finding.source === "SB-3" || finding.source === "PC-10";

function questionBlock(finding, redraw) {
  const { question } = finding;
  const notes = [word("ui.local_only"), ...(isOfficial(finding) ? [word("ui.official_result")] : [])];
  const keep = (keys, answer) => { keys.forEach((key) => (answers.get(key) === answer || answer === null ? answers.delete(key) : answers.set(key, answer))); keepFocus(redraw); };
  const left = question.subjects.filter((one) => answers.get(one.key) !== "intended");
  const folded = question.subjects.filter((one) => answers.get(one.key) === "intended");
  const undo = folded.length ? h("p", { class: "note" }, word("question.answered", { count: { type: "count", value: folded.length } }), " ", h("button", { class: "text-button", type: "button", "data-focus": `${finding.id}|undo`, onclick: () => keep(folded.map((one) => one.key), null) }, word("action.undo"))) : null;
  const heading = left.length ? h("h4", {}, say(question.prompt)) : null;
  if (question.mode === "each") {
    const rows = left.map((one) => h("li", { class: "subject" }, h("code", {}, one.label), answerButtons(question, answers.get(one.key), (answer) => keep([one.key], answer), one.key, `${one.label}. ${say(question.prompt)}`)));
    return h("div", { class: "question" }, heading, h("ul", {}, rows), undo, h("p", { class: "note" }, notes.join(" ")));
  }
  const all = new Set(left.map((one) => answers.get(one.key)));
  const list = h("details", { class: "subjects" }, h("summary", {}, word("action.show_list")), h("ul", {}, left.map((one) => h("li", {}, one.label))));
  return h("div", { class: "question" }, heading, left.length ? answerButtons(question, all.size === 1 ? [...all][0] : null, (answer) => keep(left.map((one) => one.key), answer), finding.id, say(question.prompt)) : null,
    left.length ? list : null, undo, h("p", { class: "note" }, notes.join(" ")));
}

// ── 근거 ─────────────────────────────────────────────────

/** 가장 센 비교 하나는 크게 견주고 나머지는 작게 적는다. 비교할 값이 없으면 모두 같은 크기로 둔다. */
function evidenceList(finding, chart) {
  const top = finding.evidence.find((one) => one.compare);
  const rest = finding.evidence.filter((one) => one !== top);
  return h("div", { class: "proof", role: "group", "aria-label": word("ui.evidence") }, top ? versus(top) : null,
    rest.length ? h("dl", { class: top ? "rest" : "rest alone" }, rest.map((one) => h("div", {}, h("dt", {}, say(one.label)), h("dd", {}, show(one.value))))) : null, chart);
}

function versus({ label, value, compare }) {
  const full = value.type === "percent" ? 1 : Math.max(value.value, compare.value.value, 1);
  const meter = (name, one, isNow) => [h("dt", {}, name), h("dd", {}, h("span", { class: "track", "aria-hidden": "true" }, h("i", { class: isNow ? "now" : null, style: `width:${(one.value / full) * 100}%` })), h("span", {}, show(one)))];
  return h("div", { class: "versus" }, h("p", { "aria-hidden": "true" }, h("span", { class: "small soft" }, say(label)), h("strong", { class: "figure" }, show(value))),
    h("dl", { class: "meters", "aria-label": say(label) }, meter(say(compare.label), compare.value, false), meter(word("ui.now"), value, true)));
}

const MINUTE = 60_000;
/** 문제가 시작되기 조금 전부터 보여 준다. 그래야 무엇이 달라졌는지 보인다. */
const CHART = { least: 24, most: 64, before: 10 };
const LEAST_MINUTES = 8;

/** 1분마다 온 요청과 실패. 카드의 근거에 그 값이 있을 때만 그린다. */
function minuteChart(finding, { minutes, events, asOf }) {
  const failure = finding.evidence.find((one) => ["http.server_errors", "http.timeouts"].includes(one.metric));
  const { target, metric } = failure ?? finding.evidence.find((one) => one.metric === "http.requests" && one.compare) ?? {};
  const end = Date.parse(asOf);
  const long = Math.min(CHART.most, Math.max(CHART.least, (end - Date.parse(finding.startedAt)) / MINUTE + CHART.before));
  const cut = (name) => (minutes[target]?.[name] ?? []).filter(([at]) => at <= end && at > end - long * MINUTE);
  const requests = cut("http.requests");
  if (requests.length < LEAST_MINUTES) return null;
  const failed = new Map(failure ? cut(metric) : []);
  const [first, span] = [requests[0][0] - MINUTE, requests.at(-1)[0] - requests[0][0] + MINUTE];
  const x = (at) => ((at - first) / span) * 400;
  const top = Math.max(...requests.map(([, count]) => count), 1) * 1.05;
  const [slot, space] = [x(first + MINUTE), requests.length > 40 ? 1 : 1.5];
  const bar = (kind, at, from, to) => (to > from ? h("svg:rect", { class: kind, x: x(at - MINUTE) + space, y: 80 - (to / top) * 78, width: slot - 2 * space, height: Math.max(1.5, ((to - from) / top) * 78 - (from ? 1.5 : 0)) }) : null);
  const deploy = events.map((event) => ({ name: event.message.key, at: Date.parse(event.at) })).findLast((event) => event.name === "event.deployment.live" && event.at > first && event.at <= end);
  return h("figure", { class: "minutes" },
    h("figcaption", { class: "small soft" }, word("ui.chart_requests"), failure ? h("span", {}, h("i", {}), word(`metric.${metric}`)) : null),
    h("svg:svg", { viewBox: "0 0 400 80", preserveAspectRatio: "none", "aria-hidden": "true" }, requests.flatMap(([at, count]) => [bar("fail", at, 0, failed.get(at) ?? 0), bar("all", at, failed.get(at) ?? 0, count)]),
      deploy ? h("svg:line", { x1: x(deploy.at), x2: x(deploy.at), y1: 0, y2: 80 }) : null),
    h("p", { class: "small soft" }, h("span", {}, timeText(new Date(first).toISOString())), deploy ? h("b", { style: `left:${x(deploy.at) / 4}%` }, word("ui.deploy")) : null, h("span", {}, timeText(asOf))));
}

// ── 카드 ─────────────────────────────────────────────────

/** 끝난 문제의 한 문장. 정상으로 돌아온 것을 확인하지 못했으면 그렇게 말하지 않는다. */
const closing = (finding) => (finding.recovery ? say(finding.recovery) : word("event.finding.closed", { title: { type: "message", value: finding.title } }));

function resolvedCard(finding, level) {
  return h("article", { class: "finding resolved" }, mark(finding.recovery ? "ok" : "none"), h(`h${level}`, {}, closing(finding)),
    h("span", { class: "small soft" }, `${timeText(finding.startedAt)} – ${timeText(finding.resolvedAt)}`));
}

/**
 * 펼친 카드. 위험도와 때 → 무엇 → 영향 → 근거나 질문 → 다음에 누를 것.
 * isHeadline이면 카드의 제목이 화면의 한 문장을 겸한다(H-1). onCollapse는 카드를 줄이고, onPutAway는 접어 둔다(A-15).
 */
function findingCard(finding, redraw = () => {}, { isHeadline = false, level = 3, chart = null, onCollapse = null, onPutAway = null } = {}) {
  if (finding.status === "resolved") return resolvedCard(finding, level);
  const needsHelp = !finding.question || finding.question.subjects.some((one) => ["not_intended", "unsure"].includes(answers.get(one.key)));
  return h("article", { class: "finding", "data-severity": finding.severity, id: `finding-${finding.id}`, tabindex: "-1", "aria-label": say(finding.title) },
    h("p", { class: "who" }, h("span", { class: "severity" }, mark(finding.severity), word(`severity.${finding.severity}`)), finding.confidence === "suspected" ? h("span", { class: "suspected" }, word("confidence.suspected")) : null,
      finding.nature === "preventive" ? h("span", { class: "soft" }, word("nature.preventive")) : h("time", { class: "soft", datetime: finding.startedAt }, timeText(finding.startedAt)),
      cardControls(finding, onCollapse, onPutAway)),
    h(isHeadline ? "h1" : `h${level}`, { class: isHeadline ? "headline display" : "name" }, say(finding.title)),
    h("p", { class: "impact" }, say(finding.impact)), finding.question ? questionBlock(finding, redraw) : evidenceList(finding, chart),
    isOfficial(finding) && !finding.question ? h("p", { class: "note" }, word("ui.official_result")) : null, helpButtons(finding, needsHelp));
}

/** 카드 오른쪽 위의 단추. 접어 두기(A-15)는 접을 수 있는 문제에만 있다. */
function cardControls(finding, onCollapse, onPutAway) {
  return h("span", { class: "controls" },
    onPutAway && canPutAway(finding) ? h("button", { class: "text-button", type: "button", "data-focus": `${finding.id}|away`, onclick: onPutAway }, word("action.fold")) : null,
    onCollapse ? h("button", { class: "collapse", type: "button", "aria-label": word("action.collapse"), title: word("action.collapse"), "data-focus": `${finding.id}|collapse`, onclick: onCollapse }, chevron(true)) : null);
}

function chevron(isUp = false) {
  return h("svg:svg", { viewBox: "0 0 16 16", "aria-hidden": "true" }, h("svg:path", { d: isUp ? "m4 10 4-4 4 4" : "m4 6 4 4 4-4", fill: "none", stroke: "currentColor", "stroke-width": 1.8, "stroke-linecap": "round", "stroke-linejoin": "round" }));
}

/** 접힌 카드. 누르면 펼쳐지고, 펼쳐져 있던 것은 접힌다. */
function foldedCard(finding, onOpen, { isHeadline = false, level = 3 } = {}) {
  const kind = [word(`severity.${finding.severity}`), finding.nature === "preventive" ? word("nature.preventive") : null].filter(Boolean).join(", ");
  return h("div", { class: "folded", "data-severity": finding.severity }, h(isHeadline ? "h1" : `h${level}`, {}, h("button", { type: "button", "aria-expanded": "false", "data-focus": `${finding.id}|open`, onclick: onOpen },
    mark(finding.severity), h("span", {}, h("span", { class: "hidden-text" }, `${kind}. `), h("span", { class: isHeadline ? "headline" : null }, say(finding.title))),
    finding.confidence === "suspected" ? h("span", { class: "suspected" }, word("confidence.suspected")) : h("span", {}), chevron())));
}

// ── 추세(H-3) ──────────────────────────────────────────────

const PARAM_OF = { ratio: "percent", ms: "ms", bytes: "bytes", days: "days" };

function trendBlock(metric, points, unit) {
  const text = (value) => show({ type: PARAM_OF[unit] ?? "count", value });
  const top = unit === "ratio" ? 1 : Math.max(...points.map((point) => point.value), 1e-9) * 1.1;
  const [first, last] = [points[0].at, points.at(-1).at];
  const x = (at) => ((at - first) / Math.max(1, last - first)) * 300;
  const y = (value) => 62 - (value / top) * 58;
  const path = points.map((point, i) => `${i ? "L" : "M"}${x(point.at).toFixed(1)} ${y(point.value).toFixed(1)}`).join("");
  const cursor = h("svg:line", { class: "cursor", y1: 0, y2: 64, visibility: "hidden" });
  const now = h("strong", {}, text(points.at(-1).value));
  const when = h("span", { class: "small soft" }, word("ui.now"));
  const label = `${word(`metric.${metric}`)}: ${text(points.at(-1).value)}`;
  const move = (event) => {
    const box = event.currentTarget.getBoundingClientRect();
    const at = first + ((event.clientX - box.left) / box.width) * (last - first);
    const near = points.reduce((best, point) => (Math.abs(point.at - at) < Math.abs(best.at - at) ? point : best));
    cursor.setAttribute("x1", x(near.at)); cursor.setAttribute("x2", x(near.at)); cursor.setAttribute("visibility", "visible");
    now.textContent = text(near.value); when.textContent = timeText(new Date(near.at).toISOString());
  };
  const leave = () => { cursor.setAttribute("visibility", "hidden"); now.textContent = text(points.at(-1).value); when.textContent = word("ui.now"); };
  const chart = h("svg:svg", { viewBox: "0 0 300 64", preserveAspectRatio: "none", role: "img", "aria-label": label, onpointermove: move, onpointerleave: leave },
    h("svg:line", { class: "base", x1: 0, x2: 300, y1: 63, y2: 63 }), h("svg:path", { class: "line", d: path }), cursor);
  const recent = points.slice(-6);
  const table = h("details", {}, h("summary", { class: "small soft" }, copy("table")), h("table", { class: "small" }, recent.map((point) => h("tr", {}, h("td", {}, timeText(new Date(point.at).toISOString())), h("td", { style: "text-align:right" }, text(point.value))))));
  return h("section", { class: "trend" }, h("div", { class: "top" }, h("span", {}, word(`metric.${metric}`)), h("span", {}, when, " ", now)), chart, table);
}

// ── 타임라인(H-5) ───────────────────────────────────────────

function timelineList(entries) {
  return h("ol", { class: "timeline" }, entries.map((entry) => h("li", {}, h("p", {}, mark(entry.mark), h("time", { datetime: entry.at }, timeText(entry.at))), h("span", {}, entry.text))));
}

// ── 곳별 지금 상태 ───────────────────────────────────────────

function sparkline(points) {
  const recent = points.slice(-24);
  const top = Math.max(...recent.map(([, value]) => value), 1e-9);
  const spot = ([, value], i) => [3 + (i / (recent.length - 1)) * 90, 25 - (value / top) * 21];
  const [x, y] = spot(recent.at(-1), recent.length - 1);
  return h("svg:svg", { class: "spark", viewBox: "0 0 98 28", "aria-hidden": "true" }, h("svg:path", { d: recent.map((point, i) => `${i ? "L" : "M"}${spot(point, i).map((n) => n.toFixed(1)).join(" ")}`).join("") }), h("svg:circle", { cx: x, cy: y, r: 3 }));
}

/** 정상일 때 왼쪽 기둥을 채우는 목록. 흐름도에 적지 않는 값(최근 1시간, 사용률)을 말한다. */
function partList(states, trends, asOf, onPick) {
  const until = Date.parse(asOf);
  const isLoud = (state) => state.health !== "ok" && !isPlain(state);
  const parts = states.filter((state) => nodeKinds[state.target] && nodeKinds[state.target] !== "client").toSorted((a, b) => isLoud(b) - isLoud(a));
  return h("ul", { class: "parts", "aria-label": word("ui.parts") }, parts.map((state) => {
    const mine = trends[state.target] ?? {};
    const points = ((mine["http.requests"] ?? Object.values(mine)[0])?.points ?? []).filter(([at]) => at <= until);
    return h("li", {}, h("button", { type: "button", "data-health": isLoud(state) ? state.health : "ok", "data-focus": `part|${state.target}`, onclick: () => onPick(state.target) },
      puck(nodeKinds[state.target]), h("span", { class: "part-text" }, h("b", {}, nodeName(state.target)), h("span", { class: "small soft" }, isLoud(state) ? mark(state.health, word(`health.${state.health}`)) : null, say(state.summary))), points.length > 1 && !isUnread(state) ? sparkline(points) : null));
  }));
}
