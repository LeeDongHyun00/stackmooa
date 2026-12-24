import { expect, test } from "vitest";
import { refusal } from "../test/rust.ts";
import { toAppError } from "./client.ts";

test("계약에 있는 오류는 그대로 둔다", () => {
  const error = refusal("error.internal");
  expect(toAppError(error)).toBe(error);
});

test.each([["글자만 온 것", "not allowed"], ["모르는 코드", { code: "x", message: { key: "y" } }], ["없음", null]])("%s은 앱 안의 문제로 바꾼다", (_, error) => {
  expect(toAppError(error)).toMatchObject({ code: "internal", message: { key: "error.internal" } });
});
