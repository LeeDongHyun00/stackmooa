// "We read again" is said only with proof: what the problem was about was read since. A table over every state an item can have.
//   node --test read-again.test.ts

import assert from "node:assert/strict";
import { test } from "node:test";
import { CAPABILITIES, STATUS_REASONS, type StatusReason } from "../../docs/stage1/contracts/common.ts";
import type { CoverageUpdate, IngestItem } from "../../docs/stage1/contracts/ingest.ts";
import type { Finding } from "../../docs/stage1/contracts/screen.ts";
import { SUPABASE } from "./lib/demo-data.ts";
import { tick, type EngineState } from "./lib/engine.ts";
import { DATA_API, design, stamp, timeOf } from "./lib/scenes.ts";
import { timelineOf } from "./lib/timeline.ts";
import { addItems, EMPTY, type World } from "./lib/world.ts";

const PROJECT: IngestItem = { type: "topology", collector: "supabase.project", group: { id: SUPABASE, provider: "supabase" }, asOf: stamp(-60), complete: true,
  places: [{ kind: "supabase.data_api", firstSeenAt: stamp(-60), lastSeenAt: stamp(-60) }], calls: [] };
/** A step every three minutes is often enough: only after a longer silence does the engine take the app for closed. */
const STEP = 3;
const FAILED = 42;
const TRIED = 45;
const LOST: [string, StatusReason, StatusReason[]][] = [
  // The last list: reasons that another rule tells. The problem ends, and nobody claims that it is over.
  ["a-6.reconnect", "token_invalid", ["missing_permission", "rate_limited", "quota_exceeded", "format_changed"]],
  ["a-6.no-data", "provider_error", ["missing_permission", "token_expired", "token_invalid"]],
  ["a-6.permission-lost", "missing_permission", []],
];

type Row = Omit<CoverageUpdate, "type">;
const PLACES = [["SB-1", SUPABASE], ["SB-4", DATA_API]] as const;
type Said = Omit<Row, "itemId" | "target">;
const said = (state: Partial<Said>, tried: number): Said =>
  ({ capability: "on", reading: "unavailable", reason: null, lastSuccessAt: stamp(-1), lastAttemptAt: stamp(tried), staleAfter: null, ...state });
const READ = said({ reading: "ok", lastSuccessAt: stamp(TRIED) }, TRIED);

/** Every state an item can be in, with a try after the last failed one. */
const STATES: Said[] = CAPABILITIES.flatMap((capability) => (capability === "on"
  ? [READ, ...[null, ...STATUS_REASONS].map((reason) => said({ reason }, TRIED))]
  : [null, ...STATUS_REASONS].map((reason) => said({ capability, reading: null, reason }, TRIED))));

/** One state for each of the two items, one step a minute. */
function run(rule: string, steps: { minute: number; states: [Said, Said] }[]) {
  const engine = { vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules.filter((one) => one.id === rule) };
  let world: World = addItems(EMPTY, [PROJECT]);
  let state: EngineState = {};
  let minute = 0;
  for (const step of steps) {
    world = addItems(world, step.states.map((one, i) => ({ type: "coverage", itemId: PLACES[i]![0], target: PLACES[i]![1], ...one }) as CoverageUpdate));
    for (; minute < step.minute; minute += STEP) state = tick({ ...engine, world }, state, timeOf(minute));
  }
  const finding: Finding | undefined = state[`${rule}|${SUPABASE}`]?.finding ?? undefined;
  const lines = finding ? timelineOf(world, [finding], timeOf(minute)).map((line) => line.message.key) : [];
  return { finding, lines, ending: !finding ? "never open" : finding.status === "open" ? "open" : finding.recovery ? "read again" : "closed" };
}

const lostThen = (rule: string, reason: StatusReason, after: [Said, Said]) => {
  const lost = said({ reason }, 0);
  const again = said({ reason }, FAILED);
  return run(rule, [{ minute: FAILED, states: [lost, lost] }, { minute: TRIED, states: [again, again] }, { minute: 60, states: after }]);
};

type Fate = "read" | "unread" | "left" | "gone";
/** Written apart from the engine: what each state says about being read. */
function fateOf(state: Said, elsewhere: StatusReason[]): Fate {
  if (state === READ) return "read";
  if (state.capability === "not_applicable") return "gone";
  if (state.capability === "unsupported" || state.reason === "not_connected" || elsewhere.includes(state.reason!)) return "left";
  return "unread";
}
function endingOf(fates: Fate[]): string {
  if (fates.includes("unread")) return "open";
  return fates.includes("read") && !fates.includes("left") ? "read again" : "closed";
}

for (const [rule, reason, elsewhere] of LOST) {
  test(`${rule}: only a later try that got through is told as read again, whatever else an item says`, () => {
    for (const one of STATES) {
      for (const other of [one, READ]) {
        const { ending, lines } = lostThen(rule, reason, [one, other]);
        const name = JSON.stringify([one.capability, one.reading, one.reason, other.capability, other.reading, other.reason]);
        assert.equal(ending, endingOf([fateOf(one, elsewhere), fateOf(other, elsewhere)]), name);
        assert.equal(lines.includes(`rule.${rule}.resolved`), ending === "read again", name);
      }
    }
  });

  test(`${rule}: an old success is no proof`, () => {
    const old = said({ reading: "ok" }, FAILED);
    assert.equal(lostThen(rule, reason, [old, old]).ending, "open");
    const never = { ...old, lastAttemptAt: null };
    assert.equal(lostThen(rule, reason, [never, never]).ending, "open");
  });

  test(`${rule}: a new key that fails otherwise is no proof, and the first later reading is`, () => {
    const states = (minute: number, state: Partial<Said>, tried = minute - 1) => ({ minute, states: [said(state, tried), said(state, tried)] as [Said, Said] });
    const unproven = [states(41, { reason }, 0), states(50, { reason: "timeout" }), states(60, { capability: "needs_setup", reading: null, reason: "not_checked_yet" })];
    assert.equal(run(rule, unproven).ending, "open");
    assert.equal(run(rule, [...unproven, states(80, { reading: "ok" })]).ending, "read again");
  });
}

test("whoever takes the connection away is not told that the app reads again", () => {
  for (const [rule, reason] of LOST) {
    const gone = said({ reason: "not_connected" }, TRIED);
    assert.deepEqual(lostThen(rule, reason, [gone, gone]).lines.filter((key) => key.endsWith(".resolved") || key.endsWith(".closed")), ["event.finding.closed"], rule);
  }
});

test("a permission that was there and is gone is told, one that never was is something to set up", () => {
  const denied = (lastSuccessAt: string | null) => said({ capability: "needs_setup", reading: null, reason: "missing_permission", lastSuccessAt }, 0);
  const endingWith = (row: Said) => run("a-6.permission-lost", [{ minute: 9, states: [row, row] }]).ending;
  assert.deepEqual([endingWith(denied(stamp(-1))), endingWith(denied(null))], ["open", "never open"]);
  const granted = run("a-6.permission-lost", [{ minute: 9, states: [denied(stamp(-1)), denied(stamp(-1))] }, { minute: 60, states: [READ, READ] }]);
  assert.equal(granted.ending, "read again");
});
