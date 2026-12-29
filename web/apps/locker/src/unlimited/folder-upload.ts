import type { LockerUploadCandidate } from "@/types";
import {
    folderNameOfPath,
    membershipPaths,
    type FolderPath,
} from "./folder-paths";

/**
 * Point uploads at folders: the directories a file came with, below `into`.
 * The upload then finds or creates the collections by these names.
 */
export const intoFolder = (
    items: LockerUploadCandidate[],
    into: FolderPath,
): LockerUploadCandidate[] =>
    items.map((item) => {
        const directories = (item.relativePath ?? "")
            .split("/")
            .slice(0, -1)
            // A slash is the only thing a folder name cannot contain.
            .map((name) => name.trim())
            .filter((name) => name !== "");
        const path = [...into, ...directories];
        return {
            ...item,
            suggestedCollectionNames: membershipPaths(
                path.length ? [path] : [],
            ).map(folderNameOfPath),
        };
    });
