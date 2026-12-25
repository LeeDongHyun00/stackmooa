// Turns the output of the three test runners into { name: "passed" | "failed" | "skipped" }.
import { readFileSync } from "node:fs";
import { relative } from "node:path";

const unescape = (text) => text.replace(/&(lt|gt|quot|apos|amp|#(\d+)|#x([0-9a-f]+));/gi, (_, name, ten, hex) => (ten ? String.fromCodePoint(+ten) : hex ? String.fromCodePoint(parseInt(hex, 16)) : { lt: "<", gt: ">", quot: '"', apos: "'", amp: "&" }[name]));

/** Two tests with one name would hide each other: the second gets a number. */
function collect(pairs) {
  const all = {};
  for (const [name, state] of pairs) {
    let free = name;
    for (let n = 2; free in all; n++) free = `${name} (${n})`;
    all[free] = state;
  }
  return all;
}

export function fromJunit(file, folder) {
  const text = readFileSync(file, "utf8");
  if (!text.includes("</testsuites>")) throw new Error("the test run was cut off");
  return collect([...text.matchAll(/<testcase ([^>]*?)(\/>|>([\s\S]*?)<\/testcase>)/g)].map(([, head, , body = ""]) => {
    const part = (name) => unescape(new RegExp(`(?:^|\\s)${name}="([^"]*)"`).exec(head)?.[1] ?? "");
    return [`${relative(folder, part("file")).replaceAll("\\", "/")}: ${part("name")}`, /<(failure|error)/.test(body) ? "failed" : body.includes("<skipped") ? "skipped" : "passed"];
  }));
}

export function fromVitest(file, folder) {
  const { testResults } = JSON.parse(readFileSync(file, "utf8"));
  return collect(testResults.flatMap((one) => one.assertionResults.map((test) => [`${relative(folder, one.name).replaceAll("\\", "/")}: ${test.fullName}`, { passed: "passed", failed: "failed" }[test.status] ?? "skipped"])));
}

export function fromCargo(output) {
  const found = collect([...output.matchAll(/^test (.+?)(?: - should panic)? \.\.\. (ok|FAILED|ignored)/gm)].map(([, name, state]) => [name, { ok: "passed", FAILED: "failed", ignored: "skipped" }[state]]));
  const promised = [...output.matchAll(/^test result: .*? (\d+) passed; (\d+) failed; (\d+) ignored/gm)].reduce((sum, [, ...three]) => sum + three.reduce((a, b) => a + Number(b), 0), 0);
  if (Object.keys(found).length !== promised) throw new Error(`cargo counts ${promised} tests, ${Object.keys(found).length} were read`);
  return found;
}
