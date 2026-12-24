// 배포에 쓰는 판단. 파일과 시크릿은 다루지 않는다.

/** latest.json에 적는 이름과, 그 설치 파일의 끝. macOS 파일 하나에 두 칩의 것이 함께 들어 있다. */
const TARGETS: readonly (readonly [target: string, ending: string])[] = [
  ["windows-x86_64", "_x64-setup.exe"],
  ["darwin-aarch64", ".app.tar.gz"],
  ["darwin-x86_64", ".app.tar.gz"],
];

export interface Manifest {
  version: string;
  notes: string;
  pub_date: string;
  platforms: Record<string, { signature: string; url: string }>;
}

export interface Versions {
  tag: string;
  tauri: string;
  npm: string;
  cargo: string;
}

export interface UpdaterConfig {
  pubkey?: string;
  endpoints?: string[];
  requireSignedVersion?: boolean;
  [other: string]: unknown;
}

/** 배포해도 되는지 본다. 돌려준 것이 있으면 배포하지 않는다. repository는 배포하는 저장소(소유자/이름)다. */
export function problems(versions: Versions, updater: UpdaterConfig, repository?: string): string[] {
  const { tag, ...files } = versions;
  const found = Object.entries(files).filter(([, version]) => `v${version}` !== tag).map(([name, version]) => `${name}의 판 ${version}이 태그 ${tag}와 다르다`);
  if (!updater.pubkey) found.push("공개 키(plugins.updater.pubkey)가 비었다");
  const endpoints = updater.endpoints ?? [];
  if (endpoints.length === 0) found.push("업데이트 주소(plugins.updater.endpoints)가 비었다");
  if (endpoints.some((one) => !one.startsWith("https://"))) found.push("업데이트 주소는 https여야 한다");
  // 다른 저장소를 보면 설치한 사람이 새 판을 받지 못한다. 나중에 고칠 길도 없다.
  if (repository) {
    const own = `https://github.com/${repository}/releases/latest/download/latest.json`;
    const others = endpoints.filter((one) => one.toLowerCase() !== own.toLowerCase());
    found.push(...others.map((one) => `업데이트 주소 ${one}이 이 저장소의 ${own}과 다르다`));
  }
  if (!updater.requireSignedVersion) found.push("requireSignedVersion이 켜져 있어야 한다");
  const loose = Object.keys(updater).filter((name) => /^(dangerous|allowDowngrades)/.test(name));
  return [...found, ...loose.map((name) => `배포판에 둘 수 없는 설정이다: ${name}`)];
}

/** signatures는 파일 이름과 그 .sig의 내용. 두 운영체제 가운데 하나라도 없으면 만들지 않는다. */
export function manifest(version: string, base: string, date: Date, signatures: ReadonlyMap<string, string>): Manifest {
  const platforms = TARGETS.map(([target, ending]) => {
    const matches = [...signatures].filter(([name]) => name.endsWith(ending));
    const [only] = matches;
    if (!only || matches.length > 1 || !only[1].trim()) throw new Error(`${target}: ${ending}의 서명이 하나가 아니다(${matches.length}개)`);
    return [target, { signature: only[1].trim(), url: `${base}/${encodeURIComponent(only[0])}` }] as const;
  });
  return { version, notes: "", pub_date: date.toISOString(), platforms: Object.fromEntries(platforms) };
}
