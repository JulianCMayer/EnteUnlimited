import { useEffect, useState } from "react";
import { restoreRememberedSession } from "./remember-session";

/**
 * Restore a remembered session before any page looks for the master key.
 * Returns false until that is done. Coming back to the tab counts as a use.
 */
export const useRememberedSession = () => {
    const [isDone, setIsDone] = useState(false);

    useEffect(() => {
        void restoreRememberedSession().then(() => setIsDone(true));

        const handleVisibility = () => {
            if (document.visibilityState === "visible")
                void restoreRememberedSession();
        };
        document.addEventListener("visibilitychange", handleVisibility);
        return () =>
            document.removeEventListener("visibilitychange", handleVisibility);
    }, []);

    return isDone;
};
