import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import { speechFor } from "../../i18n/texts.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { answer, later, refusal } from "../../test/rust.ts";
import type { AiPreview } from "../../../docs/stage1/contracts/ipc.ts";
import { answers } from "./preview.ts";
import { AiPreviewDialog } from "./AiPreviewDialog.tsx";

const step = stepOf("deploy-regression", 3);
const finding = homeOf(step).findings[0]!;
const about = { serviceId: "demo", findingId: finding.id, openedAt: finding.startedAt };
const preview: AiPreview = { previewId: "p1", text: "에러가 늘었어요\n- 요청 수: 120", masked: [] };
const dialog = (kind: "ask" | "copy", mode: "demo" | "live" = "demo", onClose = () => undefined) => <AiPreviewDialog kind={kind} mode={mode} about={about} onClose={onClose} />;

function clipboard(work: () => Promise<void>) {
  const writeText = vi.fn(work);
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  return writeText;
}

test("보낼 글을 그대로 보이고, 보내기는 꺼져 있고 까닭을 말한다", async () => {
  const asked = answer({ ai_preview: () => preview });
  const { rerender } = render(dialog("ask"));
  expect((await screen.findByText(/요청 수: 120/)).textContent).toBe(preview.text);
  expect(asked[0]).toEqual({ name: "ai_preview", args: { ...about, question: expect.stringContaining("무엇부터 확인하면"), logSampleIds: [] } });
  const send = screen.getByRole("button", { name: "보내기" });
  expect(send.getAttribute("aria-disabled")).toBe("true");
  await userEvent.click(send);
  expect(asked).toHaveLength(1);
  expect(screen.getByText("데모에서는 밖으로 보내지 않아요").id).toBe(send.getAttribute("aria-describedby"));
  expect(document.body.textContent).not.toMatch(/가려요|가렸/);
  rerender(dialog("ask", "live"));
  expect(screen.getByText(/아직 앱에서 바로 보낼 수 없어요/)).toBeTruthy();
});

test("보인 글과 같은 글을 복사하고 복사했다고 알린다", async () => {
  answer({ ai_preview: () => preview });
  const user = userEvent.setup();
  const writeText = clipboard(() => Promise.resolve());
  render(dialog("copy"));
  await screen.findByText(/요청 수/);
  expect(screen.queryByRole("button", { name: "보내기" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "AI용으로 복사" }));
  expect(writeText).toHaveBeenCalledWith(preview.text);
  expect(screen.getByRole("status").textContent).toBe("복사했어요");
});

test("복사하지 못하면 글을 골라 두고 그렇게 말한다", async () => {
  answer({ ai_preview: () => preview });
  const user = userEvent.setup();
  clipboard(() => Promise.reject(new Error("막힘")));
  render(dialog("copy"));
  await screen.findByText(/요청 수/);
  await user.click(screen.getByRole("button", { name: "AI용으로 복사" }));
  expect(screen.getByRole("status").textContent).toContain("복사하지 못했어요");
  expect(getSelection()?.toString()).toBe(preview.text);
});

test("글이 오기 전에는 복사할 수 없고, 만들지 못하면 까닭과 다시 시도하기를 보인다", async () => {
  const first = later<AiPreview>();
  const replies = [first.promise, Promise.resolve(preview)];
  answer({ ai_preview: () => replies.shift()! });
  render(dialog("copy"));
  expect(screen.getByText("글을 만들고 있어요")).toBeTruthy();
  expect(screen.getByRole("button", { name: "AI용으로 복사" }).getAttribute("aria-disabled")).toBe("true");
  await act(async () => first.reject(refusal("error.internal")));
  expect((await screen.findByRole("alert")).textContent).toContain("앱 안에서 문제가 생겼어요");
  await userEvent.click(screen.getByRole("button", { name: "다시 시도하기" }));
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "AI용으로 복사" }));
  expect(await screen.findByText(/요청 수/)).toBeTruthy();
});

test("닫으면 알린다", async () => {
  answer({ ai_preview: () => preview });
  const onClose = vi.fn();
  render(dialog("copy", "demo", onClose));
  await userEvent.click(screen.getByRole("button", { name: "닫기" }));
  expect(onClose).toHaveBeenCalledOnce();
});

test("미리보기의 글에는 무슨 일, 영향, 구간이 있는 근거, 물음이 있다", () => {
  const { text } = answers(step).ai_preview!({ ...about, question: "무엇부터 볼까요?", logSampleIds: [] });
  expect(text).toContain("방금 배포한 뒤부터 에러가 늘었어요");
  // 근거의 값과 비교한 값은 저마다의 구간과 함께 적는다.
  const { show } = speechFor("ko");
  const { value, compare } = finding.evidence[0]!;
  expect(text).toContain(`에러 비율: ${show(value)} (10분 동안), 배포 전 ${show(compare!.value)} (1시간 동안)`);
  expect(text.endsWith("무엇부터 볼까요?")).toBe(true);
  expect(() => answers(step).ai_preview!({ ...about, findingId: "없음", question: null, logSampleIds: [] })).toThrow();
});
