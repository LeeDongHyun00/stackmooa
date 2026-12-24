import { render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { ErrorBoundary } from "./ErrorBoundary.tsx";

afterEach(() => { document.documentElement.lang = ""; });

test("화면이 고장 나면 빈 창 대신 다시 읽는 버튼을 보인다", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const Broken = () => { throw new Error("고장"); };
  render(<ErrorBoundary><Broken /></ErrorBoundary>);
  expect(screen.getByRole("alert")).toBeTruthy();
  expect(screen.getByRole("button")).toBeTruthy();
  vi.restoreAllMocks();
});

test.each([["ko", "다시 시도하기"], ["en", "Try again"]])("고장 난 화면도 고른 언어(%s)로 말한다", (lang, retry) => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  vi.spyOn(navigator, "language", "get").mockReturnValue(lang === "ko" ? "en-US" : "ko-KR");
  document.documentElement.lang = lang;
  const Broken = () => { throw new Error("고장"); };
  render(<ErrorBoundary><Broken /></ErrorBoundary>);
  expect(screen.getByRole("button", { name: retry })).toBeTruthy();
});
