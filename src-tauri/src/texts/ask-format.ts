// Asks the window's own sentence maker, for the Rust test in format.rs: every message and value of the demo scenes, and values on and near an exact half.

import { readdirSync, readFileSync } from "node:fs";
import type { Label, Message, MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { DemoScenario } from "../../../docs/stage1/contracts/demo.ts";
import { type FormatContext, formatMessage, formatParam, type Texts } from "../../../scripts/stage1/lib/format.ts";

type Names = Record<string, Label>;

const stage1 = new URL("../../../docs/stage1/", import.meta.url);
const read = <Value>(path: string): Value => JSON.parse(readFileSync(new URL(path, stage1), "utf8")) as Value;
const TEXTS: Record<"ko" | "en", Texts> = { ko: read("locales/ko.json"), en: read("locales/en.json") };
const ZONES = [["UTC", 0], ["Asia/Seoul", 9]] as const;

const NUMBERS = [
  0, 0.04, 0.05, 0.25, 0.35, 0.45, 0.5, 0.75, 0.95, 0.99, 1, 1.005, 1.25, 1.45, 1.5, 1.75, 2.25, 2.45, 2.5, 3.5, 9.95, 9.99, 10.5, 59.5, 60, 61, 99.5, 119.7, 999.4, 999.5,
  1000, 1050, 1250, 1350, 3599.6, 3600, 3661, 86399.5, 86400, 90061, 1234567.5, 0.005, 0.015, 0.0725, 0.0995, 0.1, 0.105, 0.125, 0.145, 0.625, 1024 ** 2 * 2.5, 1024 ** 2 * 1023.5, 1024 ** 3, 1024 ** 3 * 1.25, 1024 ** 3 * 2.45,
];
const KINDS = ["count", "percent", "times", "ms", "bytes", "days", "duration"] as const;
const TIMES = ["2026-01-01T00:05:00Z", "2026-01-01T03:00:00Z", "2026-01-01T11:59:59Z", "2026-01-01T12:00:00.500Z", "2026-07-01T15:00:00Z", "2026-07-01T23:59:00Z"];

function messagesIn(value: unknown): Message[] {
  if (typeof value !== "object" || value === null) return [];
  const inside = Object.values(value).flatMap(messagesIn);
  return "key" in value && typeof value.key === "string" && value.key in TEXTS.ko ? [value as Message, ...inside] : inside;
}

function paramsIn(value: unknown): MessageParam[] {
  if (typeof value !== "object" || value === null) return [];
  const inside = Object.values(value).flatMap(paramsIn);
  return "type" in value && "value" in value ? [value as MessageParam, ...inside] : inside;
}

const labelText = (label: Label, texts: Texts): string => ("text" in label ? label.text : String(texts[label.key]));

function ask<Asked>(all: Asked[], names: Names, format: (one: Asked, context: FormatContext) => string, name: "message" | "param"): object[] {
  const once = [...new Map(all.map((one) => [JSON.stringify(one), one])).values()];
  return (["ko", "en"] as const).flatMap((locale) => ZONES.flatMap(([timeZone, hours]) => {
    const nodeName = (id: string): string => (names[id] ? labelText(names[id], TEXTS[locale]) : id);
    return once.map((one) => ({ locale, hours, names, [name]: one, text: format(one, { locale, texts: TEXTS[locale], nodeName, timeZone }) }));
  }));
}

const scenes = readdirSync(new URL("demo/", stage1)).filter((file) => file.endsWith(".json")).map((file) => read<DemoScenario>(`demo/${file}`));
const said = scenes.flatMap(({ title, summary, steps }) => {
  const names: Names = Object.fromEntries(steps.flatMap(({ expected }) => [...expected.groups, ...expected.nodes]).map(({ id, label }) => [id, label]));
  const shown = steps.map(({ caption, expected }) => ({ caption, expected }));
  // A message without the values its text needs is only a label's key.
  const whole = messagesIn([title, summary, shown]).filter((one) => !JSON.stringify(TEXTS.ko[one.key]).includes("{") || one.params);
  return [...ask(whole, names, formatMessage, "message"), ...ask(paramsIn(shown), names, formatParam, "param")];
});
const edges: MessageParam[] = [...KINDS.flatMap((type) => NUMBERS.map((value) => ({ type, value }))), ...TIMES.map((value) => ({ type: "time" as const, value }))];
const offsets = TIMES.map((at) => [at, -new Date(at).getTimezoneOffset()]);

process.stdout.write(JSON.stringify({ said: [...said, ...ask(edges, {}, formatParam, "param")], offsets }));
