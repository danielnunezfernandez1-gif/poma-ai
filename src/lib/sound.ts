import { api, isTauriRuntime } from "./tauri";

const dataUrlCache = new Map<string, string>();

/** Soft built-in dual-tone chime using Web Audio API (zero binary overhead). */
export function playDefaultChime(): void {
  try {
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const now = ctx.currentTime;

    const playTone = (freq: number, start: number, duration: number, peak: number) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, start);
      gain.gain.setValueAtTime(0.0001, start);
      gain.gain.exponentialRampToValueAtTime(peak, start + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, start + duration);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(start);
      osc.stop(start + duration + 0.02);
    };

    // Pleasant emerald two-note harmonic chime (C6 -> E6)
    playTone(1046.5, now, 0.22, 0.16);
    playTone(1318.5, now + 0.12, 0.34, 0.14);

    window.setTimeout(() => {
      void ctx.close().catch(() => {});
    }, 700);
  } catch {
    // Audio playback blocked or unavailable
  }
}

export async function playNotificationSound(
  mode?: string | null,
  storedPath?: string | null
): Promise<void> {
  const effective = (mode || "default").toLowerCase();
  if (effective === "off") return;

  if (effective === "custom" && storedPath && isTauriRuntime()) {
    try {
      let url = dataUrlCache.get(storedPath);
      if (!url) {
        url = await api.loadSoundDataUrl(storedPath);
        dataUrlCache.set(storedPath, url);
      }
      const audio = new Audio(url);
      audio.volume = 0.85;
      await audio.play();
      return;
    } catch {
      // Fallback to default chime if custom file fails
    }
  }

  playDefaultChime();
}
