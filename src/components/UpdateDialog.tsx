import { useEffect, useRef } from "react";
import type { InstallState, Offer } from "../lib/updates";
import icon from "../../icon/CallaTuneIcon.png";

interface Props {
  offer: Offer;
  install: InstallState;
  onAccept: () => void;
  onClose: () => void;
  onDownloadPage: () => void;
}

/** The "update available" popup: a frosted glass sheet over the app (styles in App.css). */
export default function UpdateDialog({ offer, install, onAccept, onClose, onDownloadPage }: Props) {
  const primary = useRef<HTMLButtonElement>(null);
  const busy = install.step === "downloading" || install.step === "installing";
  const percent = install.step === "downloading" && install.fraction !== null ? Math.round(install.fraction * 100) : null;

  useEffect(() => primary.current?.focus(), [install.step]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !busy && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  return (
    <div className="glass-backdrop">
      <div role="alertdialog" aria-modal="true" aria-labelledby="update-title" className="glass-sheet">
        {offer.example && <span className="glass-badge">Example</span>}
        <img src={icon} alt="" draggable={false} className="glass-icon" />
        <h2 id="update-title" className="glass-title">
          Update Available
        </h2>
        <p className="glass-subtitle">
          CallaTune {offer.version} is ready. You have {offer.currentVersion}.
        </p>
        {offer.notes && <div className="glass-notes">{offer.notes}</div>}

        {busy ? (
          <div className="glass-progress" aria-live="polite">
            <div
              role="progressbar"
              aria-valuenow={percent ?? undefined}
              aria-valuemin={0}
              aria-valuemax={100}
              className="glass-track"
            >
              <div
                className={`glass-fill ${percent === null ? "glass-fill-waiting" : ""}`}
                style={percent === null ? undefined : { width: `${percent}%` }}
              />
            </div>
            <p className="glass-subtitle">
              {install.step === "installing"
                ? "Installing… CallaTune will restart."
                : percent === null
                  ? "Downloading…"
                  : `Downloading… ${percent}%`}
            </p>
          </div>
        ) : (
          <>
            {install.step === "failed" && (
              <p className="glass-error">
                The update couldn't be installed: {install.message}{" "}
                <button onClick={onDownloadPage} className="glass-link">
                  Download it from GitHub
                </button>
              </p>
            )}
            <div className="glass-actions">
              <button onClick={onClose} className="glass-button">
                Later
              </button>
              <button ref={primary} onClick={onAccept} className="glass-button glass-button-primary">
                {install.step === "failed" ? "Try Again" : "Update Now"}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
