// The home screen in a real browser: node --test scripts/screen/screen.test.ts
// Tests in jsdom know no sizes. Here every scene is laid out, and the boxes are measured.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { type Page, openPage } from "./browser.ts";
import { measure } from "./measure.ts";
import { scenes } from "./scenes.ts";

/** Smallest window, a middle one, the usual one, the largest one. Each with the play bar of the demo, as the app shows it, and without it, then also with less motion. */
const SIZES = [[960, 640], [1100, 700], [1280, 800], [2560, 1440]] as const;
const BARS = ["play", "off"] as const;
const LOCALES = ["ko", "en"] as const;
/** Not the zone of the computer that runs this. In the second one the hours of the scenes have two digits, so the times are at their widest. */
const ZONES = { ko: "Asia/Seoul", en: "UTC" } as const;
const query = (demo: string, step: number, locale: string, bar = "off"): string => `demo=${demo}&step=${step}&locale=${locale}&theme=light&bar=${bar}&motion=${bar === "off" ? "reduced" : "system"}`;

let page: Page;
before(async () => { page = await openPage(); });
after(async () => { await page.close(); });

/** Two frames, and the moment in which sizes that were watched are heard of */
const settle = (): Promise<void> => page.run(() => new Promise<void>((done) => { requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 30))); }));

test("in every scene, language and size nothing is cut, covered or uncounted, and the console is quiet", async () => {
  const faults: string[] = [];
  for (const { demo, step } of scenes()) for (const locale of LOCALES) for (const bar of BARS) {
    await page.zone(ZONES[locale]);
    await page.open(query(demo, step, locale, bar));
    for (const [width, height] of SIZES) {
      await page.size(width, height);
      await settle();
      faults.push(...(await page.run(measure)).map((one) => `${demo} ${step} ${locale} ${width}x${height} ${bar}: ${one}`));
    }
    faults.push(...page.errors().map((one) => `${demo} ${step} ${locale} ${bar}: ${one}`));
  }
  assert.deepEqual(faults, []);
});

test("on every page of connecting nothing is wider than its place, and the buttons are in sight", async () => {
  const faults: string[] = [];
  await page.size(1280, 800);
  await page.open("connect=start&bar=on");
  const states = await page.run(() => [...document.querySelectorAll<HTMLSelectElement>(".preview-bar select")].map((one) => [...one.options].map((option) => option.value)).find((all) => all.includes("paste-busy"))!.filter((one) => one !== "none"));
  assert.ok(states.length > 20);
  for (const state of states) for (const locale of LOCALES) {
    await page.open(`connect=${state}&locale=${locale}&bar=off`);
    for (const [width, height] of SIZES) {
      await page.size(width, height);
      await settle();
      const found = await page.run(() => {
        const wide = [...document.querySelectorAll<HTMLElement>(".connect *")].filter((one) => !(one instanceof SVGElement) && one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).display !== "inline" && !one.matches(".way-word, input")).map((one) => `wide ${one.tagName} ${one.className} ${one.textContent!.slice(0, 40)}`);
        const hidden = [...document.querySelectorAll<HTMLElement>(".connect-actions .button")].filter((one) => {
          const { left, top, right, bottom } = one.getBoundingClientRect();
          return left < 0 || top < 0 || right > innerWidth || bottom > innerHeight || !one.contains(document.elementFromPoint((left + right) / 2, (top + bottom) / 2));
        }).map((one) => `out of sight: ${one.textContent}`);
        return [...wide, ...hidden];
      });
      faults.push(...found.map((one) => `${state} ${locale} ${width}x${height}: ${one}`));
    }
    faults.push(...page.errors().map((one) => `${state} ${locale}: ${one}`));
  }
  assert.deepEqual([...new Set(faults)], []);
});

test("on the pages of connecting text is large, what is pressed is easy to hit, and the steps for a token need no scrolling", async () => {
  const faults: string[] = [];
  await page.size(1280, 800);
  await page.open("connect=start&bar=on");
  const states = await page.run(() => [...document.querySelectorAll<HTMLSelectElement>(".preview-bar select")].map((one) => [...one.options].map((option) => option.value)).find((all) => all.includes("paste-busy"))!.filter((one) => !["none", "own-map"].includes(one)));
  assert.ok(states.includes("own-late"));
  for (const state of states) for (const locale of LOCALES) {
    await page.open(`connect=${state}&demo=open-table&step=2&locale=${locale}&bar=off`);
    await settle();
    const found = await page.run(() => {
      const hasText = (one: Element): boolean => [...one.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim() !== "");
      const small = [...document.querySelectorAll(".connect *, .own-unknown :not(.button, .button *)")].filter((one) => hasText(one) && parseFloat(getComputedStyle(one).fontSize) < 16).map((one) => `small: ${one.textContent!.slice(0, 30)}`);
      const low = [...document.querySelectorAll(".connect .button, .connect input:not([type=radio]), .connect label:has(input[type=radio])")].filter((one) => one.getBoundingClientRect().height < 44).map((one) => `low: ${one.textContent}`);
      return [...small, ...low];
    });
    const isScrolled = state.startsWith("make-") && await page.run(() => [...document.querySelectorAll(".lead, .connect-aside")].some((one) => one.scrollHeight > one.clientHeight + 1));
    if (state.startsWith("paste") && await page.run(() => document.activeElement?.tagName !== "INPUT")) found.push("the cursor is not in the field");
    faults.push(...[...found, ...(isScrolled ? ["it has to be scrolled"] : [])].map((one) => `${state} ${locale}: ${one}`));
  }
  assert.deepEqual([...new Set(faults)], []);
});

test("what was wrong in an old picture is in sight without scrolling, and the picture itself is gone", async () => {
  const faults: string[] = [];
  const named = new Set<string>();
  for (const { demo, step } of scenes()) for (const locale of LOCALES) {
    await page.open(`connect=own-late&demo=${demo}&step=${step}&locale=${locale}&bar=off`);
    await page.size(960, 640);
    await settle();
    const found = await page.run(() => [
      ...[...document.querySelectorAll(".lead, .connect-aside")].filter((one) => one.scrollHeight > one.clientHeight + 1 || one.scrollWidth > one.clientWidth + 1).map((one) => `${one.className} has to be scrolled`),
      ...(document.querySelector(".stage, .home") ? ["the map stays"] : []),
    ]);
    if (await page.run(() => document.querySelectorAll(".connect-aside li").length > 0)) named.add(`${demo} ${step} ${locale}`);
    faults.push(...[...found, ...page.errors()].map((one) => `${demo} ${step} ${locale}: ${one}`));
  }
  assert.deepEqual(faults, []);
  for (const locale of LOCALES) assert.ok(named.has(`open-table 2 ${locale}`), `${locale}: an open table is named`);
});

test("whatever is opened fits, and fades only while something follows", async () => {
  const faults: string[] = [];
  const lasts = new Map(scenes().map((one) => [one.demo, one]));
  for (const { demo, step } of lasts.values()) for (const [locale, width, height] of [["ko", 960, 640], ["en", 1280, 800]] as const) {
    await page.size(width, height);
    await page.zone(ZONES[locale]);
    await page.open(query(demo, step, locale, "play"));
    const keys = await page.run(() => ["guide", "table", "earlier", "monitor", ...[...document.querySelectorAll<HTMLElement>(".flow-place, .flow-group")].map((one) => one.dataset["focus"]!), document.querySelector<SVGElement>(".flow-roads path")!.dataset["focus"]!]);
    const press = (key: string): boolean => {
      const target = document.querySelector(`[data-focus="${key}"]:not([data-hidden="true"])`);
      target?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
      return target !== null;
    };
    for (const key of keys) {
      if (!await page.run(press, key)) continue;
      await settle();
      const found = await page.run(measure);
      await page.run(() => { document.querySelector(".sheet-scroll")?.scrollTo(0, 1e6); });
      await settle();
      const atEnd = (await page.run(measure)).filter((one) => one.startsWith("sheet"));
      faults.push(...[...found, ...atEnd].map((one) => `${demo} ${step} ${locale} ${width}x${height} ${key}: ${one}`));
      await page.run(press, key);
    }
    faults.push(...page.errors().map((one) => `${demo} ${step} ${locale}: ${one}`));
  }
  assert.deepEqual([...new Set(faults)], []);
});

test("a place is opened, scrolled and closed with the keyboard, and the focus comes back", async () => {
  await page.size(960, 640);
  await page.open(query("deploy-regression", 4, "ko"));
  const focused = (): Promise<string> => page.run(() => (document.activeElement as HTMLElement).dataset["focus"] ?? document.activeElement!.className ?? "");
  let tries = 0;
  while (!(await focused()).startsWith("place functions")) {
    assert.ok((tries += 1) < 60, "the place cannot be reached with Tab");
    await page.key("Tab", "Tab", 9);
  }
  assert.ok(await page.run(() => Number.parseFloat(getComputedStyle(document.activeElement!).outlineWidth) >= 2 || getComputedStyle(document.activeElement!.querySelector(".flow-name")!).outlineStyle !== "none"), "no ring");
  const place = await focused();
  await page.key("Enter", "Enter", 13);
  await settle();
  assert.ok(await page.run(() => document.querySelector(".sheet")!.contains(document.activeElement)));
  await page.key("End", "End", 35);
  await page.run(() => new Promise((done) => { setTimeout(done, 500); }));
  assert.ok(await page.run(() => document.querySelector(".sheet-scroll")!.scrollTop > 0));
  await page.key("Escape", "Escape", 27);
  assert.equal(await focused(), place);
});

test("in six still pictures every road with traffic shows its dot, at least 6 px wide", async () => {
  await page.size(1280, 800);
  for (const { demo, step } of [{ demo: "deploy-regression", step: 4 }, { demo: "traffic-surge", step: 3 }, { demo: "all-places", step: 1 }]) {
    await page.open(query(demo, step, "ko", "play"));
    const signs = await page.run(() => document.querySelectorAll(".road-sign:not([data-shared]):not([data-sign='unknown'])").length);
    for (let still = 0; still < 6; still += 1) {
      const seen = await page.run(() => [...document.querySelectorAll<HTMLElement>(".bead")].filter((one) => one.offsetWidth >= 6 && Number(getComputedStyle(one).opacity) > 0.5).length);
      assert.equal(seen, signs, `${demo} ${step}, picture ${still + 1}`);
      await page.run(() => new Promise((done) => { setTimeout(done, 500); }));
    }
  }
});

test("at 200 % nothing is wider than the window, and all of it can be reached by scrolling", async () => {
  await page.size(640, 400);
  for (const { demo, step } of [{ demo: "deploy-regression", step: 4 }, { demo: "open-table", step: 3 }, { demo: "traffic-surge", step: 3 }]) for (const locale of LOCALES) {
    await page.open(query(demo, step, locale));
    const { reach, parts, labels, signs } = await page.run(() => {
      const frame = document.querySelector(".home-frame")!;
      const bottom = frame.scrollHeight;
      return {
        reach: [frame.scrollWidth <= innerWidth, document.documentElement.scrollWidth <= innerWidth],
        parts: [".band", ".stage", ".strip"].every((one) => document.querySelector(one)!.getBoundingClientRect().bottom <= bottom + 1),
        labels: document.querySelectorAll(".road-label[data-tone='failing'], .road-label[data-tone='slow']").length, signs: document.querySelectorAll(".road-sign:is([data-sign='failing'], [data-sign='slow'])").length,
      };
    });
    assert.deepEqual(reach, [true, true]);
    assert.ok(parts);
    assert.ok(labels >= signs, `${demo}: a road in trouble has lost its words`);
    for (const key of ["monitor", "place database"]) {
      await page.run((start) => { [...document.querySelectorAll<HTMLElement>("[data-focus]")].find((one) => one.dataset["focus"]!.startsWith(start))!.click(); }, key);
      await settle();
      const [top, bottom] = await page.run(() => { const box = document.querySelector("#sheet-title")!.getBoundingClientRect(); return [box.top, box.bottom]; });
      assert.ok(top! >= 0 && bottom! <= 400, `${demo}: ${key} opens where nobody sees it`);
    }
  }
});
