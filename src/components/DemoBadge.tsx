import { useSpeech } from "../i18n/texts.ts";

/** Says that what is seen is made up (DM-4). */
export function DemoBadge() {
  return <span className="demo-badge">{useSpeech().t("ui.demo_badge")}</span>;
}
