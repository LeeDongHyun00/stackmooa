// 업데이트 시험판의 화면. 사람이 누르지 않아도 값을 저장하고, 0.0.1에서는 새 판이 있으면 바로 설치한다.
// 0.0.2는 받아 두기만 한다. "끝낼 때 설치"를 보려는 것이다.
// 옛 판이 저장한 theme을 새 판이 읽었을 때만 motion을 바꾼다. 그래서 DB의 motion이 "읽었다"는 증거가 된다.
const { invoke } = window.__TAURI_INTERNALS__;
const log = (text) => { document.getElementById("log").textContent += `\n${text}`; };
const FIRST = "0.0.1";
const LAST = "0.0.3";
const RETRY_MS = 5000;

async function step(version) {
  const update = await invoke("update_check");
  log(`update_check: ${JSON.stringify(update)}`);
  if (update && version === FIRST) await invoke("update_install");
}

async function main() {
  const start = await invoke("app_start");
  log(`app_start: ${JSON.stringify(start)}`);
  // 어느 판이든 창이 열리면 남는다. run.ts가 창이 열리지 않은 것을 볼 때 쓴다.
  await invoke("settings_set", { change: { locale: "en" } });
  if (start.version === FIRST) await invoke("settings_set", { change: { theme: "dark" } });
  if (start.version === LAST && start.settings.theme === "dark") await invoke("settings_set", { change: { motion: "reduced" } });
  if (start.version === LAST) return;
  for (;;) {
    await step(start.version).catch((error) => log(`오류: ${JSON.stringify(error)}`));
    await new Promise((done) => { setTimeout(done, RETRY_MS); });
  }
}

main().catch((error) => log(`멈춤: ${JSON.stringify(error)}`));
