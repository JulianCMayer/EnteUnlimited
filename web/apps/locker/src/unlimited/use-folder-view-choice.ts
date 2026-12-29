import { useCallback, useEffect, useState } from "react";

const storageKey = "unlimited.folderView";

/** Whether the folders are shown, remembered on this device. */
export const useFolderViewChoice = () => {
    const [folders, setFolders] = useState(false);

    useEffect(() => {
        setFolders(localStorage.getItem(storageKey) === "1");
    }, []);

    const choose = useCallback((next: boolean) => {
        setFolders(next);
        localStorage.setItem(storageKey, next ? "1" : "0");
    }, []);

    return [folders, choose] as const;
};
