// 감시 항목과 점검이 수집 → 저장 → 규칙 → 화면으로 이어지는지 확인하고 표로 만든다.

import type { Collector } from "../../../docs/stage1/contracts/collectors.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import { sourceNames } from "./cross.ts";
import type { Design } from "./load.ts";

export interface TraceRow { id: string; name: string; collect: string[]; store: string[]; rules: string[]; screens: string[] }

function sourcesOf(rule: Rule): string[] {
  return typeof rule.source === "string" ? [rule.source] : Object.values(rule.source);
}

/** 규칙이 이 항목의 값으로 판단하는가 */
function usesItem(rule: Rule, item: string, collectors: Collector[]): boolean {
  if (sourcesOf(rule).includes(item)) return true;
  if (!([...rule.requires, ...(rule.alsoReads ?? [])] as string[]).includes(item)) return false;
  const reads = Object.values(rule.values).flatMap(sourceNames);
  return collectors.some((one) => (one.items as string[]).includes(item) && namesFrom(one).some((name) => reads.includes(name)));
}

function namesFrom(collector: Collector): string[] {
  const { metrics = [], facts = [], events = [], objects = [] } = collector.outputs;
  return [...metrics, ...facts, ...events, ...objects];
}

/** What was seen and read. The map is worked out from it at every reading. */
const MAP_TABLES = ["topology_group", "topology_seen", "topology_read"];

function tablesFor(collectors: Collector[]): string[] {
  const has = (field: "metrics" | "facts" | "events" | "objects" | "topology") => collectors.some((one) => one.outputs[field]);
  return [
    ...(has("metrics") ? ["metric_point"] : []), ...(has("facts") ? ["fact"] : []), ...(has("events") ? ["event"] : []),
    ...(has("objects") ? ["object_set", "inventory_object"] : []), ...(has("topology") ? MAP_TABLES : []),
  ];
}

export function traceRows({ registry, collectors, rules, texts }: Design): { items: TraceRow[]; checks: TraceRow[] } {
  const screens = (names: string[]) => names.map((name) => registry.screens[name as keyof typeof registry.screens].split(/[(.]/)[0]!.trim());
  const items = registry.items.map((item) => {
    const mine = collectors.filter((one) => one.items.includes(item.id));
    return {
      id: item.id, name: String(texts.ko[`item.${item.id}`]), collect: mine.map((one) => one.id), store: tablesFor(mine),
      rules: rules.filter((rule) => usesItem(rule, item.id, collectors)).map((rule) => rule.id), screens: screens(item.screens),
    };
  });
  const checks = registry.checks.map((check) => {
    const mine = rules.filter((rule) => sourcesOf(rule).includes(check.id));
    const reads = new Set(mine.flatMap((rule) => Object.values(rule.values).flatMap(sourceNames)));
    const used = collectors.filter((one) => namesFrom(one).some((name) => reads.has(name)) && one.items.some((id) => check.items.includes(id)));
    return {
      id: check.id, name: String(texts.ko[`item.${check.id}`]), collect: used.map((one) => one.id), store: [...tablesFor(used).filter((name) => !MAP_TABLES.includes(name)), "finding"],
      rules: mine.map((rule) => rule.id), screens: screens(check.screens),
    };
  });
  return { items, checks };
}

export function checkTrace(design: Design): string[] {
  const { items, checks } = traceRows(design);
  return [...items, ...checks].flatMap((row) =>
    (["collect", "store", "rules", "screens"] as const).filter((step) => row[step].length === 0).map((step) => `추적 ${row.id}: ${step} 단계가 비어 있다`));
}

/** 09-traceability.md에 넣을 표 */
export function traceTable(rows: TraceRow[]): string {
  const code = (names: string[]) => names.map((name) => `\`${name}\``).join("<br>");
  const lines = rows.map((row) => `| **${row.id}** ${row.name} | ${code(row.collect)} | ${code(row.store)} | ${code(row.rules)} | ${row.screens.join(", ")} |`);
  return ["| 항목 | 수집(`collectors/`) | 저장(`schema.sql`) | 규칙(`rules/`) | 화면 |", "|---|---|---|---|---|", ...lines].join("\n");
}
