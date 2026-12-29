"use client";

import { useEffect, useState, useSyncExternalStore } from "react";

import { isDesktop, macSummonShortcutStatus } from "../desktop/bridge";

const noSubscription = () => () => undefined;
export const MAC_SUMMON_LABEL = "Control + Shift + N";

export function isMacKeyboard(): boolean {
  return typeof navigator !== "undefined" && /Mac/.test(navigator.platform);
}

export function useMacKeyboard(): boolean {
  return useSyncExternalStore(noSubscription, isMacKeyboard, () => false);
}

/** Screen Coach uses native shortcuts; the Mac notebook's Control+Option gesture is disabled. */
export function ScreenCoachShortcutHelp() {
  const mac = useMacKeyboard();
  return (
    <>
      Hold <kbd>{mac ? "Control + Shift + Space" : "Ctrl+Alt"}</kbd>, speak, then release to ask.
      You can also click the island microphone.
    </>
  );
}

/** Registration is native and may fail if another app owns the shortcut. */
export function SummonShortcutHelp() {
  const mac = useMacKeyboard();
  const [status, setStatus] = useState<boolean | null>();
  useEffect(() => {
    if (!mac) return;
    let current = true;
    void macSummonShortcutStatus().then((ready) => {
      if (current) setStatus(ready);
    });
    return () => {
      current = false;
    };
  }, [mac]);
  if (!mac)
    return (
      <>
        Hold <kbd>Ctrl+Alt</kbd> in a notebook, speak, then let go to ask.
      </>
    );
  if (!isDesktop()) return <>Tap the neb dot in your notebook to ask Neb.</>;
  if (status === undefined) return <>Checking the Mac shortcut…</>;
  if (status === null)
    return (
      <>
        This window cannot check whether the Mac shortcut is available. Use{" "}
        <kbd aria-label="Control Shift N">{MAC_SUMMON_LABEL}</kbd> to summon Neb, or Ask Neb in the
        menu bar.
      </>
    );
  if (status === false)
    return (
      <>
        The Mac shortcut is unavailable. Use Ask Neb in the menu bar, or tap the neb dot in your
        notebook.
      </>
    );
  return (
    <>
      <kbd aria-label="Control Shift N">{MAC_SUMMON_LABEL}</kbd> (⌃⇧N): Open Neb from any app and
      ask in your notebook. Neb must be running. You can also tap the neb dot.
    </>
  );
}
