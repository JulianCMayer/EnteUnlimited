/**
 * The first prototype kept paths on the document and used one collection per
 * folder name ("Tax", "2026"). Turn those into one collection per folder.
 */
import { clearLegacyFolderPaths } from "@/services/items";
import { fetchLockerData } from "@/services/sync/sync";
import { isLockerItemOwner, type LockerItem } from "@/types";
import {
    currentFolders,
    deleteFolderCollection,
    fileDocuments,
    folderCollections,
    type FolderContext,
} from "./folder-actions";
import {
    folderPathOfName,
    foldersOfDocument,
    membershipPaths,
    samePath,
} from "./folder-paths";

export const needsMigration = (
    items: LockerItem[],
    currentUserID: number | undefined,
) =>
    items.some(
        (item) =>
            !!item.legacyFolderPaths?.length &&
            isLockerItemOwner(item, currentUserID),
    );

export const migrateLegacyFolders = async (context: FolderContext) => {
    const legacy = context.documents.filter((item) =>
        needsMigration([item], context.currentUserID),
    );
    const names = new Set(legacy.flatMap((i) => i.legacyFolderPaths!.flat()));
    const isNameCollection = (path: string[]) =>
        path.length === 1 && names.has(path[0]!);

    const folders = currentFolders(context);
    const changes = legacy.map((item) => ({
        item,
        paths: [
            ...foldersOfDocument(folders, item.collectionIDs).filter(
                (path) => !isNameCollection(path),
            ),
            ...item.legacyFolderPaths!,
        ],
    }));
    await fileDocuments(context, changes);
    for (const item of legacy) await clearLegacyFolderPaths(item.id);
    await fetchLockerData();

    // Remove the single-name collections that are no folder any more.
    const used = membershipPaths(changes.flatMap(({ paths }) => paths));
    const moved = new Set(legacy.map((item) => item.id));
    for (const collection of folderCollections(
        context.collections,
        context.currentUserID,
    )) {
        const path = folderPathOfName(collection.name);
        if (
            isNameCollection(path) &&
            !collection.isShared &&
            !used.some((u) => samePath(u, path)) &&
            collection.items.every((item) => moved.has(item.id))
        ) {
            await deleteFolderCollection(collection);
        }
    }
};
