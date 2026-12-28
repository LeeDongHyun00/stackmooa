import { type ReactNode, useEffect, useRef } from "react";
import type { Settings } from "../../docs/stage1/contracts/ipc.ts";
import { Button } from "../components/Button.tsx";
import { Choice } from "../components/Choice.tsx";
import { Drawer } from "../components/Drawer.tsx";
import { Switch } from "../components/Switch.tsx";
import { useRescueFocus } from "../hooks/useRescueFocus.ts";
import type { SettingsControl } from "../hooks/useSettings.ts";
import type { UpdateControl } from "../hooks/useUpdates.ts";
import { useSpeech } from "../i18n/texts.ts";

interface SettingsDrawerProps {
  version: string;
  control: SettingsControl;
  updates: UpdateControl;
  /** The connections of the service that is watched */
  connections: ReactNode;
  onClose: () => void;
}

export function SettingsDrawer({ version, control, updates, connections, onClose }: SettingsDrawerProps) {
  const { t } = useSpeech();
  const { settings, change, refresh } = control;
  // 자동 실행은 작업 관리자에서도 끌 수 있다. 열 때와 창으로 돌아올 때 다시 읽는다.
  useEffect(() => {
    refresh();
    addEventListener("focus", refresh);
    return () => removeEventListener("focus", refresh);
  }, [refresh]);
  return (
    <Drawer title={t("settings.title")} onClose={onClose}>
      {connections}
      <Choice
        label={t("settings.language")} value={settings.locale} onChange={(value) => change("locale", value)}
        options={[{ value: "ko", label: t("settings.language.ko"), lang: "ko" }, { value: "en", label: t("settings.language.en"), lang: "en" }]}
      />
      <Problem control={control} field="locale" />
      <Choice
        label={t("settings.theme")} value={settings.theme} onChange={(value) => change("theme", value)}
        options={(["system", "light", "dark"] as const).map((value) => ({ value, label: t(`settings.theme.${value}`) }))}
      />
      <Problem control={control} field="theme" />
      <Choice
        label={t("settings.motion")} value={settings.motion} onChange={(value) => change("motion", value)}
        options={(["system", "reduced"] as const).map((value) => ({ value, label: t(`settings.motion.${value}`) }))}
      />
      <Problem control={control} field="motion" />
      <Switch label={t("settings.autostart")} note={t("settings.autostart_note")} isOn={settings.autostart} onChange={(value) => change("autostart", value)} />
      <Problem control={control} field="autostart" />
      <Switch label={t("settings.notifications")} note={t("settings.notifications_note")} isOn={settings.osNotifications} onChange={(value) => change("osNotifications", value)} />
      <Problem control={control} field="osNotifications" />
      <Switch label={t("settings.edge_window")} note={t("settings.edge_window_note")} isOn={settings.edgeWindow} onChange={(value) => change("edgeWindow", value)} />
      <Problem control={control} field="edgeWindow" />
      <VersionBlock version={version} updates={updates} />
    </Drawer>
  );
}

/** 저장하지 못한 까닭을 그 칸 바로 아래에 적는다. */
function Problem({ control, field }: { control: SettingsControl; field: keyof Settings }) {
  const { say } = useSpeech();
  if (control.problem?.field !== field) return null;
  return <p className="problem small" role="alert">{say(control.problem.message)}</p>;
}

function VersionBlock({ version, updates }: { version: string; updates: UpdateControl }) {
  const { t, say } = useSpeech();
  const { ready, look, problem, isInstalling } = updates;
  const section = useRef<HTMLElement>(null);
  useRescueFocus(ready !== null, () => section.current?.focus());
  const status = (): string => {
    if (problem) return say(problem);
    if (look === "checking") return t("update.checking");
    if (ready !== null) return t("update.ready", { version: { type: "text", value: ready } });
    return look === "latest" ? t("update.latest") : "";
  };
  return (
    <section className="version" ref={section} tabIndex={-1} aria-label={t("settings.version", { version: { type: "text", value: version } })}>
      <p>{t("settings.version", { version: { type: "text", value: version } })}</p>
      <output className="small soft">{status()}</output>
      <div className="row">
        <Button isBusy={look === "checking"} onPress={updates.check}>{t("settings.check_update")}</Button>
        {ready !== null && <Button look="main" isBusy={isInstalling} onPress={updates.install}>{t("update.install")}</Button>}
      </div>
    </section>
  );
}
