// 곳마다의 그림을 얹은 점토 조각. 흐름도의 돌과 왼쪽 목록이 같은 것을 써서 서로 짝이 보인다.

const ICONS: Record<string, string> = {
  client: "M12 11.5a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7.5 9c.6-4 3.7-6 7.5-6s6.9 2 7.5 6",
  "vercel.site": "M3.5 5h17v14h-17zM3.5 9.5h17",
  "vercel.functions": "m8.5 7-5 5 5 5m7-10 5 5-5 5",
  "supabase.data_api": "M4 8h13m-3.5-3.5L17 8l-3.5 3.5M20 16H7m3.5-3.5L7 16l3.5 3.5",
  "supabase.auth": "M8.5 14.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9Zm4.3-3H21v4m-4-4v3",
  "supabase.storage": "M4 6h6l2 2.5h8V19H4z",
  "supabase.database": "M5 6.5C5 4.8 8 4 12 4s7 .8 7 2.5S16 9 12 9 5 8.2 5 6.5Zm0 0v11C5 19.2 8 20 12 20s7-.8 7-2.5v-11M5 12c0 1.7 3 2.5 7 2.5s7-.8 7-2.5",
};
const DEFAULT_ICON = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16Z";

/** 옆에 늘 이름이 있으므로 스크린리더에는 숨긴다. */
export function Puck({ kind }: { kind: string }) {
  return <span className="puck" aria-hidden="true"><svg viewBox="0 0 24 24"><path d={ICONS[kind] ?? DEFAULT_ICON} /></svg></span>;
}
