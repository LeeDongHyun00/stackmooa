// random-run.ts가 띄우는 일꾼. 받은 일을 하나씩 하고 결과를 돌려준다.

import { parentPort } from "node:worker_threads";
import { checkScene } from "./random-check.ts";
import type { Job } from "./random-run.ts";
import { calmShare } from "./random-steady.ts";

parentPort!.on("message", (job: Job) => {
  parentPort!.postMessage(job.kind === "scene" ? checkScene(job.seed, job.isLate) : calmShare(job.perHour, job.ratio, job.seed));
});
