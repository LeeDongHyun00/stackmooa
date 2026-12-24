import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test } from "vitest";
import type { TargetDetail } from "../../docs/stage1/contracts/screen.ts";
import { call } from "../ipc/client.ts";
import { DEMOS, stepOf } from "../test/home.ts";
import { Preview } from "./Preview.tsx";
import { standInForRust } from "./rust.ts";
import { readView, writeView } from "./view.ts";

afterEach(() => history.replaceState(null, "", "/"));

test("장면과 단계를 고르면 그 화면을 보이고 주소에 적는다", async () => {
  const user = userEvent.setup();
  render(<Preview />);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("지금은 괜찮아요");
  await user.selectOptions(screen.getByLabelText("장면"), "open-table");
  await user.selectOptions(screen.getByLabelText("단계"), "2");
  expect(screen.getByRole("heading", { level: 1 }).textContent).not.toBe("지금은 괜찮아요");
  expect(readView(location.search)).toMatchObject({ demo: "open-table", step: 2 });
});

test("주소에 적은 대로 열고, 고르는 줄을 끌 수 있다", () => {
  history.replaceState(null, "", "/?demo=normal&locale=en&theme=dark&bar=off");
  render(<Preview />);
  expect(document.documentElement.dataset["theme"]).toBe("dark");
  expect(screen.getByText("Demo data")).toBeTruthy();
  expect(screen.queryByRole("navigation")).toBeNull();
});

test("주소의 모르는 값은 처음 값으로 바꾼다", () => {
  expect(readView("?demo=none&step=99&locale=fr")).toMatchObject({ demo: "normal", step: 3, locale: "ko" });
  expect(readView("?step=-4").step).toBe(1);
  for (const { id } of DEMOS) expect(readView(writeView({ ...readView(""), demo: id })).demo).toBe(id);
});

test("돌의 카드는 파일에 있으면 그 돌의 문제와 함께 답하고, 없으면 앱처럼 오류를 준다", async () => {
  const step = stepOf("duplicate-requests", 3);
  const { findings, states } = step.expected;
  const { target, findingIds } = states.find((state) => state.findingIds.length === 1)!;
  const detail = { target, label: { text: "돌" }, trends: [], facts: [], lists: [], coverage: [], consoleUrl: null };
  standInForRust({ ...step, expected: { ...step.expected, details: [detail] } });
  const ask = (id: string): Promise<TargetDetail> => call("target_detail", { serviceId: "demo", target: id });
  expect(findings.length).toBeGreaterThan(1);
  await expect(ask(target)).resolves.toMatchObject({ ...detail, state: { target }, findings: [{ id: findingIds[0] }] });
  await expect(ask("client")).rejects.toMatchObject({ code: "internal" });
});

test("기능이 자기 폴더에 적은 답을 쓴다", async () => {
  standInForRust(stepOf("normal", 0), [() => ({ link_open: () => null })]);
  await expect(call("link_open", { url: "https://supabase.com/docs" })).resolves.toBeNull();
});
