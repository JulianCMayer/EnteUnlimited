import {
    deleteCollectionKeepingFiles,
    updateItemCollections,
} from "@/services/collection-membership";
import { createCollection, renameCollection } from "@/services/collections";
import { getCollectionIDsForFile } from "@/services/locker-cache";
import { fetchLockerData } from "@/services/sync/sync";
import {
    isImportantCollection,
    isUncategorizedCollection,
    type LockerCollection,
    type LockerItem,
} from "@/types";
import {
    addDocument,
    buildFolders,
    folderNameOfPath,
    foldersOfDocument,
    isWithin,
    membershipPaths,
    moveDocument,
    renamePaths,
    samePath,
    type FolderPath,
} from "./folder-paths";

export type Progress = (done: number, total: number) => void;

/** The collections that act as this user's folders. */
export const folderCollections = (
    collections: LockerCollection[],
    currentUserID: number | undefined,
) =>
    collections.filter(
        (collection) =>
            collection.owner.id === currentUserID &&
            !isImportantCollection(collection) &&
            !isUncategorizedCollection(collection),
    );

/**
 * What one user action works on. The steps below keep it up to date, so that
 * several of them can follow each other; pass copies.
 */
export interface FolderContext {
    collections: LockerCollection[];
    currentUserID: number;
    documents: LockerItem[];
    onProgress: Progress;
}

/** Create the collections still missing for `paths`; returns their IDs. */
const ensureFolders = async (context: FolderContext, paths: FolderPath[]) => {
    const own = folderCollections(
        context.collections,
        context.currentUserID,
    ).map(({ id, name }) => ({ id, name }));
    let created = false;
    for (const path of membershipPaths(paths)) {
        const exists = buildFolders(own).some(
            (folder) =>
                folder.collectionIDs.length > 0 && samePath(folder.path, path),
        );
        if (exists) continue;
        const name = folderNameOfPath(path);
        const id = await createCollection(name);
        own.push({ id, name });
        context.collections.push({
            id,
            name,
            type: "folder",
            owner: { id: context.currentUserID },
            sharees: [],
            items: [],
            isShared: false,
        });
        created = true;
    }
    if (created) await fetchLockerData();
    return buildFolders(own);
};

/** Put each document into exactly the given folders. */
export const fileDocuments = async (
    context: FolderContext,
    changes: { item: LockerItem; paths: FolderPath[] }[],
) => {
    const folders = await ensureFolders(
        context,
        changes.flatMap(({ paths }) => paths),
    );
    const folderIDs = new Set(folders.flatMap((f) => f.collectionIDs));
    const uncategorized = new Set(
        context.collections
            .filter(isUncategorizedCollection)
            .map(({ id }) => id),
    );

    for (const [index, { item, paths }] of changes.entries()) {
        context.onProgress(index, changes.length);
        const current = getCollectionIDsForFile(item.id);
        const next = current.filter(
            (id) =>
                !folderIDs.has(id) &&
                !(paths.length > 0 && uncategorized.has(id)),
        );
        for (const path of membershipPaths(paths)) {
            const ids = folders.find((f) => samePath(f.path, path))!;
            next.push(
                ids.collectionIDs.find((id) => current.includes(id)) ??
                    ids.collectionIDs[0]!,
            );
        }
        const unchanged =
            next.length === current.length &&
            next.every((id) => current.includes(id));
        if (!unchanged) await updateItemCollections(item.id, next);
        item.collectionIDs = next;
    }
};

export const currentFolders = ({ collections, currentUserID }: FolderContext) =>
    buildFolders(folderCollections(collections, currentUserID));

export const moveDocuments = async (
    context: FolderContext,
    items: LockerItem[],
    from: FolderPath,
    to: FolderPath,
    keep: boolean,
) => {
    const folders = currentFolders(context);
    const moved = new Set(items.map(({ id }) => id));
    await fileDocuments(
        context,
        // The context's own copies, so that it records what changed.
        context.documents
            .filter(({ id }) => moved.has(id))
            .map((item) => {
                const current = foldersOfDocument(folders, item.collectionIDs);
                return {
                    item,
                    paths: keep
                        ? addDocument(current, to)
                        : moveDocument(current, from, to),
                };
            }),
    );
};

export const createFolder = async (
    context: FolderContext,
    path: FolderPath,
) => {
    await ensureFolders(context, [path]);
};

/** Rename or move a folder with everything below it. */
export const relocateFolder = async (
    context: FolderContext,
    from: FolderPath,
    to: FolderPath,
) => {
    const folders = currentFolders(context);
    if (samePath(from, to)) return;
    if (isWithin(to, from) || folders.some((f) => samePath(f.path, to))) {
        throw new Error("folderExists");
    }

    const renamed = folders
        .filter((folder) => isWithin(folder.path, from))
        .flatMap((folder) =>
            folder.collectionIDs.map((id) => ({
                id,
                name: folderNameOfPath(
                    renamePaths([folder.path], from, to)[0]!,
                ),
            })),
        );
    for (const { id, name } of renamed) {
        await renameCollection(id, name);
        context.collections = context.collections.map((c) =>
            c.id === id ? { ...c, name } : c,
        );
    }

    const changes = context.documents.flatMap((item) => {
        const current = foldersOfDocument(folders, item.collectionIDs);
        return item.ownerID === context.currentUserID &&
            current.some((path) => isWithin(path, from))
            ? [{ item, paths: renamePaths(current, from, to) }]
            : [];
    });
    await fileDocuments(context, changes);
};

/** Remove a folder and those below; its documents move one level up. */
export const removeFolder = async (
    context: FolderContext,
    folder: FolderPath,
) => {
    const folders = currentFolders(context);
    const parent = folder.slice(0, -1);
    const changes = context.documents.flatMap((item) => {
        const current = foldersOfDocument(folders, item.collectionIDs);
        return item.ownerID === context.currentUserID &&
            current.some((path) => isWithin(path, folder))
            ? [{ item, paths: moveDocument(current, folder, parent) }]
            : [];
    });
    await fileDocuments(context, changes);
    await fetchLockerData();

    const ids = new Set(
        folders
            .filter((f) => isWithin(f.path, folder))
            .flatMap((f) => f.collectionIDs),
    );
    for (const collection of context.collections) {
        if (ids.has(collection.id)) await deleteFolderCollection(collection);
    }
    context.collections = context.collections.filter((c) => !ids.has(c.id));
};

/** Put documents that sit in a folder into all the folders above it too. */
export const completeFolders = async (
    context: FolderContext,
    items: LockerItem[],
) => {
    const folders = currentFolders(context);
    await fileDocuments(
        context,
        items.map((item) => ({
            item,
            paths: foldersOfDocument(folders, item.collectionIDs),
        })),
    );
};

/** What it takes to reverse the moves and renames of one action. */
export interface Undo {
    renames: { id: number; name: string }[];
    memberships: { id: number; collectionIDs: number[] }[];
    created: number[];
}

export const undoFor = (
    context: FolderContext,
    collections: LockerCollection[],
    documents: LockerItem[],
): Undo | undefined => {
    const before = new Map(collections.map(({ id, name }) => [id, name]));
    const renames = context.collections.flatMap(({ id, name }) => {
        const old = before.get(id);
        return old !== undefined && old !== name ? [{ id, name: old }] : [];
    });
    const created = context.collections
        .filter(({ id }) => !before.has(id))
        .map(({ id }) => id);
    const memberships = documents.flatMap((item) => {
        const now = context.documents.find(({ id }) => id === item.id);
        return now && now.collectionIDs !== item.collectionIDs
            ? [{ id: item.id, collectionIDs: item.collectionIDs }]
            : [];
    });
    return renames.length || memberships.length || created.length
        ? { renames, memberships, created }
        : undefined;
};

export const applyUndo = async (context: FolderContext, undo: Undo) => {
    for (const { id, name } of undo.renames) await renameCollection(id, name);
    await fetchLockerData();
    for (const [index, change] of undo.memberships.entries()) {
        context.onProgress(index, undo.memberships.length);
        await updateItemCollections(change.id, change.collectionIDs);
    }
    await fetchLockerData();
    for (const collection of context.collections) {
        if (undo.created.includes(collection.id)) {
            await deleteFolderCollection(collection);
        }
    }
};

export const deleteFolderCollection = async (collection: LockerCollection) =>
    deleteCollectionKeepingFiles({
        ...collection,
        // Only what is still there, e.g. documents of other people.
        items: collection.items.filter((item) =>
            getCollectionIDsForFile(item.id).includes(collection.id),
        ),
    });
