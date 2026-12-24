// 시작 화면: 받침돌이 밀려오고 o가 그 위에 얹혀 로고가 되고 → 색이 번지며 → 로고가 제자리로 가고 → 흐름도가 나타난다.
// 확인이 끝나는 대로 넘어간다. 애니메이션을 보여 주려고 기다리게 하지 않는다.

const CHECKS = {
  ko: ["프로젝트를 찾고 있어요", "Vercel과 Supabase를 잇고 있어요", "요청이 흐르는 길을 그리고 있어요"],
  en: ["Finding your projects", "Connecting Vercel and Supabase", "Drawing how requests flow"],
};
/** 돌마다의 움직임: [시점, 위치, 불투명도]. 단위는 심볼의 96칸이다. 받침돌이 먼저 밀려오고, o가 굴러와 내려앉으며 한쪽으로 기운다. */
const PILE = [
  [[0, "translate(-86px, -8px) rotate(-200deg)", 0], [.24, "translate(-86px, -8px) rotate(-200deg)", 0], [.66, "translate(0, 2.4px) rotate(22deg)", 1], [.84, "translate(0, -.8px) rotate(-5deg)", 1], [1, "none", 1]],
  [[0, "translate(-84px, 3px) rotate(-10deg)", 0], [.36, "none", 1], [.64, "none", 1], [.72, "translate(0, 1.4px)", 1], [.88, "none", 1], [1, "none", 1]],
];
const PILE_MS = 1200;
const ROLL = "cubic-bezier(.3, .05, .2, 1)";
const demo = DATA.demos[0];
const stage = new Stage();
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
let run = 0;

function scene() {
  nodeKinds = Object.fromEntries(demo.topology.nodes.map((node) => [node.id, node.kind]));
  const { headline } = demo.steps[0].expected;
  const logo = wordmark();
  const field = h("div", { class: "field", "data-tone": "calm" }, h("div", { class: "appbar" }, logo, h("span", { class: "service" }, word("demo.service")), h("span", { class: "push" }), h("span", { class: "badge" }, word("ui.demo_badge"))),
    h("h1", { class: "headline" }, say(headline.message)), h("p", { class: "headline-detail" }, word("ui.nothing_to_do")), partList(demo.steps[0].expected.states, demo.trends, demo.steps[0].asOf, () => {}), h("section", { class: "board" }, h("div", { class: "board-head" }, h("h2", {}, word("ui.flow_map")), h("p", {}, word("ui.flow_hint"))), stage.frame), h("div", { class: "legend" }));
  return { field, logo };
}

function curtain() {
  const logo = symbol();
  const bar = h("i", {});
  const doing = h("p", { class: "doing", role: "status" });
  const name = logotype();
  const block = h("div", { class: "gather" }, logo, h("div", { class: "name" }, name), h("div", { class: "progress", "aria-hidden": "true" }, bar), doing);
  return { element: h("div", { class: "splash" }, block), logo, bar, doing, name };
}

/** 시안에서는 확인하는 일 셋을 시간으로 흉내 낸다. */
async function progress(parts, id) {
  for (const [i, text] of CHECKS[view.locale].entries()) {
    if (id !== run) return;
    parts.doing.textContent = text;
    parts.bar.style.transform = `scaleX(${(i + 0.4) / 3})`;
    await wait(560);
    parts.bar.style.transform = `scaleX(${(i + 1) / 3})`;
  }
}

/** 로고가 앱 머리의 자리로 옮겨 간다(공유 요소 전환). */
async function glide(parts, target) {
  const from = parts.logo.getBoundingClientRect();
  const to = target.querySelector(".symbol").getBoundingClientRect();
  const flying = parts.logo.cloneNode(true);
  flying.setAttribute("style", `position:fixed;left:${from.left}px;top:${from.top}px;width:${from.width}px;height:${from.height}px;margin:0;z-index:12;color:var(--brand);transform-origin:0 0`);
  document.body.append(flying);
  target.style.opacity = 0;
  const move = flying.animate([{ transform: "none", color: getComputedStyle(parts.logo).color }, { transform: `translate(${to.left - from.left}px, ${to.top - from.top}px) scale(${to.width / from.width})` }], { duration: 760, easing: ROLL, fill: "forwards" });
  await move.finished;
  target.style.opacity = 1;
  flying.remove();
}

function gather(parts) {
  parts.name.animate([{ transform: "translateY(110%)" }, { transform: "none" }], { duration: 420, delay: 900, easing: ROLL, fill: "backwards" });
  parts.logo.querySelectorAll("path").forEach((pebble, i) => {
    pebble.style.transformBox = "fill-box";
    pebble.style.transformOrigin = "center";
    pebble.animate(PILE[i].map(([offset, transform, opacity]) => ({ offset, transform, opacity, easing: ROLL })), { duration: PILE_MS, fill: "backwards" });
  });
}

function reveal(parts, field) {
  const box = parts.logo.getBoundingClientRect();
  const spot = `${box.left + box.width / 2}px ${box.top + box.height / 2}px`;
  const order = [...field.querySelectorAll(".stone")].toSorted((a, b) => parseFloat(a.style.left) - parseFloat(b.style.left));
  order.forEach((stone, i) => stone.animate([{ opacity: 0, translate: "-26px 0" }, { opacity: 1, translate: "0 0" }], { duration: 460, delay: 380 + i * 70, easing: ROLL, fill: "backwards" }));
  field.style.zIndex = 11;
  field.animate([{ clipPath: `circle(0px at ${spot})` }, { clipPath: `circle(${Math.hypot(innerWidth, innerHeight)}px at ${spot})` }], { duration: 900, easing: ROLL });
}

async function start() {
  run += 1;
  const id = run;
  document.querySelectorAll(".splash, .field, body > .symbol").forEach((old) => old.remove());
  const home = scene();
  const parts = curtain();
  home.field.inert = true; // 막 뒤의 돌에 키보드가 닿지 않게 한다.
  document.body.prepend(home.field, parts.element);
  stage.draw(demo.topology, demo.steps[0].expected);
  if (query.get("still") === "logo") { parts.bar.style.transform = "scaleX(.45)"; parts.doing.textContent = CHECKS[view.locale][1]; return; }
  if (!isStill()) gather(parts);
  await Promise.all([progress(parts, id), isStill() ? null : wait(1500)]);
  if (id !== run) return;
  if (!isStill()) { reveal(parts, home.field); await glide(parts, home.logo); }
  if (id !== run) return;
  parts.element.remove();
  home.field.inert = false;
}

applyView();
document.body.append(toolbar(h("button", { type: "button", onclick: start }, "다시 보기")));
onViewChange(start);
start();
