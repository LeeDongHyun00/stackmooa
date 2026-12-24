import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test } from "vitest";
import { DEMO_SERVICE_ID } from "../../docs/stage1/contracts/demo.ts";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor } from "../i18n/texts.ts";
import { DEMOS, homeOf, stepOf } from "../test/home.ts";
import { answer } from "../test/rust.ts";
import { Home } from "./Home.tsx";

const page = (snapshot: HomeSnapshot, locale: "ko" | "en" = "ko") =>
  <SpeechContext value={speechFor(locale)}><Home serviceId={DEMO_SERVICE_ID} snapshot={snapshot} /></SpeechContext>;
const calm = homeOf(stepOf("normal", 0));
const steps = DEMOS.flatMap((demo) => demo.steps.map((step, index) => ({ name: `${demo.id} ${index + 1}`, step })));

/** 흐름도를 무엇으로 그리든 되는 방법으로 고른다. 이름 뒤에는 상태가 붙을 수 있다. */
async function pickDatabase(): Promise<void> {
  act(() => screen.getByRole("button", { name: /^데이터베이스/ }).focus());
  await userEvent.keyboard("{Enter}");
}

beforeEach(() => { answer(); });

describe("홈 화면", () => {
  test.each(steps)("$name 단계가 두 언어로 열리고, 문장에 노드 ID가 보이지 않는다", ({ step }) => {
    const snapshot = homeOf(step);
    const { rerender } = render(page(snapshot));
    for (const locale of ["ko", "en"] as const) {
      rerender(page(snapshot, locale));
      expect(screen.getByRole("heading", { level: 1 }).textContent).not.toBe("");
      expect(document.body.textContent).not.toMatch(/@r\d/);
    }
  });

  test("데모에서는 데모 데이터라고 늘 밝히고, 진짜 서비스에서는 밝히지 않는다", () => {
    const { rerender } = render(page(calm));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
    rerender(page({ ...calm, mode: "live" }));
    expect(screen.queryByText("데모 데이터")).toBeNull();
  });

  test.each([["calm", "ok"], ["change", "info"], ["warning", "warning"], ["critical", "critical"], ["unknown", "unknown"], ["starting", "unknown"]] as const)("%s 문장이면 화면이 %s 색으로 물든다", (tone, field) => {
    const { container } = render(page({ ...calm, headline: { ...calm.headline, tone } }));
    expect(container.querySelector(".frame")?.getAttribute("data-tone")).toBe(field);
  });

  test("돌을 고르면 그 돌의 카드가 열리고, 닫으면 고른 것을 잊는다", async () => {
    const user = userEvent.setup();
    render(page(calm));
    await pickDatabase();
    const card = screen.getByRole("dialog", { name: "데이터베이스" });
    await user.click(within(card).getByRole("button", { name: "닫기" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("고른 돌이 사라지면 카드도 닫히고, 돌아와도 저절로 열리지 않는다", async () => {
    const { rerender } = render(page(calm));
    await pickDatabase();
    rerender(page({ ...calm, nodes: calm.nodes.filter((node) => node.kind !== "supabase.database") }));
    expect(screen.queryByRole("dialog")).toBeNull();
    rerender(page(calm));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("앱이 하는 말은 문장 아래에 놓인다", () => {
    render(<Home serviceId={DEMO_SERVICE_ID} snapshot={calm} notices={<p>닫아도 켜져 있어요</p>} />);
    expect(within(screen.getByRole("main")).getByText("닫아도 켜져 있어요")).toBeTruthy();
  });
});
