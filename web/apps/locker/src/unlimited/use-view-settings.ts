import { useCallback, useEffect, useState } from "react";
import { sortKeys, type Sort } from "./folder-sort";

export interface ViewSettings {
    grid: boolean;
    details: boolean;
    sort: Sort;
}

const storageKey = "unlimited.folderSettings";

const defaults: ViewSettings = {
    grid: false,
    details: false,
    sort: { key: "name", descending: false },
};

const stored = (): ViewSettings => {
    try {
        const value = JSON.parse(
            localStorage.getItem(storageKey) ?? "{}",
        ) as Partial<ViewSettings>;
        return {
            grid: value.grid === true,
            details: value.details === true,
            sort:
                value.sort && sortKeys.includes(value.sort.key)
                    ? value.sort
                    : defaults.sort,
        };
    } catch {
        return defaults;
    }
};

/** How the folders are shown, remembered on this device. */
export const useViewSettings = () => {
    const [settings, setSettings] = useState(defaults);

    useEffect(() => setSettings(stored()), []);

    const change = useCallback((changes: Partial<ViewSettings>) => {
        setSettings((current) => {
            const next = { ...current, ...changes };
            localStorage.setItem(storageKey, JSON.stringify(next));
            return next;
        });
    }, []);

    return [settings, change] as const;
};
