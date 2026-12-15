import { useCallback, useMemo, useSyncExternalStore } from "react";

/** Read the current breakpoint on first render and update with native resize events. */
export function useMediaQuery(query: string): boolean {
  const mediaQuery = useMemo(() => window.matchMedia(query), [query]);
  const subscribe = useCallback(
    (onChange: () => void) => {
      mediaQuery.addEventListener("change", onChange);
      return () => mediaQuery.removeEventListener("change", onChange);
    },
    [mediaQuery],
  );
  const getSnapshot = useCallback(() => mediaQuery.matches, [mediaQuery]);
  return useSyncExternalStore(subscribe, getSnapshot, () => false);
}
