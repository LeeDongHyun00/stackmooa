import { expect, test } from "vitest";
import ko from "../../../docs/stage1/locales/ko.json";
import { STATUS_REASONS, VERDICTS } from "../../../docs/stage1/contracts/common.ts";
import { HEALTHS, type TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { homeOf, TESTED } from "../../test/home.ts";
import { type PlaceState, placeState } from "./placeState.ts";

type Given = Pick<TargetState, "health" | "verdict" | "reason" | "summary">;

const SUMMARIES = [...Object.keys(ko).filter((key) => key.startsWith("summary.")), "rule.pc-7.deploy-regression.title", "summary.of_a_later_version"];
const ALL: Given[] = HEALTHS.flatMap((health) => VERDICTS.flatMap((verdict) => [null, ...STATUS_REASONS].flatMap((reason) => SUMMARIES.map((key) => ({ health, verdict, reason, summary: { key } })))));
const PLAIN = ["client", "database", "few", "few_part", "first_request", "group", "probe_only", "quiet", "quiet_part", "refused", "refused_part", "requests", "requests_failed", "requests_failed_part", "requests_part", "sign_ins_failed", "sign_ins_failed_part", "site"].map((one) => `summary.${one}`);
const NOT_JUDGED = ["requests_stopped", "no_rule", "warming_up", "not_checked_yet"];
const NOT_READ = ["summary.unavailable", "summary.place_unknown"];

/** The table that was agreed on. The first line that fits is the answer. */
const TABLE: [when: (one: Given) => boolean, mark: PlaceState["mark"], word: (one: Given) => string][] = [
  [(one) => ["critical", "warning"].includes(one.health) && one.verdict === "clear", "exposed", (one) => `health.${one.health}`],
  [(one) => one.health === "critical", "critical", () => "health.critical"],
  [(one) => one.health === "warning", "warning", () => "health.warning"],
  [(one) => NOT_READ.includes(one.summary.key), "unknown", () => "health.unknown"],
  [(one) => ["insufficient", "learning"].includes(one.verdict), "undecided", () => "card.undecided"],
  [(one) => one.verdict === "unavailable" && NOT_JUDGED.includes(String(one.reason)), "undecided", () => "card.undecided"],
  [(one) => one.verdict === "unavailable" || one.health === "unknown", "unknown", () => "health.unknown"],
  [(one) => !PLAIN.includes(one.summary.key), "info", () => "health.info"],
  [(one) => one.verdict === "clear", "ok", () => "health.ok"],
  [() => true, null, (one) => (one.reason ? `reason.${one.reason}` : `verdict.${one.verdict}`)],
];
const wrong = (isRight: (given: Given, shown: PlaceState) => boolean): Given[] => ALL.filter((given) => !isRight(given, placeState("vercel.functions", given)));

test("every combination has the mark and the word of the agreed table", () => {
  expect(ALL).toHaveLength(HEALTHS.length * VERDICTS.length * (STATUS_REASONS.length + 1) * SUMMARIES.length);
  expect(wrong((given, shown) => {
    const [, mark, word] = TABLE.find(([when]) => when(given))!;
    return shown.mark === mark && shown.word === word(given);
  })).toEqual([]);
});

test("the tick and the word OK stand only for a clear verdict, no danger and a text of plain values", () => {
  const isFine = ({ health, verdict, summary }: Given): boolean => verdict === "clear" && PLAIN.includes(summary.key) && (health === "ok" || health === "info");
  expect(wrong((given, { mark, word }) => (word === "health.ok") === isFine(given) && (mark === "ok") === isFine(given))).toEqual([]);
});

test("the users are never judged", () => {
  expect(ALL.filter((given) => { const { mark, word } = placeState("client", given); return mark !== null || word !== null; })).toEqual([]);
  expect(placeState("client", undefined)).toEqual({ mark: null, tone: null, word: null });
});

test("a place without a state is unknown, not fine", () => {
  expect(placeState("vercel.functions", undefined)).toEqual({ mark: "unknown", tone: "unknown", word: "health.unknown" });
});

test("every word is in the texts", () => {
  expect(wrong((_, { word }) => word !== null && word in ko)).toEqual([]);
});

test("a calm headline never stands beside a place that is unknown or in trouble", () => {
  for (const { snapshot } of TESTED.flatMap((scene) => scene.steps.map((step) => ({ snapshot: homeOf(step) })))) {
    if (snapshot.headline.tone !== "calm") continue;
    for (const one of snapshot.states) expect([null, "ok", "info", "undecided"]).toContain(placeState(snapshot.nodes.find(({ id }) => id === one.target)?.kind, one).mark);
  }
});
