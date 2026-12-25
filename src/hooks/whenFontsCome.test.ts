import { afterEach, expect, test, vi } from "vitest";
import { whenFontsCome } from "./whenFontsCome.ts";

afterEach(() => { Reflect.deleteProperty(document, "fonts"); });

test("fits when the letters are ready, again when more arrive, and not after the end", async () => {
  const fonts = Object.assign(new EventTarget(), { ready: Promise.resolve() });
  Object.defineProperty(document, "fonts", { value: fonts, configurable: true });
  const fit = vi.fn();
  const stop = whenFontsCome(fit);
  await Promise.resolve();
  expect(fit).toHaveBeenCalledTimes(1);
  fonts.dispatchEvent(new Event("loadingdone"));
  expect(fit).toHaveBeenCalledTimes(2);
  stop();
  fonts.dispatchEvent(new Event("loadingdone"));
  expect(fit).toHaveBeenCalledTimes(2);
});

test("does nothing where there are no fonts", () => {
  expect(() => whenFontsCome(() => { throw new Error("not called"); })()).not.toThrow();
});
