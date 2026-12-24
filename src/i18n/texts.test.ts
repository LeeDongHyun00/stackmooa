import { expect, test } from "vitest";
import { homeOf, stepOf } from "../test/home.ts";
import { speechFor, withNames } from "./texts.ts";

const { nodes, groups } = homeOf(stepOf("normal", 0));
const about = (id: string) => ({ key: "headline.unknown_where", params: { node: { type: "node" as const, value: id } } });

test("문장 속 노드는 ID가 아니라 이름으로 나온다", () => {
  expect(withNames(speechFor("ko"), [...groups, ...nodes]).say(about("database@r2"))).toBe("데이터베이스의 값을 읽지 못했어요");
  expect(withNames(speechFor("en"), [...groups, ...nodes]).say(about("vercel@r1"))).toContain("Vercel");
});

test("사용자가 지은 이름은 그대로 쓰고, 모르는 것은 ID를 보인다", () => {
  const { nameOf } = withNames(speechFor("ko"), [{ id: "database@r2", label: { text: "주문 DB" } }]);
  expect(nameOf("database@r2")).toBe("주문 DB");
  expect(nameOf("none@r9")).toBe("none@r9");
});

test("값 하나도 같은 규칙으로 적는다", () => {
  expect(speechFor("ko").show({ type: "percent", value: 0.24 })).toBe("24%");
  expect(speechFor("en").show({ type: "ms", value: 1500 })).toBe("1.5 s");
});
