import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { Locale } from "../../../docs/stage1/contracts/ipc.ts";
import type { Finding, HomeSnapshot, TargetDetail, TargetState, Trend } from "../../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, detailOf, homeOf, stepOf } from "../../test/home.ts";
import { answer, later, refusal } from "../../test/rust.ts";
import { placeState } from "../state/placeState.ts";
import { NodeDrawer } from "./NodeDrawer.tsx";

const step = stepOf("normal", 0);
const calm = homeOf(step);
const idOf = (kind: string): string => calm.nodes.find((one) => one.kind === kind)!.id;
const FUNCTIONS = idOf("vercel.functions");
const base = detailOf(step, FUNCTIONS)!;

const changed = (change: Partial<TargetState>, target = FUNCTIONS): HomeSnapshot => ({ ...calm, states: calm.states.map((one) => (one.target === target ? { ...one, ...change } : one)) });
const card = (snapshot: HomeSnapshot, target: string, locale: Locale = "ko") => (
  <SpeechContext value={withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes])}><NodeDrawer serviceId="demo" target={target} snapshot={snapshot} onClose={() => undefined} /></SpeechContext>
);
/** 자세한 값의 답까지 받은 카드 */
async function open(detail: Partial<TargetDetail> = {}, snapshot = calm, target = FUNCTIONS): Promise<HTMLElement> {
  answer({ target_detail: () => ({ ...base, ...detail }) });
  const { container } = render(card(snapshot, target));
  await waitFor(() => expect(screen.queryByText("자세한 값을 읽고 있어요")).toBeNull());
  return container;
}
const now = (container: HTMLElement): HTMLElement => container.querySelector(".node-now")!;
const trend = (change: Partial<Trend> = {}): Trend => ({
  metric: "http.requests", label: { key: "metric.http.requests" }, current: { type: "count", value: 706 }, windowSec: 3600, usual: null,
  start: "2026-12-15T05:56:00Z", stepSec: 60, values: [3, 0, 5, 4], perDay: null, quality: "measured", ...change,
});
const problem = (change: Partial<Finding> = {}): Finding => ({ ...homeOf(stepOf("deploy-regression", 3)).findings[0]!, targets: [FUNCTIONS], ...change });

test("무엇을 하는 곳인지와 지금 상태를 값보다 먼저 말한다", () => {
  answer({ target_detail: () => later<TargetDetail>().promise });
  const { container } = render(card(calm, FUNCTIONS));
  expect(now(container).textContent).toContain("화면 뒤에서 일을 처리하는 코드예요.");
  expect(now(container).textContent).toContain("정상");
  expect(now(container).querySelector(".mark-ok")).not.toBeNull();
  expect(screen.getByRole("status").textContent).toBe("자세한 값을 읽고 있어요");
});

test.each([
  [{ health: "critical" }, "critical"],
  [{ health: "unknown", verdict: "unavailable", reason: "timeout" }, "unknown"],
  [{ health: "unknown", verdict: "insufficient", reason: "low_traffic" }, "undecided"],
  [{ health: "ok", verdict: "not_applicable", reason: "no_rule" }, "none"],
] as [Partial<TargetState>, string][])("%o인 곳은 정상처럼 보이지 않는다", async (change, tone) => {
  const container = await open({}, changed(change));
  expect(now(container).dataset.tone).toBe(tone);
  expect(now(container).querySelector(".mark-ok")).toBeNull();
});

test("판단하지 못한 까닭을 말하고, 같은 말을 두 번 하지 않는다", async () => {
  expect(now(await open({}, changed({ health: "unknown", verdict: "unavailable", reason: "timeout" }))).textContent).toContain("답이 오지 않았어요");
  const twice = now(await open({}, changed({ verdict: "not_applicable", reason: "no_rule" }))).textContent!;
  expect(twice.split(speechFor("ko").t("reason.no_rule"))).toHaveLength(2);
});

test("상태를 받지 못한 곳은 확인하지 못했다고 말한다", async () => {
  const container = await open({}, { ...calm, states: [] });
  expect(now(container).textContent).toContain("확인 불가");
  expect(now(container).querySelector(".mark-unknown")).not.toBeNull();
});

test("사용자에게는 상태도 걸린 일도 붙이지 않는다", async () => {
  const one = problem({ id: "one", targets: [idOf("client")] });
  const container = await open({}, { ...changed({ health: "warning", findingIds: ["one"] }, idOf("client")), findings: [one] }, idOf("client"));
  expect(container.querySelector(".mark")).toBeNull();
  expect(now(container).dataset.tone).toBe("none");
  expect(container.querySelector(".node-problems")).toBeNull();
});

test("늦은 답에 다른 상태가 담겨 있어도 돌과 같은 상태를 말한다", async () => {
  const container = await open({ state: { ...base.state, health: "critical" } });
  expect(now(container).dataset.tone).toBe("ok");
});

test("값마다 이름, 지금 값, 구간, 평소와 눈금이 있다", async () => {
  const container = await open({ trends: [trend({ usual: { type: "count", value: 720 } })] });
  const row = container.querySelector<HTMLElement>('[data-metric="http.requests"]')!;
  expect(row.querySelector("h4")!.textContent).toBe("요청 수");
  expect(row.querySelector(".node-value")!.textContent).toBe("706");
  expect(row.textContent).toContain("1시간 동안");
  expect(row.textContent).toContain("평소 720");
  expect(row.querySelector(".node-scale")!.textContent).toBe("120");
  expect(row.querySelector(".node-graph-usual")).not.toBeNull();
  expect(row.textContent).toContain("1분 간격");
  expect(within(row).getByRole("img").getAttribute("aria-label")).toContain("가장 낮을 때 0, 가장 높을 때 5");
});

test("평소가 없는 값에는 평소를 지어내지 않는다", async () => {
  const container = await open({ trends: [trend()] });
  expect(container.querySelector(".node-trends")!.textContent).not.toContain("평소");
  expect(container.querySelector(".node-graph-usual")).toBeNull();
});

test("못 읽은 값은 0이 아니라 확인 불가이고, 언제까지 읽었는지 적는다", async () => {
  const container = await open({ trends: [trend({ current: null, values: [3, 0, null, null] })] });
  expect(container.querySelector(".node-value")!.textContent).toBe("확인 불가");
  expect(container.querySelectorAll(".node-graph-gap")).toHaveLength(2);
  expect(container.querySelectorAll(".node-graph-bar")).toHaveLength(2);
  expect(container.querySelector(".node-trend")!.textContent).toMatch(/까지만 읽었어요/);
  expect(screen.getByText("옅은 칸은 값을 읽지 못한 시간이에요")).toBeTruthy();
  expect(screen.getByRole("img").getAttribute("aria-label")).toContain("읽지 못한 시간이 있어요");
});

test("한 칸도 못 읽은 그림은 읽은 값이 없다고 말한다", async () => {
  await open({ trends: [trend({ current: null, values: [null, null] })] });
  expect(screen.getByRole("img").getAttribute("aria-label")).toContain("읽은 값이 없어요");
});

test("한순간의 값은 지금, 드물게 읽는 값은 읽은 때를 적는다", async () => {
  const gauge = { windowSec: null, metric: "db.connections" } as const;
  expect((await open({ trends: [trend(gauge)] })).querySelector(".node-trend")!.textContent).toContain("지금");
  document.body.replaceChildren();
  const slow = (await open({ trends: [trend({ ...gauge, metric: "disk.used_ratio", stepSec: 86400, start: "2026-12-11T03:00:00Z" })] })).querySelector(".node-reading")!.textContent!;
  expect(slow).toContain("3시간 전에 읽음");
  expect(slow).not.toContain("지금");
});

test("한 번 읽은 값은 그림 없이 값만 보인다", async () => {
  const container = await open({ trends: [trend({ values: [4] })] });
  expect(container.querySelector(".node-value")!.textContent).toBe("706");
  expect(container.querySelector(".node-graph")).toBeNull();
});

test("못 읽은 칸을 건너 선을 잇지 않는다", async () => {
  const container = await open({ trends: [trend({ metric: "db.connections", windowSec: null, values: [1, 2, null, 3] })] });
  expect(container.querySelectorAll(".node-graph-line")).toHaveLength(2);
});

test("얼마나 지났는지를 재는 값은 전이라고 적는다", async () => {
  const container = await open({ trends: [trend({ metric: "backup.age_hours", current: { type: "duration", value: 32400 }, windowSec: null, stepSec: 86400, start: new Date(Date.parse(calm.asOf) - 2 * 86_400_000).toISOString(), values: [32400] })] });
  expect(container.querySelector(".node-value")!.textContent).toBe("읽을 때 9시간 전");
  const fresh = await open({ trends: [trend({ metric: "backup.age_hours", current: { type: "duration", value: 32400 }, windowSec: null, stepSec: 86400, start: new Date(Date.parse(calm.asOf) - 86_400_000).toISOString(), values: [32400] })] });
  expect(fresh.querySelector(".node-value")!.textContent).toBe("9시간 전");
});

test("판단할 규칙이 없는 곳은 값을 먼저 말하고 까닭을 그 아래에 적는다", async () => {
  const container = await open({}, changed({ verdict: "not_applicable", reason: "no_rule" }));
  expect(now(container).querySelector(".node-title")!.textContent).toContain("요청");
  expect(now(container).querySelector(".node-verdict")!.textContent).toBe(speechFor("ko").t("reason.no_rule"));
});

test("짐작한 값은 추정이라고, 하루에 는 비율은 포인트라고 적는다", async () => {
  const container = await open({ trends: [trend({ quality: "estimated", current: { type: "percent", value: 0.19 }, perDay: { type: "percent", value: 0.001 }, values: [0.18, 0.19] })] });
  expect(container.querySelector("h4")!.textContent).toBe("요청 수 (추정)");
  expect(container.querySelector(".node-reading")!.textContent).toContain("지난 하루 동안 0.1%포인트 늘었어요");
});

test("글자로 된 상태는 읽은 때와 함께 적고, 모르면 확인 불가다", async () => {
  const container = await open({ facts: [
    { fact: "vercel.plan", label: { key: "fact.vercel.plan" }, value: { type: "term", value: "hobby" }, at: "2026-12-15T05:00:00Z" },
    { fact: "dns.status", label: { key: "fact.dns.status" }, value: null, at: null },
  ] });
  const [plan, dns] = [...container.querySelectorAll(".node-facts > div")].map((one) => one.textContent);
  expect(plan).toBe("Vercel 플랜Hobby1시간 전에 읽음");
  expect(dns).toBe("도메인 연결확인 불가");
});

test("목록은 못 읽은 것과 0건을 다르게 말한다", async () => {
  await open({ lists: [
    { set: "advisor.security", label: { key: "set.advisor.security" }, groups: null, at: null },
    { set: "exposed.files", label: { key: "set.exposed.files" }, groups: [], at: "2026-12-15T05:00:00Z" },
  ] });
  expect(screen.getByRole("heading", { name: "보안 점검 결과" }).parentElement!.textContent).toContain("확인 불가");
  const files = screen.getByRole("heading", { name: /밖에서 보이는 파일/ });
  expect(files.textContent).toContain("1시간 전에 읽음");
  expect(files.parentElement!.textContent).toContain("찾은 것이 없어요");
});

test("목록의 이름은 넷까지 보이고 누르면 모두 보인다", async () => {
  const subjects = ["a", "b", "c", "d", "e", "f"];
  const container = await open({ lists: [{ set: "advisor.security", label: { key: "set.advisor.security" }, at: null, groups: [{ groupKey: "x", level: "WARN", title: { key: "advisor.unknown.title", params: { count: { type: "count", value: 6 } } }, subjects }] }] });
  expect(container.querySelectorAll(".node-subjects li")).toHaveLength(4);
  expect(screen.getByText("경고(WARN)")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: /^2개 더 보기, / }));
  expect([...container.querySelectorAll(".node-subjects li")].map((one) => one.textContent)).toEqual(subjects);
});

test("읽지 못하는 항목이 있으면 맨 위에 펼쳐 까닭과 마지막으로 읽은 때를 말한다", async () => {
  const [row] = base.coverage;
  const container = await open({ coverage: [{ ...row!, itemId: "OP-1" }, { ...row!, reading: "unavailable", reason: "missing_permission", missingPermissions: ["logs:read"], lastSuccessAt: "2026-12-15T05:55:00Z", verdict: "unavailable", verdictReason: "missing_permission" }] });
  const watching = container.querySelector<HTMLDetailsElement>(".node-watching")!;
  expect(watching.open).toBe(true);
  expect(watching.nextElementSibling).not.toBeNull();
  const first = watching.querySelector("li")!;
  expect(first.querySelector(".mark-unknown")).not.toBeNull();
  expect(first.textContent).toContain("토큰에 권한이 빠져 있어요 · 5분 전에 마지막으로 읽었어요");
  expect(first.textContent).toContain("logs:read");
});

test("모두 읽고 있으면 항목은 접어 맨 아래에 둔다", async () => {
  const watching = (await open()).querySelector<HTMLDetailsElement>(".node-watching")!;
  expect(watching.open).toBe(false);
  expect(watching.nextElementSibling).toBeNull();
});

test("걸린 일과 접어 둔 일을 보이고, 끝난 일과 다른 곳의 일은 뺀다", async () => {
  const findings = [
    problem({ id: "a", title: { key: "지금" } }),
    problem({ id: "b", title: { key: "접음" }, foldedAt: "2026-12-15T05:00:00Z", severity: "warning" }),
    problem({ id: "c", title: { key: "끝남" }, status: "resolved" }),
    problem({ id: "d", title: { key: "남의 일" }, targets: ["other"] }),
  ];
  const container = await open({}, { ...changed({ health: "critical", verdict: "firing", findingIds: ["a", "c"] }), findings });
  const shown = [...container.querySelectorAll(".node-problems li")];
  expect(shown.map((one) => one.querySelector("b")!.textContent)).toEqual(["지금", "접음"]);
  expect(shown[0]!.textContent).toContain("위험");
  expect(shown[1]!.querySelector(".state-mark-closed")).not.toBeNull();
  expect(shown[1]!.textContent).toContain("접어 둔 일");
});

test("상태를 만든 일은 첫 줄에서 한 번만 말하고 영향과 시작한 때를 잇는다", async () => {
  const one = stepOf("deploy-regression", 3);
  const snapshot = homeOf(one);
  const [finding] = snapshot.findings;
  const { say } = withNames(speechFor("ko"), snapshot.nodes);
  const container = await open({}, snapshot);
  expect(container.textContent!.split(say(finding!.title))).toHaveLength(2);
  expect(now(container).textContent).toContain(say(finding!.impact));
  expect(now(container).textContent).toMatch(/\d+분 전부터/);
  expect(container.querySelector(".node-problems")).toBeNull();
});

test("다시 확인하지 못한 일은 그렇다고 말한다", async () => {
  await open({}, { ...changed({ findingIds: ["a"] }), findings: [problem({ id: "a", unconfirmedSince: "2026-12-15T05:00:00Z" })] });
  expect(screen.getByText("아직 이런지 다시 확인하고 있어요")).toBeTruthy();
});

test("값을 받지 못하면 말하고, 다시 시도할 수 있다", async () => {
  let isDown = true;
  answer({ target_detail: () => { if (isDown) throw refusal("error.network_down"); return base; } });
  const { container } = render(card(calm, FUNCTIONS));
  expect((await screen.findByRole("alert")).textContent).toContain("자세한 값을 받지 못했어요");
  expect(now(container).textContent).toContain("정상");
  isDown = false;
  await userEvent.click(screen.getByRole("button", { name: "다시 시도하기" }));
  expect(await screen.findByText("값의 흐름")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("새 값을 못 받으면 앞의 값을 두고 얼마 전 것인지 말한다", async () => {
  let isDown = false;
  answer({ target_detail: () => { if (isDown) throw refusal("error.network_down"); return base; } });
  const { container, rerender } = render(card(calm, FUNCTIONS));
  await screen.findByText("값의 흐름");
  isDown = true;
  rerender(card({ ...calm, asOf: "2026-12-15T06:05:00Z" }, FUNCTIONS));
  expect((await screen.findByRole("alert")).textContent).toContain("5분 전에 받은 값이에요");
  expect(container.querySelector(".node-trends")).not.toBeNull();
});

test("새 값을 못 받는 동안 앞의 값을 지금 값이라고 하지 않는다", async () => {
  const gauge = trend({ metric: "db.cpu_ratio", current: { type: "percent", value: 0.11 }, windowSec: null, stepSec: 300, values: [0.1, 0.11] });
  answer({ target_detail: () => ({ ...base, trends: [gauge] }) });
  const { container, rerender } = render(card(calm, FUNCTIONS));
  await waitFor(() => expect(container.querySelector(".node-reading .small")!.textContent).toBe("지금"));
  answer({ target_detail: () => { throw refusal("error.network_down"); } });
  rerender(card({ ...calm, asOf: new Date(Date.parse(calm.asOf) + 300_000).toISOString() }, FUNCTIONS));
  await screen.findByRole("alert");
  expect(container.querySelector(".node-reading .small")!.textContent).toBe("5분 전에 읽음");
});

test("다시 묻는 동안 단추가 기다린다고 하고, 또 실패하면 다시 누를 수 있다", async () => {
  answer({ target_detail: () => { throw refusal("error.network_down"); } });
  render(card(calm, FUNCTIONS));
  const retry = await screen.findByRole("button", { name: "다시 시도하기" });
  const waiting = later<TargetDetail>();
  const asked = answer({ target_detail: () => waiting.promise });
  await userEvent.click(retry);
  await userEvent.click(retry);
  expect(asked).toHaveLength(1);
  expect(retry.getAttribute("aria-busy")).toBe("true");
  await act(async () => waiting.reject(refusal("error.network_down")));
  expect(retry.getAttribute("aria-busy")).toBe("false");
});

test("미리 챙길 일에는 앱이 처음 본 때를 시작한 때처럼 적지 않는다", async () => {
  const one = problem({ id: "one", nature: "preventive" });
  const container = await open({}, { ...changed({ findingIds: ["one"] }), findings: [one] });
  expect(container.querySelector(".node-problems")).not.toBeNull();
  expect(container.querySelector(".node-problems time")).toBeNull();
});

test("비율이 는 만큼은 영어로도 퍼센트포인트다", async () => {
  answer({ target_detail: () => ({ ...base, trends: [trend({ metric: "db.disk_used_ratio", current: { type: "percent", value: 0.19 }, perDay: { type: "percent", value: 0.001 } })] }) });
  render(card(calm, FUNCTIONS, "en"));
  expect(await screen.findByText("Up 0.1 percentage points in the last day")).toBeTruthy();
});

test("순서가 뒤바뀐 답은 버린다", async () => {
  const [first, second] = [later<TargetDetail>(), later<TargetDetail>()];
  const replies = [first, second];
  answer({ target_detail: () => replies.shift()!.promise });
  const { container, rerender } = render(card(calm, FUNCTIONS));
  rerender(card({ ...calm, asOf: "2026-12-15T06:01:00Z" }, FUNCTIONS));
  const valued = (value: number): TargetDetail => ({ ...base, trends: [trend({ current: { type: "count", value } })] });
  await act(async () => { second.resolve(valued(2)); await second.promise; });
  await waitFor(() => expect(container.querySelector(".node-value")?.textContent).toBe("2"));
  await act(async () => { first.resolve(valued(1)); await first.promise; await new Promise((done) => { setTimeout(done); }); });
  expect(container.querySelector(".node-value")!.textContent).toBe("2");
});

test("대시보드는 주소가 있을 때만 앱을 거쳐 연다", async () => {
  await open();
  expect(screen.queryByRole("button", { name: "대시보드 열기" })).toBeNull();
  document.body.replaceChildren();
  const url = "https://vercel.com/dashboard";
  const asked = answer({ target_detail: () => ({ ...base, consoleUrl: url }), link_open: () => null });
  render(card(calm, FUNCTIONS));
  await userEvent.click(await screen.findByRole("button", { name: "대시보드 열기" }));
  expect(asked).toContainEqual({ name: "link_open", args: { url } });
});

test("닫히지 않고 사라져도 연 것으로 초점이 돌아가고, 그것이 없으면 돌로 간다", async () => {
  answer({ target_detail: () => base });
  const page = (isOpen: boolean, hasOpener: boolean) => <>{hasOpener && <button type="button">목록</button>}<button type="button" data-node={FUNCTIONS}>돌</button>{isOpen && card(calm, FUNCTIONS)}</>;
  const { rerender } = render(page(false, true));
  screen.getByRole("button", { name: "목록" }).focus();
  rerender(page(true, true));
  expect(document.activeElement?.textContent).toBe("닫기");
  rerender(page(false, true));
  await waitFor(() => expect(document.activeElement?.textContent).toBe("목록"));
  rerender(page(true, true));
  rerender(page(false, false));
  await waitFor(() => expect(document.activeElement?.textContent).toBe("돌"));
});

const EVERY = DEMOS.flatMap((demo) => demo.steps.flatMap((one, i) => (["ko", "en"] as const).map((locale) => [demo.id, i + 1, locale, one] as const)));
test.each(EVERY)("%s %i단계(%s)의 모든 곳에서 받은 것을 빠짐없이 보이고 돌과 같은 상태를 말한다", async (_demo, _step, locale, one) => {
  const snapshot = homeOf(one);
  const speech = withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes]);
  for (const { target } of one.expected.details) {
    const detail = detailOf(one, target)!;
    answer({ target_detail: () => detail });
    const { container, unmount } = render(card(snapshot, target, locale));
    await act(async () => { await new Promise((done) => { setTimeout(done); }); });
    expect(container.querySelector("output")).toBeNull();
    const text = container.textContent!;
    expect([...container.querySelectorAll("[data-metric]")].map((row) => row.getAttribute("data-metric"))).toEqual(detail.trends.map((row) => row.metric));
    for (const { label } of [...detail.facts, ...detail.lists]) expect(text).toContain(speech.say(label));
    for (const { title } of detail.lists.flatMap((list) => list.groups ?? [])) expect(text).toContain(speech.say(title));
    expect(container.querySelectorAll(".node-watching li")).toHaveLength(detail.coverage.length);
    const isUsers = snapshot.nodes.some((node) => node.id === target && node.kind === "client");
    if (!isUsers) expect(container.querySelector(".node-verdict b")!.textContent).toBe(speech.t(placeState("vercel.functions", detail.state).word!));
    // 글이 없는 키는 그대로 보인다.
    expect(text).not.toMatch(/\b(node_card|metric|fact|set|item|reason|verdict|capability|summary|rule|advisor)\.[a-z_]+/);
    unmount();
  }
});
