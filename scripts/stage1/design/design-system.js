// 디자인 시스템 견본. 값은 모두 tokens.json에서 온다.

const page = h("main", { class: "page" });
const COLORS = { ink: "글자", "ink-soft": "덧붙이는 글", surface: "카드, 돌", sheet: "바탕", line: "선", brand: "로고, 주 버튼", water: "흐르는 요청", ok: "정상", info: "정보", warning: "주의", critical: "위험", unknown: "확인 불가" };
const TYPE = [["headline", "정상일 때의 한 문장", "지금은 괜찮아요", "headline"], ["sentence", "카드 없이 길게 말할 때", "새 배포가 연결됐어요", "headline"], ["card-headline", "가장 급한 카드의 제목", "방금 배포한 뒤부터 에러가 늘었어요", "headline"], ["figure", "가장 센 근거 하나", "23%", "headline"], ["title", "카드와 구역의 제목", "테이블이 2개 있어요", "title"], ["number", "나머지 근거 숫자", "1,204", "number"], ["body", "설명", "서버 함수에서 요청이 실패하고 있어요. 배포 전에는 드물던 일이에요.", null], ["label", "버튼, 돌", "AI에게 물어보기", null], ["small", "시각, 요청 수", "최근 1시간 요청 1,204건", null], ["code", "테이블과 함수 이름", "public.order_memos 10lI", null]];
const RADII = [["card", "펼친 카드"], ["card-folded", "접힌 카드"], ["control", "버튼"], ["zone", "묶음 영역"], ["stone", "돌"]];
const LEVELS = [["critical", "지금 봐야 해요"], ["warning", "살펴봐야 해요"], ["info", "알아 두면 좋아요"], ["ok", "정상으로 돌아왔어요"], ["unknown", "확인하지 못했어요"]];
const FIELDS = [["calm", "지금은 괜찮아요"], ["change", "달라진 것이 있어요"], ["warning", "살펴봐야 해요"], ["critical", "지금 봐야 해요"], ["unknown", "아직 확인하지 못했어요"]];
const MOVES = [
  ["o가 돌 위에 얹혀 로고가 된다", "1.3초", "앱을 켤 때 한 번. 확인이 끝나면 더 기다리지 않는다", "완성된 로고와 진행 막대"],
  ["로고가 제자리로 간다", "0.76초", "시작 화면에서 홈으로. 같은 것이 이어진다는 뜻", "바로 바뀐다"],
  ["색이 번진다", "0.9초", "상태가 바뀔 때. 문제가 난 돌에서 시작한다", "색만 바뀐다"],
  ["요청이 흐른다", "계속", "수, 속도, 실패를 뜻한다. 창을 숨기면 멈춘다", "점을 선 위에 세워 둔다"],
];

function section(title, note, ...content) {
  return h("section", {}, h("h2", {}, title), h("p", { class: "soft" }, note), ...content);
}

function sampleStone(kind, health, left) {
  const icon = h("svg:svg", { class: "icon", viewBox: "0 0 24 24", "aria-hidden": "true" }, h("svg:path", { d: ICONS[kind], fill: "none", stroke: "currentColor", "stroke-width": 1.8, "stroke-linejoin": "round", "stroke-linecap": "round" }));
  return h("div", { class: "stone", "data-health": health, style: `left:${left}px;top:48px` }, icon, h("b", {}, word(`node.${kind}`)), health === "ok" ? null : mark(health, word(`health.${health}`)));
}

function typeSamples(token) {
  return h("dl", { class: "type" }, TYPE.flatMap(([name, use, sample, track]) => {
    const isDisplay = ["headline", "sentence", "card-headline", "figure", "number"].includes(name);
    const feature = isDisplay ? "display" : name === "code" ? "code" : "text";
    return [h("dt", {}, use, h("br"), token(`font-${name}`)), h("dd", { style: `--feature:var(--feature-${feature});font:var(--font-${name}) var(--font-family);${track ? `letter-spacing:var(--tracking-${track})` : ""}` }, sample)];
  }));
}

function colorSections(token) {
  const marks = ["ok", "info", "warning", "critical", "unknown"].map((one) => h("span", { class: "status" }, mark(one), word(`health.${one}`)));
  return [
    section("상태의 색", "넓은 면이 색을 맡고, 뜻은 늘 문장과 표시의 모양이 함께 전한다.", h("div", { class: "fields" }, FIELDS.map(([name, text]) => h("div", { style: `background:var(--field-${name})` }, h("strong", {}, text), h("p", { class: "small soft" }, token(`field-${name}`)))))),
    section("위험도별 카드", "카드의 배경이 위험도를 먼저 말한다. 물든 바탕 위에서도 서로 달라 보이게 밝은 화면과 어두운 화면의 색을 따로 골랐다.", h("div", { class: "levels" }, LEVELS.map(([name, text]) => h("div", { style: `background:var(--card-${name});border-color:var(--edge-${name})` }, h("span", { class: "status" }, mark(name), text), h("p", { class: "small soft" }, token(`card-${name}`)))))),
    section("표시", "동그라미, 세모, 팔각형, 점선 동그라미. 색을 지워도 구분된다.", h("div", { class: "states" }, marks, h("span", { class: "status" }, mark("none"), word("capability.not_applicable")))),
    section("글자색과 선", "본문 글자는 바탕과 4.5:1 이상, 그림은 3:1 이상이다. 빌드할 때 계산해서 못 미치면 멈춘다.", h("ul", { class: "swatches" }, Object.entries(COLORS).map(([name, use]) => h("li", {}, h("i", { style: `background:var(--${name})` }), h("strong", {}, use), h("p", { class: "small soft" }, token(name)))))),
  ];
}

function partSections(token) {
  const stones = [["vercel.site", "ok"], ["vercel.functions", "critical"], ["supabase.data_api", "warning"], ["supabase.auth", "info"], ["supabase.storage", "unknown"]];
  return [
    section("돌", "모서리가 고르지 않은 조약돌 모양이다. 카드의 모서리와 달라서 흐름도의 부품임을 알아본다.", h("div", { class: "stones" }, stones.map(([kind, health], i) => sampleStone(kind, health, 104 + i * 192)))),
    section("글꼴", "Wanted Sans 한 벌을 쓴다(SIL OFL). 앱에는 파일을 넣고, 이 시안은 CDN에서 받으며 없으면 시스템 글꼴로 보인다. 크기는 창 폭 1100px과 1500px에서 바뀐다. 문장 속이 아니면 숫자는 폭을 맞춘다.", typeSamples(token)),
    section("간격", "큰 배치에 쓰는 여덟 단계다. 카드 안쪽은 2px 단위로 다듬는다.", h("div", { class: "spaces" }, Object.entries(DATA.tokens.space).map(([name, size]) => h("div", { class: "small" }, h("i", { style: `width:${size};height:${size}` }), `${name}: ${size}`)))),
    section("모서리", "모든 것에 같은 모서리를 주지 않는다. 펼친 카드, 접힌 카드, 버튼 순으로 작아지고, 고르지 않은 모양은 돌에만 쓴다.", h("div", { class: "radii" }, RADII.map(([name, use]) => h("div", {}, h("i", { style: `border-radius:var(--radius-${name})` }), h("strong", {}, use), h("p", { class: "small soft" }, name === "stone" ? "네 귀가 저마다 다르다" : token(`radius-${name}`)))))),
    section("버튼", "한 카드에 주 버튼은 하나만 둔다. 버튼은 40px, 글자만 있는 단추는 28px보다 낮지 않다.", h("div", { class: "row" }, h("button", { class: "button main", type: "button" }, word("action.ask_ai")), h("button", { class: "button", type: "button" }, word("action.copy_for_ai")), h("button", { class: "button plain", type: "button" }, word("action.fold")), h("button", { class: "button", type: "button", disabled: true }, word("action.connect")))),
    section("움직임", "뜻이 있을 때만 움직인다. 운영체제에서 움직임을 줄이면 오른쪽 칸처럼 보인다.", h("table", { class: "moves" }, h("thead", {}, h("tr", {}, ["무엇", "길이", "언제", "움직임을 줄였을 때"].map((one) => h("th", { scope: "col" }, one)))), h("tbody", {}, MOVES.map((row) => h("tr", {}, row.map((cell) => h("td", {}, cell))))))),
  ];
}

function render() {
  const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();
  page.replaceChildren(h("header", {}, wordmark()), h("h1", { style: "margin-top:24px" }, "돌과 물"),
    h("p", { style: "max-width:68ch;margin-top:12px" }, "모아(Mooa)는 모은다는 뜻이다. 서비스의 부품은 냇물에 놓인 돌, 요청은 그 사이를 흐르는 물로 그린다. 로고는 이름의 둘째 o가 돌처럼 떠올라 옆 글자에 기댄 모양이고, 그 o를 넓은 돌에 얹은 것이 심볼이다. 눈에 띄는 것은 하나만 둔다. 창 위쪽 전체를 물들이는 상태의 색이다."),
    ...colorSections(token), ...partSections(token));
}

applyView();
document.body.append(page, toolbar());
onViewChange(render);
render();
