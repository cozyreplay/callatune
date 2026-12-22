import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { inflatePlays, type Track } from "../lib/api";
import { useDisplayTitle } from "../lib/settings";

const MAX = 100_000;

/** Developer mode: asks how many fake listens to add to a song. */
export default function InflatePlaysDialog({ track, onClose }: { track: Track; onClose: () => void }) {
  const displayTitle = useDisplayTitle();
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const count = Number(value);
  const valid = Number.isInteger(count) && count >= 1 && count <= MAX;

  useEffect(() => inputRef.current?.focus(), []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !busy && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  const submit = async () => {
    if (!valid || busy) return;
    setBusy(true);
    setError(null);
    try {
      await inflatePlays(track.id, count);
      onClose();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return createPortal(
    <div
      className="fixed inset-0 z-[60] flex items-center justify-center bg-black/70 p-4"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}
    >
      <form
        role="dialog"
        aria-modal="true"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
        className="w-full max-w-sm rounded-lg bg-neutral-800 p-6 shadow-2xl"
      >
        <h3 className="text-xl font-bold">Inflate plays</h3>
        <p className="mt-2 truncate text-sm text-neutral-300">{displayTitle(track.title)}</p>
        <label className="mt-4 block text-sm text-neutral-400">
          How many plays to add (1 – {MAX.toLocaleString()})
          <input
            ref={inputRef}
            type="number"
            min={1}
            max={MAX}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="mt-1 w-full rounded-md bg-neutral-900 px-3 py-2 text-white outline-none ring-1 ring-white/10 focus:ring-green-500"
          />
        </label>
        {error && <p className="mt-3 text-sm text-red-400">{error}</p>}
        <div className="mt-6 flex justify-end gap-3">
          <button
            type="button"
            onClick={onClose}
            disabled={busy}
            className="rounded-full px-5 py-2 text-sm font-bold text-white hover:bg-white/10 disabled:opacity-40"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!valid || busy}
            className="rounded-full bg-green-500 px-5 py-2 text-sm font-bold text-black hover:bg-green-400 disabled:opacity-40"
          >
            Add plays
          </button>
        </div>
      </form>
    </div>,
    document.body,
  );
}
