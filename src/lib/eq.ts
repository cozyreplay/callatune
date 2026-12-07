/** Equalizer bands (Hz) and presets. Gains are dB; the order matches the backend (audio/dsp.rs). */
export const EQ_BANDS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const EQ_RANGE = 12;

export const EQ_FLAT: number[] = EQ_BANDS.map(() => 0);

export const EQ_PRESETS: Record<string, number[]> = {
  Flat: EQ_FLAT,
  "Bass boost": [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  "Treble boost": [0, 0, 0, 0, 0, 0, 2, 4, 5, 6],
  "Bass and treble": [5, 4, 2, 0, -1, -1, 0, 2, 4, 5],
  Vocal: [-2, -2, -1, 1, 3, 3, 3, 1, 0, -1],
  Rock: [4, 3, 1, -1, -2, -1, 1, 3, 4, 4],
  Pop: [-1, 1, 3, 4, 3, 0, -1, -1, 1, 2],
  Electronic: [5, 4, 1, 0, -2, 2, 1, 2, 4, 5],
  Acoustic: [3, 3, 2, 1, 2, 2, 3, 3, 2, 1],
  Classical: [3, 2, 1, 1, -1, -1, 0, 2, 2, 3],
  "Late night": [-3, -2, 0, 1, 2, 3, 3, 2, 0, -2],
};

export const bandLabel = (hz: number) => (hz >= 1000 ? `${hz / 1000}k` : String(hz));

export const presetOf = (gains: number[]): string | null =>
  Object.entries(EQ_PRESETS).find(([, g]) => g.every((v, i) => v === gains[i]))?.[0] ?? null;
