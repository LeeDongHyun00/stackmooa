// Rust 타입에서 docs/stage1/contracts를 다시 만든다. 비교만 하는 것은 cargo test가 한다.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const result = spawnSync("cargo", ["test", "--lib", "contracts::"], {
  cwd: fileURLToPath(new URL("../src-tauri/", import.meta.url)),
  env: { ...process.env, STACKMOOA_WRITE_CONTRACTS: "1" },
  stdio: "inherit",
});
process.exitCode = result.status ?? 1;
