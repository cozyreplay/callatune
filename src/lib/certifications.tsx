import { useSettings } from "./settings";

export type CertTier = "gold" | "platinum" | "multi" | "diamond";

/** Plays needed for each tier, lowest first. */
const THRESHOLDS: Record<"song" | "album", Record<CertTier, number>> = {
  song: { gold: 25, platinum: 50, multi: 100, diamond: 500 },
  album: { gold: 10, platinum: 50, multi: 100, diamond: 150 },
};

/** The stricter "Accurate" song thresholds; albums are the same in both modes. */
const ACCURATE_SONG: Record<CertTier, number> = { gold: 50, platinum: 100, multi: 200, diamond: 1000 };

const TIERS: CertTier[] = ["diamond", "multi", "platinum", "gold"];

export interface Certification {
  tier: CertTier;
  label: string;
  /** "2× Platinum" style name, shown in tooltips. */
  full: string;
}

const LABELS: Record<CertTier, string> = {
  gold: "Gold",
  platinum: "Platinum",
  multi: "Multi-Platinum",
  diamond: "Diamond",
};

/**
 * RIAA-style certification for a song (`plays` = listens) or an album. Album plays are counted in
 * whole-album equivalents: every track listen adds 1/trackCount of a play, so ten listens of a
 * twelve-track album's songs (120 track plays) is ten album plays, not a sudden gold.
 */
export function certify(
  kind: "song" | "album",
  plays: number,
  trackCount = 1,
  accurate = false,
): Certification | null {
  const units = kind === "album" ? Math.floor(plays / Math.max(trackCount, 1)) : plays;
  const t = kind === "song" && accurate ? ACCURATE_SONG : THRESHOLDS[kind];
  const tier = TIERS.find((x) => units >= t[x]);
  if (!tier) return null;
  const times = Math.floor(units / t.platinum);
  return {
    tier,
    label: LABELS[tier],
    full: tier === "multi" ? `${times}× Platinum` : LABELS[tier],
  };
}

const STYLES: Record<CertTier, string> = {
  gold: "bg-gradient-to-br from-yellow-200 via-yellow-500 to-amber-600 text-amber-950",
  platinum: "bg-gradient-to-br from-slate-100 via-slate-300 to-slate-400 text-slate-900",
  multi: "bg-gradient-to-br from-slate-100 via-sky-200 to-slate-400 text-slate-900 ring-1 ring-white/70",
  diamond: "bg-gradient-to-br from-cyan-200 via-sky-400 to-indigo-500 text-sky-950 ring-1 ring-white/70",
};

/** A small certification pill; renders nothing when the system is off or the plays fall short. */
export function CertBadge({
  kind,
  plays,
  trackCount,
  className = "",
}: {
  kind: "song" | "album";
  plays: number;
  trackCount?: number;
  className?: string;
}) {
  const { certifications, certAccurate } = useSettings().settings;
  const cert = certifications ? certify(kind, plays, trackCount, certAccurate) : null;
  if (!cert) return null;
  return (
    <span
      title={`${cert.full} • ${plays} play${plays === 1 ? "" : "s"}`}
      className={`inline-flex shrink-0 items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-extrabold uppercase tracking-wide ${STYLES[cert.tier]} ${className}`}
    >
      <svg viewBox="0 0 24 24" className="h-3 w-3 fill-current" aria-hidden>
        <path d="M12 2l2.9 6.9L22 10l-5.5 4.8L18.2 22 12 18.3 5.8 22l1.7-7.2L2 10l7.1-1.1z" />
      </svg>
      {cert.label}
    </span>
  );
}
