import { type ReactNode, useCallback, useEffect, useId, useRef, useState } from "react";
import type { AppError, Connection, ServiceSummary } from "../../../docs/stage1/contracts/ipc.ts";
import type { CoverageRow } from "../../../docs/stage1/contracts/screen.ts";
import { Button } from "../../components/Button.tsx";
import { Drawer } from "../../components/Drawer.tsx";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { call, toAppError } from "../../ipc/client.ts";
import { useCommand } from "../lead/useCommand.ts";
import { BlindSpots } from "./BlindSpots.tsx";
import type { Purpose } from "./Connect.tsx";
import { dayText, nameOf, named, type Provider, PROVIDERS } from "./providers.ts";
import { useConnections } from "./useConnections.ts";

/** Asks once more, with everything that is lost, before anything is deleted. The careful answer has the focus. */
function Sure({ title, body, yes, failed, work, onDone, onClose }: { title: string; body: string; yes: string; failed: string; work: () => Promise<unknown>; onDone: () => void; onClose: () => void }) {
  const { t, say } = useSpeech();
  const dialog = useRef<HTMLDialogElement>(null);
  const { error, isBusy, run } = useCommand();
  const id = useId();
  // Rust finishes what it has begun, so the question stays until the outcome is known.
  const isWorking = useRef(false);
  const keep = (): void => { if (!isWorking.current) dialog.current?.close(); };
  const go = (): void => run(async () => {
    isWorking.current = true;
    try {
      await work();
    } finally {
      isWorking.current = false;
    }
    dialog.current?.close();
    onDone();
  });
  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.querySelector("button")?.focus();
  }, []);
  return (
    <dialog ref={dialog} className="connect-sure" aria-labelledby={id} aria-describedby={`${id}-body`} onCancel={(event) => { event.stopPropagation(); if (isWorking.current) event.preventDefault(); }}
      onClose={(event) => { event.stopPropagation(); if (isWorking.current) dialog.current?.showModal(); else onClose(); }}
    >
      <h2 id={id} className="title">{title}</h2>
      <p id={`${id}-body`}>{body}</p>
      {error && <div className="connect-missing" role="alert"><p>{say(error.message)}</p><p>{failed}</p></div>}
      <div className="row"><Button onPress={keep}>{t("connections.keep")}</Button><Button isBusy={isBusy} onPress={go}>{yes}</Button></div>
    </dialog>
  );
}

function stateOf(row: CoverageRow, { t }: ReturnType<typeof useSpeech>): string {
  if (row.missingPermissions.length) return t("connections.coverage.missing", { names: { type: "text", value: row.missingPermissions.join(", ") } });
  if (row.reason) return t(`reason.${row.reason}` as TextKey);
  return t(row.reading === "ok" ? "connections.coverage.read" : "reason.not_checked_yet");
}

function Coverage({ service, onClose }: { service: ServiceSummary; onClose: () => void }) {
  const speech = useSpeech();
  const { t, say } = speech;
  const [rows, setRows] = useState<CoverageRow[] | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  useEffect(() => {
    let isOn = true;
    call("coverage_list", { serviceId: service.id }).then((all) => { if (isOn) setRows(all); }, (why: unknown) => { if (isOn) setError(toAppError(why)); });
    return () => { isOn = false; };
  }, [service.id]);
  return (
    <Drawer title={t("connections.coverage")} onClose={onClose}>
      {error && <p className="connect-missing" role="alert">{say(error.message)}</p>}
      {rows?.length === 0 && <p>{t("connections.coverage.empty")}</p>}
      <dl className="connect-coverage">{rows?.map((row) => <div key={`${row.itemId} ${row.target}`}><dt>{t(`item.${row.itemId}` as TextKey)}</dt><dd className="soft">{stateOf(row, speech)}</dd></div>)}</dl>
    </Drawer>
  );
}

function One({ provider, connection, actions }: { provider: Provider; connection: Connection | undefined; actions: ReactNode }) {
  const { t, locale } = useSpeech();
  const row = useRef<HTMLLIElement>(null);
  // The button that removed the token is gone with it.
  useRescueFocus(connection !== undefined, () => row.current?.querySelector("button")?.focus());
  const isUnused = connection?.status === "ok" && connection.projectCount === 0;
  const line = (): string => {
    if (!connection) return t("connections.none");
    if (connection.status === "expired") return t("connections.expired", named(provider));
    if (connection.status === "invalid") return t("connections.invalid", named(provider));
    if (isUnused) return t("connections.no_project", named(provider));
    return connection.expiresAt ? t("connections.ends", { day: { type: "text", value: dayText(connection.expiresAt, locale) } }) : t("connections.ends_unknown");
  };
  return <li ref={row} data-broken={connection !== undefined && (isUnused || connection.status !== "ok")}><b>{nameOf(provider)}</b><p className="small">{line()}</p><div className="row">{actions}</div></li>;
}

type Opened = { kind: "blind" | "coverage" | "service" } | { kind: "token"; connection: Connection };

/** The part of the settings about the tokens and what they let the app see */
export function Connections({ service, onConnect, onGone }: { service: ServiceSummary; onConnect: (purpose: Purpose) => void; onGone: () => void }) {
  const { t, say } = useSpeech();
  const { all, error, refresh } = useConnections();
  const [opened, setOpened] = useState<Opened | null>(null);
  const close = useCallback(() => setOpened(null), []);
  // Removing both can stop halfway, and then one token is gone already.
  const closeAndRefresh = (): void => { close(); refresh(); };
  const row = (provider: Provider): ReactNode => {
    const connection = all?.find((one) => one.provider === provider);
    const actions = connection
      ? <>{connection.projectCount === 0 && <Button onPress={() => onConnect({ kind: "pick", provider })}>{t("connections.pick", named(provider))}</Button>}<Button onPress={() => onConnect({ kind: "swap", connection })}>{t("connections.swap", named(provider))}</Button><Button onPress={() => setOpened({ kind: "token", connection })}>{t("connections.remove", named(provider))}</Button></>
      : <Button onPress={() => onConnect({ kind: "add", provider })}>{t("connections.add", named(provider))}</Button>;
    return <One key={provider} provider={provider} connection={connection} actions={actions} />;
  };
  return (
    <section className="connections" aria-label={t("connections.title")}>
      <h3 className="title">{t("connections.title")}</h3>
      {error && <p className="connect-missing" role="alert">{say(error.message)}</p>}
      {all && <ul>{PROVIDERS.map(row)}</ul>}
      <div className="row">
        <Button onPress={() => setOpened({ kind: "coverage" })}>{t("connections.coverage")}</Button>
        <Button onPress={() => setOpened({ kind: "blind" })}>{t("connect.blind.open")}</Button>
        <Button onPress={() => setOpened({ kind: "service" })}>{t("connections.remove_all")}</Button>
      </div>
      {opened?.kind === "blind" && <BlindSpots onClose={close} />}
      {opened?.kind === "coverage" && <Coverage service={service} onClose={close} />}
      {opened?.kind === "token" && (
        <Sure title={t("connections.remove.title", named(opened.connection.provider))} body={t("connections.remove.body", named(opened.connection.provider))} yes={t("connections.remove", named(opened.connection.provider))}
          failed={t("connections.remove.failed", named(opened.connection.provider))} work={() => call("connection_remove", { connectionId: opened.connection.id })} onDone={refresh} onClose={close}
        />
      )}
      {opened?.kind === "service" && (
        <Sure title={t("connections.remove_all.title", { name: { type: "text", value: service.name } })} body={t("connections.remove_all.body")} yes={t("connections.remove_all")}
          failed={t("connections.remove_all.failed")} work={() => call("service_remove", { serviceId: service.id })} onDone={onGone} onClose={closeAndRefresh}
        />
      )}
    </section>
  );
}
