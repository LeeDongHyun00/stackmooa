import { act, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "../App.tsx";
import { setMedia } from "../test/media.ts";
import { answer } from "../test/rust.ts";

const usual = Element.prototype.animate;
afterEach(() => { Element.prototype.animate = usual; });

/** 끝낼 때까지 멈춰 있는 애니메이션. 시작한 것의 길이를 적는다. */
function holdAnimations() {
  const started: { duration: unknown; finish: () => void }[] = [];
  Element.prototype.animate = (_, options) => {
    const { promise, resolve } = Promise.withResolvers<Animation>();
    started.push({ duration: (options as KeyframeAnimationOptions).duration, finish: () => resolve({} as Animation) });
    return { finished: promise, cancel: vi.fn() } as unknown as Animation;
  };
  return started;
}
const settle = () => act(async () => { await new Promise((done) => { setTimeout(done, 20); }); });
const splash = () => document.querySelector(".splash");

test("처음 켤 때는 돌이 모인 뒤에 색이 번지고, 다 번지면 사라진다", async () => {
  answer();
  setMedia({ still: false });
  const started = holdAnimations();
  render(<App />);
  await settle();
  expect(started.map((one) => one.duration)).toEqual([1200, 1200, 420]);
  expect(document.querySelector(".screen")?.hasAttribute("inert")).toBe(true);
  started.forEach((one) => one.finish());
  await settle();
  expect(started.slice(3).map((one) => one.duration)).toEqual([760, 900, 900]);
  expect(splash()).not.toBeNull();
  // 색이 번진 자리에는 뒤 화면의 창 버튼이 보여야 하므로 두 화면이 하나씩 가진다.
  expect(document.querySelectorAll(".splash .window-corner, .screen .window-corner")).toHaveLength(2);
  started.forEach((one) => one.finish());
  await settle();
  expect(splash()).toBeNull();
  expect(document.querySelector(".screen")?.hasAttribute("inert")).toBe(false);
});

test("두 번째부터는 제자리로 가는 부분만 짧게 보인다", async () => {
  localStorage.setItem("opened", "1");
  answer();
  setMedia({ still: false });
  const started = holdAnimations();
  render(<App />);
  await settle();
  expect(started.map((one) => one.duration)).toEqual([340, 400, 400]);
});

test("없앤 창을 다시 열면 시작 화면 없이 바로 보인다", async () => {
  location.hash = "#again";
  answer();
  setMedia({ still: false });
  const started = holdAnimations();
  render(<App />);
  expect(splash()).toBeNull();
  await settle();
  expect(started).toEqual([]);
  expect(document.querySelector("h1")?.closest("[inert]")).toBeNull();
  location.hash = "";
});

test("움직임을 줄이면 아무것도 움직이지 않고 넘어간다", async () => {
  answer();
  const started = holdAnimations();
  render(<App />);
  await settle();
  expect(started).toEqual([]);
  expect(splash()).toBeNull();
});
