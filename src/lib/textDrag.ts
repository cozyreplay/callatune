/**
 * App-wide text dragging, in one of two modes (the "dragText" setting):
 * - on: text can't be selected; click-and-drag picks it up as a floating label, like Spotify.
 * - off: text selects normally, and a selection can then be dragged or copied.
 *
 * Dragging is built on pointer events, not native drag and drop, so that we control the cursor and
 * where the label sits (a native drag adds system icons). Native drags are blocked.
 * An element can set `data-drag-label` to choose what dragging it (or anything inside it) carries.
 */
import { useEffect } from "react";

/** Movement beyond this many pixels is a drag, not a click. */
const SLOP = 4;

/** True when the point is over text written directly inside `el` (not just its empty space). */
export function isOverText(el: Element, x: number, y: number): boolean {
  const range = document.createRange();
  return Array.from(el.childNodes).some((node) => {
    if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) return false;
    range.selectNodeContents(node);
    return Array.from(range.getClientRects()).some(
      (r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom,
    );
  });
}

/** True when the point is on the highlighted part of the current selection. */
export function isOverSelection(x: number, y: number): boolean {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed) return false;
  return Array.from({ length: selection.rangeCount }, (_, i) => selection.getRangeAt(i)).some((range) =>
    Array.from(range.getClientRects()).some((r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom),
  );
}

const TEXT_FIELD = "textarea, input:is(:not([type]), [type='text'], [type='search'])";
const NOT_DRAGGABLE = "input, textarea, select, [contenteditable='true'], :disabled";

export interface DragHooks {
  /**
   * Called as the pointer moves (and while auto-scrolling), with the element under it. Returns
   * whether releasing there would do something. Without this, only text fields accept the label.
   */
  move?: (under: Element | null) => boolean;
  /** Show the "no" cursor wherever releasing would do nothing, as Spotify does. */
  noSymbol?: boolean;
  /** Released over `under`. Without this, the label is typed into a text field if dropped on one. */
  drop?: (under: Element | null) => void;
  /** The drag is over, whether it dropped or was cancelled. */
  end?: () => void;
  /** Scrolls when the label is held near its top or bottom edge. */
  scroller?: HTMLElement | null;
  /** A press released without dragging. */
  tap?: () => void;
}

/** Cancels the press or drag in progress. */
let cancelCurrent: (() => void) | null = null;

/** Distance from the cursor's hot spot to the label: just clear of the "no" symbol centred on it. */
const OFFSET = { x: 12, y: 4 };
/** Height of the auto-scroll zones, and the most they move per frame. */
const EDGE = 80;
const SPEED = 14;

function typeInto(field: HTMLInputElement | HTMLTextAreaElement, text: string) {
  if (field.disabled || field.readOnly) return;
  field.focus();
  // Unlike assigning `value`, this goes through the normal input event React listens to.
  document.execCommand("insertText", false, text);
}

/** Stops the click the browser fires when a drag is released on the element it started on. */
function swallowClick() {
  const stop = (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
  };
  window.addEventListener("click", stop, true);
  setTimeout(() => window.removeEventListener("click", stop, true), 0);
}

/**
 * Watches a mouse press; once it moves, a label carrying `label` follows the cursor until release.
 * Replaces any drag already pending for this press, so a component can take over the default one.
 */
export function beginDrag(press: { clientX: number; clientY: number }, label: string, hooks: DragHooks = {}) {
  cancelCurrent?.();
  const origin = { x: press.clientX, y: press.clientY };
  let point = origin;
  let pill: HTMLElement | null = null;
  let frame = 0;

  const under = () => document.elementFromPoint(point.x, point.y);
  const hover = () => {
    const target = under();
    const accepts = hooks.move ? hooks.move(target) : !!target?.closest(TEXT_FIELD);
    document.documentElement.classList.toggle("drag-blocked", !!hooks.noSymbol && !accepts);
  };
  const place = () => {
    if (!pill) return;
    const x = Math.min(point.x + OFFSET.x, window.innerWidth - pill.offsetWidth - 4);
    const y = Math.min(point.y + OFFSET.y, window.innerHeight - pill.offsetHeight - 4);
    pill.style.transform = `translate(${x}px, ${y}px)`;
  };
  const autoScroll = () => {
    const box = hooks.scroller?.getBoundingClientRect();
    if (box) {
      const up = box.top + EDGE - point.y;
      const down = point.y - (box.bottom - EDGE);
      const amount = up > 0 ? -Math.min(up / EDGE, 1) : down > 0 ? Math.min(down / EDGE, 1) : 0;
      if (amount) {
        hooks.scroller!.scrollTop += amount * SPEED;
        hover();
      }
    }
    frame = requestAnimationFrame(autoScroll);
  };

  const finish = () => {
    window.removeEventListener("pointermove", onMove, true);
    window.removeEventListener("pointerup", onUp, true);
    window.removeEventListener("pointercancel", finish, true);
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("blur", finish);
    cancelAnimationFrame(frame);
    cancelCurrent = null;
    if (pill) {
      pill.remove();
      pill = null;
      document.documentElement.classList.remove("dragging", "drag-blocked");
      hooks.end?.();
    }
  };
  const onMove = (e: PointerEvent) => {
    if (!(e.buttons & 1)) return finish(); // released somewhere we didn't hear about
    point = { x: e.clientX, y: e.clientY };
    if (!pill) {
      if (Math.hypot(point.x - origin.x, point.y - origin.y) <= SLOP) return;
      pill = document.createElement("div");
      pill.className = "drag-pill";
      pill.textContent = label;
      document.body.appendChild(pill);
      document.documentElement.classList.add("dragging");
      if (hooks.scroller) frame = requestAnimationFrame(autoScroll);
    }
    place();
    hover();
  };
  const onUp = (e: PointerEvent) => {
    if (e.button !== 0) return;
    if (!pill) {
      hooks.tap?.();
      return finish();
    }
    point = { x: e.clientX, y: e.clientY };
    const target = under();
    swallowClick();
    if (hooks.drop) hooks.drop(target);
    else {
      const field = target?.closest<HTMLInputElement | HTMLTextAreaElement>(TEXT_FIELD);
      if (field) typeInto(field, label);
    }
    finish();
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    if (pill) swallowClick();
    finish();
  };

  window.addEventListener("pointermove", onMove, true);
  window.addEventListener("pointerup", onUp, true);
  window.addEventListener("pointercancel", finish, true);
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("blur", finish);
  cancelCurrent = finish;
}

/** What a press at this point would pick up, or null if there is nothing to drag there. */
function findLabel(target: Element, x: number, y: number): string | null {
  if (target.closest(NOT_DRAGGABLE)) return null;
  const el =
    target.closest<HTMLElement>("[data-drag-label]") ??
    (target instanceof HTMLElement && isOverText(target, x, y) ? target : null);
  return (el?.dataset.dragLabel ?? el?.textContent)?.trim() || null;
}

function spotifyDrag(): () => void {
  const onPointerDown = (e: PointerEvent) => {
    cancelCurrent?.();
    if (e.button !== 0 || e.pointerType !== "mouse" || !(e.target instanceof Element)) return;
    const label = findLabel(e.target, e.clientX, e.clientY);
    if (label) beginDrag(e, label, { noSymbol: true });
  };
  document.addEventListener("pointerdown", onPointerDown, true);
  return () => {
    cancelCurrent?.();
    document.removeEventListener("pointerdown", onPointerDown, true);
  };
}

/**
 * Ordinary selection, plus dragging what is selected. Selecting text that sits on a button or link
 * must also not "click" it on release.
 */
function normalSelection(): () => void {
  let start = { x: 0, y: 0 };
  const onPointerDown = (e: PointerEvent) => {
    cancelCurrent?.();
    start = { x: e.clientX, y: e.clientY };
    if (e.button !== 0 || e.pointerType !== "mouse" || e.shiftKey) return;
    if (e.target instanceof Element && e.target.closest(NOT_DRAGGABLE)) return;
    if (!isOverSelection(e.clientX, e.clientY)) return;
    // Keep the highlight while it is being carried; a plain click still clears it.
    e.preventDefault();
    const selection = window.getSelection()!;
    beginDrag(e, selection.toString(), { tap: () => selection.removeAllRanges() });
  };
  const onClick = (e: MouseEvent) => {
    if (e.detail === 0) return; // keyboard activation
    if (Math.hypot(e.clientX - start.x, e.clientY - start.y) <= SLOP) return;
    if (window.getSelection()?.isCollapsed !== false) return;
    e.preventDefault();
    e.stopPropagation();
  };
  document.addEventListener("pointerdown", onPointerDown, true);
  document.addEventListener("click", onClick, true);
  return () => {
    cancelCurrent?.();
    document.removeEventListener("pointerdown", onPointerDown, true);
    document.removeEventListener("click", onClick, true);
  };
}

export function useTextDrag(spotifyStyle: boolean) {
  useEffect(() => {
    const mode = spotifyStyle ? "drag-text" : "select-text";
    document.documentElement.classList.add(mode);
    if (spotifyStyle) window.getSelection()?.removeAllRanges();
    const stop = spotifyStyle ? spotifyDrag() : normalSelection();
    const blockNative = (e: DragEvent) => e.preventDefault();
    document.addEventListener("dragstart", blockNative);
    return () => {
      document.removeEventListener("dragstart", blockNative);
      document.documentElement.classList.remove(mode);
      stop();
    };
  }, [spotifyStyle]);
}
