// 데모 파일의 한 단계를 Rust가 보낼 화면으로 바꾼다. 시험과 미리보기(src/preview)가 쓴다.

import type { DemoScenario, DemoStep } from "../../docs/stage1/contracts/demo.ts";
import type { DemoState, DemoSummary } from "../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot, TargetDetail } from "../../docs/stage1/contracts/screen.ts";

const files = import.meta.glob<DemoScenario>("../../docs/stage1/demo/*.json", { eager: true, import: "default" });

/** Services that no scene has: every place at once, nothing readable, two of a kind */
const maps = import.meta.glob<DemoScenario>("../../docs/stage1/fixtures/map/*.json", { eager: true, import: "default" });

export const DEMOS: DemoScenario[] = Object.values(files);
export const MAPS: DemoScenario[] = Object.values(maps);
/** Everything that the home screen is tested with */
export const TESTED: DemoScenario[] = [...DEMOS, ...MAPS];

export function stepOf(demoId: string, index: number): DemoStep {
  const step = TESTED.find((demo) => demo.id === demoId)?.steps[index];
  if (!step) throw new Error(`데모에 없는 단계: ${demoId} ${index}`);
  return step;
}

/** Rust가 장면의 한 단계에서 보내는 소식. run과 picture는 정하지 않으면 1이다. */
export function stateOf(demoId: string, index: number, change: Partial<DemoState> = {}): DemoState {
  const { atMs, caption } = stepOf(demoId, index);
  const { title, service = null, durationMs } = TESTED.find((demo) => demo.id === demoId)!;
  return { run: 1, picture: 1, id: demoId, title, service, durationMs, playing: true, atMs, caption, tooSmallFor: null, ...change };
}

/** Rust가 보이는 차례대로 */
const ORDER = ["normal", "deploy-regression", "duplicate-requests", "open-table", "pause-risk", "traffic-surge", "few-requests", "lost-connection", "recording"];

export const SCENES: DemoSummary[] = DEMOS
  .map(({ id, title, summary, durationMs, recording }) => ({ id, title, summary, durationMs, recording: recording ?? null }))
  .toSorted((one, other) => ORDER.indexOf(one.id) - ORDER.indexOf(other.id));

/** 아무것도 누르지 않았을 때의 화면 */
export function homeOf({ asOf, expected }: DemoStep): HomeSnapshot {
  const { touched: _touched, details: _details, life: _life, ...shown } = expected;
  return { schemaVersion: 1, mode: "demo", asOf, ...shown };
}

/** The same picture as if Rust had made it now for the own service. An old one would not count as known. */
export function liveNow(step: DemoStep): HomeSnapshot {
  const picture = homeOf(step);
  const { monitor, glance } = picture;
  const now = Date.now();
  const moved = (at: string | null): string | null => at && new Date(now - Date.parse(picture.asOf) + Date.parse(at)).toISOString();
  const providers = monitor.providers.map((one) => ({ ...one, lastCheckedAt: moved(one.lastCheckedAt) }));
  const unread = glance.unread.map((one) => ({ ...one, since: moved(one.since) }));
  return { ...picture, mode: "live", asOf: new Date(now).toISOString(), glance: { ...glance, unread }, monitor: { ...monitor, lastCheckedAt: moved(monitor.lastCheckedAt), providers } };
}

/** 데모에 아직 자료가 없는 돌은 undefined */
export function detailOf({ expected }: DemoStep, target: string): TargetDetail | undefined {
  const detail = expected.details.find((one) => one.target === target);
  const state = expected.states.find((one) => one.target === target);
  if (!detail || !state) return undefined;
  return { ...detail, state, findings: expected.findings.filter((one) => state.findingIds.includes(one.id)) };
}
