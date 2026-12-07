import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

interface Props {
  value: number;
  max: number;
  label: string;
  /** Text for the hover bubble and screen readers. */
  format: (v: number) => string;
  /** The chosen value: on release when dragging, or per key press / wheel notch. */
  onCommit: (v: number) => void;
  /** Called continuously while dragging. */
  onScrub?: (v: number) => void;
  /** The value under an active drag, or null once it ends. */
  onDragChange?: (v: number | null) => void;
  /** Arrow key and wheel increment. */
  step: number;
  wheel?: boolean;
  disabled?: boolean;
  className?: string;
}

/**
 * Horizontal slider built on pointer events. A native range input rounds its value to its step and
 * can report that as a fresh change after release, which left the seek bar stuck on a stale value.
 */
export default function Slider({
  value,
  max,
  label,
  format,
  onCommit,
  onScrub,
  onDragChange,
  step,
  wheel,
  disabled,
  className = "",
}: Props) {
  const [drag, setDrag] = useState<number | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const dragging = useRef(false);

  const clamp = (v: number) => Math.min(Math.max(v, 0), max);
  const percent = (v: number) => (max > 0 ? (clamp(v) / max) * 100 : 0);
  const at = (e: PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    return clamp(((e.clientX - box.left) / box.width) * max);
  };

  const scrub = (v: number) => {
    setDrag(v);
    onDragChange?.(v);
    onScrub?.(v);
  };
  const endDrag = () => {
    dragging.current = false;
    setDrag(null);
    onDragChange?.(null);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (disabled || e.altKey || e.ctrlKey || e.metaKey) return;
    const next = {
      ArrowLeft: value - step,
      ArrowDown: value - step,
      ArrowRight: value + step,
      ArrowUp: value + step,
      Home: 0,
      End: max,
    }[e.key];
    if (next === undefined) return;
    e.preventDefault(); // also tells the global shortcuts this key is taken
    onCommit(clamp(next));
  };

  const shown = drag ?? value;
  const active = drag !== null;

  return (
    <div
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={label}
      aria-disabled={disabled}
      aria-valuemin={0}
      aria-valuemax={Math.round(max)}
      aria-valuenow={Math.round(clamp(shown))}
      aria-valuetext={format(shown)}
      onPointerDown={(e) => {
        if (disabled || e.button !== 0) return;
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        dragging.current = true;
        scrub(at(e));
      }}
      onPointerMove={(e) => {
        if (disabled) return;
        setHover(at(e));
        if (dragging.current) scrub(at(e));
      }}
      onPointerUp={(e) => {
        if (!dragging.current) return;
        const v = at(e);
        endDrag();
        onCommit(v);
      }}
      // Cancelled, or capture taken away (window switch): drop the drag without committing.
      onPointerCancel={endDrag}
      onLostPointerCapture={() => dragging.current && endDrag()}
      onPointerLeave={() => setHover(null)}
      onWheel={(e) => {
        if (!wheel || disabled || e.deltaY === 0) return;
        onCommit(clamp(value - Math.sign(e.deltaY) * step));
      }}
      onKeyDown={onKeyDown}
      className={`group relative flex h-4 touch-none items-center outline-none ${
        disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"
      } ${className}`}
    >
      <div className="h-1 w-full overflow-hidden rounded-full bg-neutral-600">
        <div
          className={`h-full ${active ? "bg-green-500" : "bg-white group-hover:bg-green-500 group-focus-visible:bg-green-500"}`}
          style={{ width: `${percent(shown)}%` }}
        />
      </div>
      {!disabled && (
        <div
          className={`pointer-events-none absolute h-3 w-3 -translate-x-1/2 rounded-full bg-white shadow ${
            active ? "block" : "hidden group-hover:block group-focus-visible:block"
          }`}
          style={{ left: `${percent(shown)}%` }}
        />
      )}
      {!disabled && (drag ?? hover) !== null && (
        <div
          className="pointer-events-none absolute bottom-5 -translate-x-1/2 select-none rounded bg-neutral-800 px-1.5 py-0.5 text-xs tabular-nums text-white shadow-lg"
          style={{ left: `${percent((drag ?? hover)!)}%` }}
        >
          {format((drag ?? hover)!)}
        </div>
      )}
    </div>
  );
}
