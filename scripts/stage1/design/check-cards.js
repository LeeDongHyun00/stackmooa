// 점검 카드 시안. 카드의 글과 숫자는 데모 시나리오의 정답(expected)에서 그대로 가져온다.

function found(scenario, rule) {
  const all = DATA.demos.find((demo) => demo.id === scenario).steps.flatMap((step) => step.expected.findings);
  const finding = all.findLast((one) => one.ruleId === rule && one.status === "open");
  if (!finding) throw new Error(`${scenario}에 ${rule} 카드가 없다: ${[...new Set(all.map((one) => one.ruleId))]}`);
  return finding;
}
const page = h("main", { class: "page" });

function example(title, note, ...content) {
  return h("section", { class: "example" }, h("div", {}, h("h2", { class: "title" }, title), h("p", { class: "small" }, note)), h("div", {}, ...content));
}

function coverageTable() {
  const rows = [
    ["OP-1", "ok", word("capability.on"), "1분 전에 읽었어요"],
    ["AP-4", "none", word("capability.not_applicable"), word("reason.no_functions")],
    ["SB-2", "none", word("capability.needs_setup"), word("reason.missing_permission")],
    ["SB-4", "unknown", word("reading.unavailable"), word("reason.quota_exceeded")],
    ["SB-5", "none", word("verdict.insufficient"), word("reason.low_traffic")],
  ];
  return h("table", { class: "coverage" }, h("thead", {}, h("tr", {}, ["감시 항목", "상태", "까닭"].map((one) => h("th", { scope: "col" }, one)))),
    h("tbody", {}, rows.map(([id, health, state, why]) => h("tr", {}, h("td", {}, word(`item.${id}`)), h("td", {}, h("span", { class: "status" }, mark(health), state)), h("td", {}, why)))));
}

function chat(finding) {
  return h("div", { class: "chat" }, h("strong", {}, say(finding.title)), h("p", {}, say(finding.impact)), h("p", {}, h("span", { style: "color:var(--brand);text-decoration:underline" }, "StackMooa에서 보기")));
}

function render() {
  nodeKinds = Object.fromEntries(DATA.demos[0].topology.nodes.map((node) => [node.id, node.kind]));
  const card = (scenario, rule) => {
    const finding = found(scenario, rule);
    const { minutes, events, steps } = DATA.demos.find((demo) => demo.id === scenario);
    const { asOf } = steps.findLast((step) => step.expected.findings.some((one) => one.id === finding.id && one.status === "open"));
    if (putAway.has(finding.id)) return shelf([finding], render);
    return findingCard(finding, render, { chart: minuteChart(finding, { minutes, events, asOf }), onPutAway: () => { putAway.add(finding.id); keepFocus(render); } });
  };
  const folded = (scenario, rule) => foldedCard(found(scenario, rule), () => document.getElementById(`finding-${found(scenario, rule).id}`)?.focus());
  const settled = DATA.demos.find((demo) => demo.id === "deploy-regression").steps.flatMap((step) => step.expected.findings).findLast((one) => one.status === "resolved");
  page.replaceChildren(h("header", {}, wordmark()), h("h1", { style: "margin-top:24px" }, "점검 카드"),
    h("p", {}, "카드는 무슨 일인지, 어떤 영향이 있는지, 무엇을 보고 판단했는지를 차례로 말한다. 고치는 방법은 쓰지 않고 AI와 공식 문서로 잇는다. 모든 자료는 데모 데이터다."),
    example("하나씩 묻는 카드", "PC-10. ERROR 등급은 한 번에 답할 수 없다. 버튼을 눌러 보면 답한 대상이 접히고 되돌릴 수 있다.", card("open-table", "pc-10.open-data")),
    example("한 번에 묻는 카드", "A-13, A-14. WARN은 묶어서 묻는다. 답은 대상마다 기억하므로 새 함수가 생기면 다시 묻는다.", card("open-table", "sb-3.review")),
    example("배포 뒤 에러(의심)", "PC-7. 가장 센 근거 하나를 크게 두고 배포 전과 견준다. 1분 막대는 언제부터 달라졌는지 보여 준다.", card("deploy-regression", "pc-7.deploy-regression")),
    example("의심되는 문제", "PC-5. 단정하지 않는 문장을 쓰고 '의심'을 밝힌다.", card("duplicate-requests", "pc-5.duplicate-requests")),
    example("미리 챙길 일", "PC-15, PC-14, A-15. 지금 벌어진 일이 아니므로 홈의 문장과 흐름도를 물들이지 않는다. 바로 고치기 어려우면 접어 둘 수 있고, 위험으로 오르면 저절로 다시 나온다.", card("pause-risk", "pc-15.pause-risk"), card("pause-risk", "pc-14.no-backup")),
    example("접힌 카드", "펼친 것은 늘 하나다. 나머지는 위험도의 배경과 제목만 남는다. 위험은 접혀도 주의보다 크다. 여기서는 누르면 위의 같은 카드로 간다.", folded("deploy-regression", "pc-7.deploy-regression"), folded("duplicate-requests", "pc-5.duplicate-requests"), folded("open-table", "sb-3.review")),
    settled ? example("정상으로 돌아온 문제", "버튼을 없애고 한 줄로 줄인다.", findingCard(settled)) : null,
    example("문제가 아닌 상태들", "해당 없음, 준비 필요, 확인 불가, 판단 불가는 서로 다른 말이다. 어느 것도 '정상'으로 보이지 않는다.", coverageTable()),
    example("Discord와 Slack 알림", "A-7. 무슨 일, 영향, 앱 링크만 보낸다. 테이블 이름과 로그는 넣지 않는다.", chat(found("deploy-regression", "pc-7.deploy-regression"))));
}

applyView();
document.body.append(page, toolbar());
onViewChange(render);
render();
