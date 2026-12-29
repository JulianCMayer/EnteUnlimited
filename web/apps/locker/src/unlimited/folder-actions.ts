import { updateItemCollections } from "@/services/collection-membership";
import { createCollection } from "@/services/collections";
import { setItemFolderPaths } from "@/services/items";
import { getCollectionIDsForFile } from "@/services/locker-cache";
import { fetchLockerData } from "@/services/sync/sync";
import type { LockerCollection, LockerItem } from "@/types";
import {
    folderNames,
    nextCollectionIDs,
    type FolderPath,
} from "./folder-paths";

export interface FolderChange {
    item: LockerItem;
    paths: FolderPath[];
}

/**
 * Store new paths on documents and bring their collections in line, creating
 * missing folder collections. The paths are written first: they are the source
 * of truth, and saving them again repairs a half-done change.
 */
export const applyFolderChanges = async (
    changes: FolderChange[],
    collections: LockerCollection[],
    currentUserID: number,
) => {
    const own = collections.filter(
        (collection) =>
            collection.owner.id === currentUserID &&
            collection.type === "folder",
    );
    const nameByID = new Map(own.map(({ id, name }) => [id, name]));
    const idByName = new Map<string, number>();
    for (const { id, name } of [...own].sort((a, b) => a.id - b.id)) {
        if (!idByName.has(name)) idByName.set(name, id);
    }

    const missing = folderNames(changes.flatMap(({ paths }) => paths)).filter(
        (name) => !idByName.has(name),
    );
    for (const name of missing) {
        const id = await createCollection(name);
        idByName.set(name, id);
        nameByID.set(id, name);
    }
    if (missing.length > 0) await fetchLockerData();

    const uncategorized = new Set(
        collections
            .filter((collection) => collection.type === "uncategorized")
            .map(({ id }) => id),
    );

    for (const { item, paths } of changes) {
        await setItemFolderPaths(item.id, paths);
        // A filed document is no longer uncategorized.
        const currentIDs = getCollectionIDsForFile(item.id).filter(
            (id) => paths.length === 0 || !uncategorized.has(id),
        );
        await updateItemCollections(
            item.id,
            nextCollectionIDs({
                currentIDs,
                collectionName: (id) => nameByID.get(id),
                oldPaths: item.folderPaths ?? [],
                newPaths: paths,
                newFolderIDs: folderNames(paths).map((n) => idByName.get(n)!),
            }),
        );
    }
};
