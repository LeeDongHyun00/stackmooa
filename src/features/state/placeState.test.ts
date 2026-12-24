import { expect, test } from "vitest";
import ko from "../../../docs/stage1/locales/ko.json";
import { STATUS_REASONS, VERDICTS } from "../../../docs/stage1/contracts/common.ts";
import { HEALTHS, type TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { headlineOf } from "../../../scripts/stage1/lib/home.ts";
import { design, timeOf, worldOf } from "../../../scripts/stage1/lib/scenes.ts";
import { DEMOS, homeOf } from "../../test/home.ts";
import { kindOf } from "../lead/headline.ts";
import { type PlaceState, placeState } from "./placeState.ts";

type Given = Pick<TargetState, "health" | "verdict" | "reason" | "summary">;

const SUMMARIES = [...Object.keys(ko).filter((key) => key.startsWith("summary.")), "rule.pc-7.deploy-regression.title", "summary.나중에_생긴_말"];
const ALL: Given[] = HEALTHS.flatMap((health) => VERDICTS.flatMap((verdict) => [null, ...STATUS_REASONS].flatMap((reason) => SUMMARIES.map((key) => ({ health, verdict, reason, summary: { key } })))));

const PLAIN = ["summary.client", "summary.database", "summary.few", "summary.few_part", "summary.group", "summary.probe_only", "summary.quiet", "summary.quiet_part", "summary.requests", "summary.requests_part", "summary.site"];
const NOT_JUDGED = ["requests_stopped", "no_rule", "warming_up", "not_checked_yet"];

/** 정한 표. 위에서부터 보고 처음 걸리는 줄이 답이다. */
const TABLE: [when: (one: Given) => boolean, mark: PlaceState["mark"], word: (one: Given) => string][] = [
  [(one) => one.health === "critical", "critical", () => "health.critical"],
  [(one) => one.health === "warning", "warning", () => "health.warning"],
  [(one) => one.summary.key === "summary.unavailable", "unknown", () => "health.unknown"],
  [(one) => ["insufficient", "learning"].includes(one.verdict), "undecided", () => "card.undecided"],
  [(one) => one.verdict === "unavailable" && NOT_JUDGED.includes(String(one.reason)), "undecided", () => "card.undecided"],
  [(one) => one.verdict === "unavailable" || one.health === "unknown", "unknown", () => "health.unknown"],
  [(one) => !PLAIN.includes(one.summary.key), "info", () => "health.info"],
  [(one) => one.verdict === "clear", null, () => "health.ok"],
  [() => true, null, (one) => (one.reason ? `reason.${one.reason}` : `verdict.${one.verdict}`)],
];

const wrong = (isRight: (given: Given, shown: PlaceState) => boolean): Given[] => ALL.filter((given) => !isRight(given, placeState("vercel.functions", given)));

test("모든 조합에서 표시와 말이 정한 표와 같다", () => {
  expect(ALL).toHaveLength(HEALTHS.length * VERDICTS.length * (STATUS_REASONS.length + 1) * SUMMARIES.length);
  expect(wrong((given, shown) => {
    const [, mark, word] = TABLE.find(([when]) => when(given))!;
    return shown.mark === mark && shown.word === word(given);
  })).toEqual([]);
});

test("정상은 판단했고, 값만 적은 글이고, 위험하지 않을 때에만 나온다", () => {
  const isFine = ({ health, verdict, summary }: Given): boolean => verdict === "clear" && PLAIN.includes(summary.key) && (health === "ok" || health === "info");
  expect(wrong((given, { word }) => (word === "health.ok") === isFine(given))).toEqual([]);
});

test("사용자는 무엇을 받아도 판단하지 않아 표시도 말도 없다", () => {
  expect(ALL.filter((given) => { const { mark, word } = placeState("client", given); return mark !== null || word !== null; })).toEqual([]);
  expect(placeState("client", undefined)).toEqual({ mark: null, word: null });
});

test("상태를 받지 못한 곳은 정상이 아니라 확인 불가다", () => {
  expect(placeState("vercel.functions", undefined)).toEqual({ mark: "unknown", word: "health.unknown" });
});

test("1시간 가운데 일부만 확인한 요청 수도 값만 적은 글이고, 그 안에 실패가 있으면 정상이 아니다", () => {
  const wordOf = (key: string) => placeState("vercel.functions", { health: "ok", verdict: "clear", reason: null, summary: { key } }).word;
  expect(["few_part", "quiet_part", "requests_part"].map((one) => wordOf(`summary.${one}`))).toEqual(["health.ok", "health.ok", "health.ok"]);
  expect(wordOf("summary.failed_part")).toBe("health.info");
});

test("말은 모두 문구 파일에 있다", () => {
  expect(wrong((_, { word }) => word !== null && word in ko)).toEqual([]);
});

test.each(STATUS_REASONS)("%s 때문에 읽지 못한 곳의 표시는 기준 엔진이 만든 첫 문장의 표시와 같다", (reason) => {
  const input = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, registry: design.registry, now: timeOf(0), world: worldOf({ from: -60, to: 0 }) };
  const state: TargetState = { target: "functions@r1", health: "unknown", verdict: "unavailable", reason, confidence: "confirmed", summary: { key: "summary.few" }, findingIds: [] };
  expect(placeState("vercel.functions", state).mark).toBe(kindOf(headlineOf(input, [], [state])));
});

test.each(DEMOS.flatMap((demo) => demo.steps.map((step, index) => ({ name: `${demo.id} ${index + 1}`, snapshot: homeOf(step) }))))("$name: 첫 문장과 곳별 상태의 구분이 어긋나지 않는다", ({ snapshot: { headline, states, nodes } }) => {
  const marks = states.map((one) => placeState(nodes.find(({ id }) => id === one.target)?.kind, one).mark);
  const kind = kindOf(headline);
  if (kind === "undecided" || kind === "unknown") expect(marks).toContain(kind);
  if (kind !== "unknown") expect(marks).not.toContain("unknown");
  if (kind === "ok") for (const mark of marks) expect([null, "info"]).toContain(mark);
});
