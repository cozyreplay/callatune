import { createContext, useContext } from "react";

/**
 * The element that scrolls the main viewport. Virtualized lists inside pages (which have
 * headers above them) scroll against this instead of owning a nested scroller.
 */
export const ScrollContext = createContext<HTMLElement | null>(null);

export const useScroller = () => useContext(ScrollContext);
