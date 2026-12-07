import { useNav } from "../lib/nav";

/** Shared empty/error state for detail pages whose subject is gone (e.g. folder removed). */
export default function NotFound({ what, error }: { what: string; error?: string | null }) {
  const { back, canBack } = useNav();
  return (
    <div className="flex h-full min-h-64 flex-col items-center justify-center gap-2 p-6 text-center">
      <h2 className="text-2xl font-bold">{error ? `Couldn't load ${what}` : `${what} not found`}</h2>
      <p className="text-neutral-400">{error ?? "It may have been removed from your library."}</p>
      {canBack && (
        <button onClick={back} className="mt-2 rounded-full bg-white px-4 py-2 text-sm font-bold text-black hover:scale-105">
          Go back
        </button>
      )}
    </div>
  );
}
