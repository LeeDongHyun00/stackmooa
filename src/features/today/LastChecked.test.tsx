import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { Locale } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot, MonitorStatus } from "../../../docs/stage1/contracts/screen.ts";
import { STALE_FLOOR_SEC } from "../../../scripts/stage1/lib/world.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { answer, refusal } from "../../test/rust.ts";
import { placeState } from "../state/placeState.ts";
import { LastChecked } from "./LastChecked.tsx";
import { STALE_SEC } from "./monitorContent.ts";

const calm = homeOf(stepOf("normal", 0));
const lost = homeOf(stepOf("lost-connection", 1));
const show = (snapshot: HomeSnapshot, locale: Locale = "ko") => render(<SpeechContext value={withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes])}><LastChecked serviceId="demo" snapshot={snapshot} /></SpeechContext>);
const withMonitor = (change: Partial<MonitorStatus>, base = calm): HomeSnapshot => ({ ...base, monitor: { ...base.monitor, ...change } });
const pill = (): HTMLElement => document.querySelector<HTMLElement>(".last-checked")!;
async function panel(snapshot: HomeSnapshot): Promise<HTMLElement> {
  show(snapshot);
  await userEvent.click(pill());
  return screen.getByRole("dialog");
}
const gap = { from: "2026-12-14T20:00:00Z", to: "2026-12-15T05:00:00Z", backfill: "partial", findings: [], unseen: ["functions@r1"] } as const;

test("모두 보고 있으면 표시 없이 언제 확인했는지만 말한다", () => {
  show(calm);
  expect(pill().textContent).toBe("마지막 확인 10초 전");
  expect(pill().dataset.blind).toBe("false");
  expect(pill().querySelector(".mark-unknown")).toBeNull();
});

test("못 보는 것이 있으면 몇 가지인지 함께 말한다", () => {
  show(lost);
  expect(pill().textContent).toBe(`마지막 확인 5분 10초 전${lost.monitor.counts.unavailable}가지 확인 불가`);
  expect(pill().querySelector(".mark-unknown")).not.toBeNull();
});

test("새 값이 오래 오지 않으면 세어 둔 것이 없어도 모름으로 보인다", () => {
  expect(STALE_SEC).toBe(STALE_FLOOR_SEC);
  show(withMonitor({ lastCheckedAt: "2026-12-15T05:49:59Z" }));
  expect(pill().dataset.blind).toBe("true");
});

test("아직 다 확인하지 못했으면 시각을 지어내지 않고, 모두 읽고 있다고도 하지 않는다", async () => {
  const dialog = await panel(withMonitor({ lastCheckedAt: null }));
  expect(dialog.textContent).toContain("아직 다 확인하지 못했어요");
  expect(dialog.textContent).not.toContain("모두 읽고 있어요");
});

test("방금 확인했으면 0초 전이라고 하지 않는다", () => {
  show(withMonitor({ lastCheckedAt: calm.asOf }));
  expect(pill().textContent).toBe("방금 확인했어요");
});

test("꺼져 있던 시간을 머리와 판에 적고, 되짚지 못한 곳을 말한다", async () => {
  const dialog = await panel(withMonitor({ offGap: { ...gap, findings: [], unseen: [...gap.unseen] } }));
  expect(screen.getAllByText("9시간 꺼져 있었어요")).toHaveLength(1);
  expect(dialog.textContent).toContain("앱이 9시간 동안 꺼져 있었고, 1시간 전에 다시 켜졌어요");
  expect(dialog.textContent).toContain("일부만 채울 수 있었어요");
  expect(dialog.textContent).toContain("되짚어 보지 못한 곳: 서버 함수");
});

test("꺼져 있던 시간을 읽고 닫으면 읽었다고 알린다. 아직 채우는 중이거나 알릴 것이 없으면 알리지 않는다", async () => {
  const close = async (offGap: MonitorStatus["offGap"]) => {
    const asked = answer({ off_gap_seen: () => null });
    const { unmount } = show(withMonitor({ offGap }));
    await userEvent.click(pill());
    expect(asked).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "닫기" }));
    unmount();
    return asked;
  };
  expect(await close({ ...gap, findings: [], unseen: [...gap.unseen] })).toEqual([{ name: "off_gap_seen", args: { serviceId: "demo" } }]);
  expect(await close({ ...gap, backfill: "running", findings: [], unseen: [] })).toEqual([]);
  expect(await close(null)).toEqual([]);
});

test("읽었다고 알리지 못하면 꺼져 있던 시간이 그대로 남는다", async () => {
  answer({ off_gap_seen: () => { throw refusal("error.storage_full"); } });
  show(withMonitor({ offGap: { ...gap, findings: [], unseen: [] } }));
  await userEvent.click(pill());
  await userEvent.click(screen.getByRole("button", { name: "닫기" }));
  expect(pill().textContent).toContain("꺼져 있었어요");
});

test("꺼져 있는 동안 있었던 일을 적는다", async () => {
  const [finding] = homeOf(stepOf("deploy-regression", 3)).findings;
  const dialog = await panel(withMonitor({ offGap: { ...gap, unseen: [], findings: [finding!] } }));
  expect(dialog.textContent).toContain("그동안 있었던 일방금 배포한 뒤부터 에러가 늘었어요");
});

test("시계, 알림 채널, 배우는 날을 알린다", async () => {
  const dialog = await panel(withMonitor({ clockSkewSec: -180, learningDaysLeft: 3, brokenChannels: [{ kind: "slack", problem: { key: "error.not_found" } }] }));
  expect(dialog.textContent).toContain("시계가 3분 느려요");
  expect(dialog.textContent).toContain("평소를 배우는 중이에요. 3일 남았어요");
  expect(dialog.textContent).toContain("Slack에 알림을 보낼 수 없어요. 찾지 못했어요");
});

test("빠른 시계는 빠르다고 말한다", async () => {
  expect((await panel(withMonitor({ clockSkewSec: 180 }))).textContent).toContain("시계가 3분 빨라요");
});

test("닫으면 판이 사라진다", async () => {
  await panel(calm);
  await userEvent.click(screen.getByRole("button", { name: "닫기" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("사용자의 값을 읽지 못해도 볼 수 없는 곳에 넣지 않는다", async () => {
  const dialog = await panel({ ...calm, states: calm.states.map((one) => ({ ...one, health: "unknown", verdict: "unavailable", reason: "timeout" })) });
  const names = [...dialog.querySelectorAll(".monitor-places b")].map((one) => one.textContent);
  expect(names).toContain("서버 함수");
  expect(names).not.toContain("사용자");
});

test("볼 수 없는 곳이 있으면 못 읽은 수가 0으로 와도 모두 읽고 있다고 하지 않는다", async () => {
  const dialog = await panel({ ...calm, states: calm.states.filter(({ target }) => !target.startsWith("functions")) });
  expect(pill().dataset.blind).toBe("true");
  expect(dialog.querySelector(".monitor-places")!.textContent).toBe("서버 함수");
  expect(dialog.textContent).not.toContain("모두 읽고 있어요");
});

test("새 값이 오래 오지 않았으면 판에서도 모두 읽고 있다고 하지 않는다", async () => {
  const text = (await panel(withMonitor({ lastCheckedAt: "2026-12-15T05:49:59Z" }))).textContent!;
  expect(text).not.toContain("모두 읽고 있어요");
  expect(text).toContain("새 값이 10분 넘게 오지 않았어요");
});

test.each(DEMOS.map((demo) => [demo.id, demo] as const))("%s에서 볼 수 없는 곳이 흐름도의 돌과 같고, 사용자는 넣지 않는다", (_, demo) => {
  for (const step of demo.steps) for (const locale of ["ko", "en"] as const) {
    const snapshot = homeOf(step);
    const speech = withNames(speechFor(locale), snapshot.nodes);
    const { unmount, container } = show(snapshot, locale);
    fireEvent.click(container.querySelector(".last-checked")!);
    const blind = snapshot.nodes.filter((node) => node.presence !== "absent" && placeState(node.kind, snapshot.states.find((one) => one.target === node.id)!).mark === "unknown");
    expect([...container.querySelectorAll(".monitor-places b")].map((one) => one.textContent)).toEqual(blind.map((node) => speech.nameOf(node.id)));
    const { on, unavailable, notApplicable } = snapshot.monitor.counts;
    const shown = [...container.querySelectorAll("dd")].map((one) => parseInt(one.textContent!, 10));
    expect(shown).toEqual([on, unavailable, notApplicable].filter((one) => one > 0));
    unmount();
  }
});
