import type { ReactNode } from "react";

/** Hero block shared by album / artist / playlist / song pages. */
export default function PageHeader({
  cover,
  kind,
  title,
  meta,
  children,
}: {
  cover: ReactNode;
  kind: string;
  /** A string, or a node for inline-editable titles. */
  title: ReactNode;
  meta?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <header className="flex items-end gap-6 bg-gradient-to-b from-neutral-700/60 to-transparent px-6 pb-6 pt-4">
      {cover}
      <div className="flex min-w-0 flex-col gap-3">
        <span className="text-xs font-bold uppercase tracking-wider">{kind}</span>
        <div className="truncate text-4xl font-extrabold leading-tight lg:text-6xl">{title}</div>
        {meta && <div className="flex flex-wrap items-center gap-1 text-sm text-neutral-300">{meta}</div>}
        {children}
      </div>
    </header>
  );
}

/** Dot separator for meta lines. */
export const Dot = () => <span className="text-neutral-500">•</span>;
