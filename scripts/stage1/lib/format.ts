// 번역 키와 값으로 문장을 만든다. 화면, 알림, 시안이 같은 규칙을 쓴다.
// 이 파일은 시안(HTML)에도 그대로 들어가므로 Node 전용 기능을 쓰지 않는다.

import type { Message, MessageParam } from "../../../docs/stage1/contracts/common.ts";

export type Text = string | { by: string; one: string; other: string };
export type Texts = Record<string, Text>;

export interface FormatContext {
  locale: "ko" | "en";
  texts: Texts;
  /** 노드 ID를 이름으로 바꾼다. */
  nodeName: (id: string) => string;
  timeZone?: string;
}

const GIB = 1024 ** 3;
const MIB = 1024 ** 2;

function trim(value: number, digits: number): string {
  return String(Number(value.toFixed(digits)));
}

function plural(value: number, one: string, many: string): string {
  return `${value} ${value === 1 ? one : many}`;
}

/** 초를 큰 단위 두 개까지만 적는다. */
function duration(seconds: number, locale: "ko" | "en"): string {
  const units: [number, string, string, string][] = [
    [86400, "일", "day", "days"], [3600, "시간", "hour", "hours"], [60, "분", "minute", "minutes"], [1, "초", "second", "seconds"],
  ];
  const first = units.findIndex(([size]) => seconds >= size);
  if (first < 0) return locale === "ko" ? "0초" : "0 seconds";
  let rest = Math.round(seconds);
  const parts: string[] = [];
  for (const [size, ko, one, many] of units.slice(first, first + 2)) {
    const amount = Math.floor(rest / size);
    rest -= amount * size;
    if (amount > 0) parts.push(locale === "ko" ? `${amount}${ko}` : plural(amount, one, many));
  }
  return parts.join(" ");
}

function bytes(value: number): string {
  return value >= GIB ? `${trim(value / GIB, 1)}GB` : `${Math.round(value / MIB)}MB`;
}

export function formatParam(param: MessageParam, context: FormatContext): string {
  const { locale } = context;
  const ko = locale === "ko";
  switch (param.type) {
    case "text": return param.value;
    // 요청이 뜸하면 분당 0.2건처럼 작다. 0으로 보이지 않게 1보다 작은 수는 소수 한 자리까지 적는다.
    case "count": return Number(param.value.toFixed(param.value < 1 ? 1 : 0)).toLocaleString(ko ? "ko-KR" : "en-US");
    case "percent": return `${trim(param.value * 100, param.value < 0.1 ? 1 : 0)}%`;
    case "times": return `${trim(param.value, 1)}${ko ? "배" : "×"}`;
    case "ms": return param.value >= 1000 ? `${trim(param.value / 1000, 1)}${ko ? "초" : " s"}` : `${Math.round(param.value)}${ko ? "밀리초" : " ms"}`;
    case "bytes": return bytes(param.value);
    case "days": return ko ? `${Math.floor(param.value)}일` : plural(Math.floor(param.value), "day", "days");
    case "duration": return duration(param.value, locale);
    case "time": return new Intl.DateTimeFormat(ko ? "ko-KR" : "en-US", { hour: "numeric", minute: "2-digit", timeZone: context.timeZone }).format(new Date(param.value));
    case "node": return context.nodeName(param.value);
    case "message": return formatMessage(param.value, context);
    case "term": return textOf(`term.${param.value}`, context.texts, {});
  }
}

function textOf(key: string, texts: Texts, params: Record<string, MessageParam>): string {
  const text = texts[key];
  if (text === undefined) throw new Error(`번역이 없는 키: ${key}`);
  if (typeof text === "string") return text;
  return params[text.by]?.value === 1 ? text.one : text.other;
}

export function formatMessage(message: Message, context: FormatContext): string {
  const params = message.params ?? {};
  return textOf(message.key, context.texts, params).replace(/\{(\w+)\}/g, (_, name: string) => {
    const param = params[name];
    if (!param) throw new Error(`${message.key}: 값이 없는 자리 {${name}}`);
    return formatParam(param, context);
  });
}

export function placeholders(text: Text): string[] {
  const all = typeof text === "string" ? text : `${text.one} ${text.other}`;
  return [...new Set([...all.matchAll(/\{(\w+)\}/g)].map((match) => match[1]!))].sort();
}
