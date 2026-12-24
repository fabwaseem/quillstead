// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Pause, Play, Stop } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { attempt, setPref, useApp } from "@/app/store";
import { Choice, IconButton } from "@/components/ui/controls";
import { ipc, type Voice } from "@/lib/ipc";
import { pauseReading, readAloud, stopReading, useVoice } from "./voice";

const RATES: [string, string][] = [0.7, 0.85, 1, 1.15, 1.3, 1.5, 1.8, 2.2].map((r) => [String(r), `${r}× speed`]);

export function VoiceBar() {
  const state = useVoice((s) => s.state);
  const p = useApp((s) => s.prefs);
  const [voices, setVoices] = useState<Voice[]>([]);
  const on = state !== "off";
  useEffect(() => {
    if (on && !voices.length) void attempt(ipc.voices()).then((v) => v && setVoices(v));
  }, [on, voices.length]);
  useEffect(() => () => stopReading(), []);
  if (!on) return null;
  const again = () => {
    stopReading();
    setTimeout(() => void readAloud(), 50);
  };
  const voice = voices.find((v) => v.id === p.voice) ?? voices[0];
  return (
    <section
      aria-label="Reading aloud"
      className="flex h-11 shrink-0 items-center justify-center gap-3 border-t border-line bg-raised px-4"
    >
      <IconButton
        icon={state === "paused" ? Play : Pause}
        label={state === "paused" ? "Go on" : "Pause"}
        disabled={state === "loading"}
        side="top"
        onClick={pauseReading}
      />
      <IconButton icon={Stop} label="Stop reading" keys="F8" side="top" onClick={stopReading} />
      <div className="w-64">
        <Choice
          bare
          label="Voice"
          value={voice?.id ?? ""}
          options={voices.map((v) => [v.id, `${v.name} (${v.language})`])}
          onValue={(v) => {
            setPref("voice", v);
            again();
          }}
        />
      </div>
      <div className="w-32">
        <Choice
          bare
          label="Speed"
          value={String(p.rate)}
          options={RATES}
          onValue={(v) => {
            setPref("rate", Number(v));
            again();
          }}
        />
      </div>
      <span className="text-sm text-ink-2">Windows reads this on your computer. Nothing is sent anywhere.</span>
    </section>
  );
}
